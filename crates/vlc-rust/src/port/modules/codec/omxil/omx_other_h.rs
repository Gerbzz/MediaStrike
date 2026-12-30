//! Pure-Rust port of `videolan/vlc` `modules/codec/omxil/OMX_Other.h`.
//!
//! OpenMAX IL version 1.1.2 "Other" domain definitions (clocks, timestamps,
//! seek modes, power/stats configs, and port format/definition parameters).
//!
//! Upstream provenance:
//! - File: `modules/codec/omxil/OMX_Other.h`
//! - Original copyright: Copyright (c) 2008 The Khronos Group Inc. (MIT-style permission notice)
//! - VLC distribution: LGPL-2.1-or-later / GPL-2.0-or-later

use std::fmt;
use std::mem;

use crate::prelude::{CLOCK_FREQ, VLC_TICK_INVALID, VlcError, VlcResult, VlcTick};

/// OpenMAX IL 8-bit unsigned integer (`OMX_U8`).
pub type OmxU8 = u8;

/// OpenMAX IL 32-bit unsigned integer (`OMX_U32`).
pub type OmxU32 = u32;

/// OpenMAX IL 32-bit signed integer (`OMX_S32`).
pub type OmxS32 = i32;

/// OpenMAX IL signed 64-bit microsecond timestamp/duration (`OMX_TICKS`).
pub type OmxTicks = i64;

/// Number of `OMX_TICKS` per second (`1_000_000`, matching VLC's `CLOCK_FREQ`).
pub const OMX_TICKS_PER_SECOND: OmxTicks = 1_000_000;

/// Q16 fixed-point representation of `1.0x` media time scale (`0x0001_0000`).
pub const OMX_TIME_SCALE_Q16_ONE: OmxS32 = 1 << 16;

/// Bits used to identify a clock port in `OMX_TIME_CONFIG_CLOCKSTATETYPE::nWaitMask`.
pub const OMX_CLOCKPORT0: OmxU32 = 0x0000_0001;
pub const OMX_CLOCKPORT1: OmxU32 = 0x0000_0002;
pub const OMX_CLOCKPORT2: OmxU32 = 0x0000_0004;
pub const OMX_CLOCKPORT3: OmxU32 = 0x0000_0008;
pub const OMX_CLOCKPORT4: OmxU32 = 0x0000_0010;
pub const OMX_CLOCKPORT5: OmxU32 = 0x0000_0020;
pub const OMX_CLOCKPORT6: OmxU32 = 0x0000_0040;
pub const OMX_CLOCKPORT7: OmxU32 = 0x0000_0080;

/// Returns the `OMX_CLOCKPORT*` bitmask corresponding to clock port `port_index` (`0..8`).
pub const fn omx_clock_port_mask(port_index: OmxU32) -> Option<OmxU32> {
    if port_index < 8 {
        Some(1u32 << port_index)
    } else {
        None
    }
}

/// OpenMAX IL 32-bit boolean (`OMX_BOOL`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxBool {
    #[default]
    False = 0,
    True = 1,
    Max = 0x7FFF_FFFF,
}

impl OmxBool {
    pub const fn from_bool(value: bool) -> Self {
        if value { Self::True } else { Self::False }
    }

    pub const fn as_bool(self) -> bool {
        !matches!(self, Self::False)
    }
}

impl From<bool> for OmxBool {
    fn from(value: bool) -> Self {
        Self::from_bool(value)
    }
}

impl From<OmxBool> for bool {
    fn from(value: OmxBool) -> Self {
        value.as_bool()
    }
}

/// OpenMAX IL specification/component version (`OMX_VERSIONTYPE`).
///
/// Mirrors the C union of `{ nVersionMajor, nVersionMinor, nRevision, nStep }`
/// and packed 32-bit little-endian `nVersion` without using `unsafe`.
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OmxVersionType {
    pub n_version_major: OmxU8,
    pub n_version_minor: OmxU8,
    pub n_revision: OmxU8,
    pub n_step: OmxU8,
}

impl OmxVersionType {
    /// Specification version `1.1.0.0` (standard OpenMAX IL 1.1 structure header).
    pub const SPEC_1_1_0_0: Self = Self::new(1, 1, 0, 0);

    /// Specification version `1.1.2.0` (OpenMAX IL 1.1.2 header revision).
    pub const SPEC_1_1_2_0: Self = Self::new(1, 1, 2, 0);

    pub const fn new(major: OmxU8, minor: OmxU8, revision: OmxU8, step: OmxU8) -> Self {
        Self {
            n_version_major: major,
            n_version_minor: minor,
            n_revision: revision,
            n_step: step,
        }
    }

    pub const fn from_u32(raw: OmxU32) -> Self {
        let [major, minor, revision, step] = raw.to_le_bytes();
        Self::new(major, minor, revision, step)
    }

    pub const fn to_u32(self) -> OmxU32 {
        OmxU32::from_le_bytes([
            self.n_version_major,
            self.n_version_minor,
            self.n_revision,
            self.n_step,
        ])
    }
}

impl Default for OmxVersionType {
    fn default() -> Self {
        Self::SPEC_1_1_2_0
    }
}

impl fmt::Display for OmxVersionType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}.{}.{}.{}",
            self.n_version_major, self.n_version_minor, self.n_revision, self.n_step
        )
    }
}

/// Enumeration of possible data types which match to multiple domains or no
/// domain at all (`OMX_OTHER_FORMATTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxOtherFormatType {
    /// Transmission of various timestamps, elapsed time, time deltas, etc.
    #[default]
    Time = 0,
    /// Enabling/disabling power management, setting clocks.
    Power = 1,
    /// Statistics such as frame rate, frames dropped, etc.
    Stats = 2,
    /// Arbitrary binary data.
    Binary = 3,
    /// Starting value for vendor specific formats.
    VendorReserved = 1000,
    /// Reserved region for introducing Khronos Standard Extensions.
    KhronosExtensions = 0x6F00_0000,
    /// Reserved region for introducing Vendor Extensions.
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

impl OmxOtherFormatType {
    pub const fn as_raw(self) -> OmxU32 {
        self as OmxU32
    }

    pub const fn is_vendor_reserved_code(raw: OmxU32) -> bool {
        raw >= Self::VendorReserved.as_raw() && raw < Self::KhronosExtensions.as_raw()
    }

    pub const fn is_khronos_extension_code(raw: OmxU32) -> bool {
        raw >= Self::KhronosExtensions.as_raw() && raw < Self::VendorStartUnused.as_raw()
    }

    pub const fn is_vendor_extension_code(raw: OmxU32) -> bool {
        raw >= Self::VendorStartUnused.as_raw() && raw <= Self::Max.as_raw()
    }
}

impl TryFrom<OmxU32> for OmxOtherFormatType {
    type Error = VlcError;

    fn try_from(value: OmxU32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Time),
            1 => Ok(Self::Power),
            2 => Ok(Self::Stats),
            3 => Ok(Self::Binary),
            1000 => Ok(Self::VendorReserved),
            0x6F00_0000 => Ok(Self::KhronosExtensions),
            0x7F00_0000 => Ok(Self::VendorStartUnused),
            0x7FFF_FFFF => Ok(Self::Max),
            other => Err(VlcError::InvalidArg(format!(
                "unknown OMX_OTHER_FORMATTYPE value: 0x{other:08x}"
            ))),
        }
    }
}

/// Enumeration of seek modes (`OMX_TIME_SEEKMODETYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxTimeSeekModeType {
    /// Prefer seeking to an approximation of the requested seek position
    /// if it results in a faster seek.
    #[default]
    Fast = 0,
    /// Prefer seeking to the actual seek position even if it results in a
    /// slower seek.
    Accurate = 1,
    /// Reserved region for introducing Khronos Standard Extensions.
    KhronosExtensions = 0x6F00_0000,
    /// Reserved region for introducing Vendor Extensions.
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

impl TryFrom<OmxU32> for OmxTimeSeekModeType {
    type Error = VlcError;

    fn try_from(value: OmxU32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Fast),
            1 => Ok(Self::Accurate),
            0x6F00_0000 => Ok(Self::KhronosExtensions),
            0x7F00_0000 => Ok(Self::VendorStartUnused),
            0x7FFF_FFFF => Ok(Self::Max),
            other => Err(VlcError::InvalidArg(format!(
                "unknown OMX_TIME_SEEKMODETYPE value: 0x{other:08x}"
            ))),
        }
    }
}

/// Structure representing the seek mode of the component (`OMX_TIME_CONFIG_SEEKMODETYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OmxTimeConfigSeekModeType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub e_type: OmxTimeSeekModeType,
}

impl OmxTimeConfigSeekModeType {
    pub const fn new(e_type: OmxTimeSeekModeType) -> Self {
        Self {
            n_size: mem::size_of::<Self>() as OmxU32,
            n_version: OmxVersionType::SPEC_1_1_2_0,
            e_type,
        }
    }

    pub fn validate(&self) -> VlcResult<()> {
        validate_struct_size::<Self>(self.n_size, "OMX_TIME_CONFIG_SEEKMODETYPE")
    }
}

impl Default for OmxTimeConfigSeekModeType {
    fn default() -> Self {
        Self::new(OmxTimeSeekModeType::default())
    }
}

/// Structure representing a timestamp used with Clock Component configs and
/// general position seek/query configs (`OMX_TIME_CONFIG_TIMESTAMPTYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OmxTimeConfigTimestampType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub n_timestamp: OmxTicks,
}

impl OmxTimeConfigTimestampType {
    pub const fn new(n_port_index: OmxU32, n_timestamp: OmxTicks) -> Self {
        Self {
            n_size: mem::size_of::<Self>() as OmxU32,
            n_version: OmxVersionType::SPEC_1_1_2_0,
            n_port_index,
            n_timestamp,
        }
    }

    pub fn validate(&self) -> VlcResult<()> {
        validate_struct_size::<Self>(self.n_size, "OMX_TIME_CONFIG_TIMESTAMPTYPE")
    }
}

impl Default for OmxTimeConfigTimestampType {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

/// Enumeration of possible media time update reasons (`OMX_TIME_UPDATETYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxTimeUpdateType {
    /// Update is the fulfillment of a media time request.
    #[default]
    RequestFulfillment = 0,
    /// Update was generated because the scale changed.
    ScaleChanged = 1,
    /// Update was generated because the clock state changed.
    ClockStateChanged = 2,
    /// Reserved region for introducing Khronos Standard Extensions.
    KhronosExtensions = 0x6F00_0000,
    /// Reserved region for introducing Vendor Extensions.
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

impl TryFrom<OmxU32> for OmxTimeUpdateType {
    type Error = VlcError;

    fn try_from(value: OmxU32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::RequestFulfillment),
            1 => Ok(Self::ScaleChanged),
            2 => Ok(Self::ClockStateChanged),
            0x6F00_0000 => Ok(Self::KhronosExtensions),
            0x7F00_0000 => Ok(Self::VendorStartUnused),
            0x7FFF_FFFF => Ok(Self::Max),
            other => Err(VlcError::InvalidArg(format!(
                "unknown OMX_TIME_UPDATETYPE value: 0x{other:08x}"
            ))),
        }
    }
}

/// Enumeration of possible reference clocks to the media time (`OMX_TIME_REFCLOCKTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxTimeRefClockType {
    /// Use no references.
    #[default]
    None = 0,
    /// Use references sent through `OMX_IndexConfigTimeCurrentAudioReference`.
    Audio = 1,
    /// Use references sent through `OMX_IndexConfigTimeCurrentVideoReference`.
    Video = 2,
    /// Reserved region for introducing Khronos Standard Extensions.
    KhronosExtensions = 0x6F00_0000,
    /// Reserved region for introducing Vendor Extensions.
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

impl TryFrom<OmxU32> for OmxTimeRefClockType {
    type Error = VlcError;

    fn try_from(value: OmxU32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::None),
            1 => Ok(Self::Audio),
            2 => Ok(Self::Video),
            0x6F00_0000 => Ok(Self::KhronosExtensions),
            0x7F00_0000 => Ok(Self::VendorStartUnused),
            0x7FFF_FFFF => Ok(Self::Max),
            other => Err(VlcError::InvalidArg(format!(
                "unknown OMX_TIME_REFCLOCKTYPE value: 0x{other:08x}"
            ))),
        }
    }
}

/// Enumeration of clock states (`OMX_TIME_CLOCKSTATE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxTimeClockState {
    /// Clock running.
    Running = 0,
    /// Clock waiting until the prescribed clients emit their start time.
    WaitingForStartTime = 1,
    /// Clock stopped.
    #[default]
    Stopped = 2,
    /// Reserved region for introducing Khronos Standard Extensions.
    KhronosExtensions = 0x6F00_0000,
    /// Reserved region for introducing Vendor Extensions.
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

impl TryFrom<OmxU32> for OmxTimeClockState {
    type Error = VlcError;

    fn try_from(value: OmxU32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Running),
            1 => Ok(Self::WaitingForStartTime),
            2 => Ok(Self::Stopped),
            0x6F00_0000 => Ok(Self::KhronosExtensions),
            0x7F00_0000 => Ok(Self::VendorStartUnused),
            0x7FFF_FFFF => Ok(Self::Max),
            other => Err(VlcError::InvalidArg(format!(
                "unknown OMX_TIME_CLOCKSTATE value: 0x{other:08x}"
            ))),
        }
    }
}

/// Structure representing a media time request to the clock component
/// (`OMX_TIME_CONFIG_MEDIATIMEREQUESTTYPE`).
///
/// `p_client_private` uses a safe `usize` token (`0` is reserved for time scale updates).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OmxTimeConfigMediaTimeRequestType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub p_client_private: usize,
    pub n_media_timestamp: OmxTicks,
    pub n_offset: OmxTicks,
}

impl OmxTimeConfigMediaTimeRequestType {
    pub const fn new(
        n_port_index: OmxU32,
        p_client_private: usize,
        n_media_timestamp: OmxTicks,
        n_offset: OmxTicks,
    ) -> Self {
        Self {
            n_size: mem::size_of::<Self>() as OmxU32,
            n_version: OmxVersionType::SPEC_1_1_2_0,
            n_port_index,
            p_client_private,
            n_media_timestamp,
            n_offset,
        }
    }

    pub fn validate(&self) -> VlcResult<()> {
        validate_struct_size::<Self>(self.n_size, "OMX_TIME_CONFIG_MEDIATIMEREQUESTTYPE")
    }
}

impl Default for OmxTimeConfigMediaTimeRequestType {
    fn default() -> Self {
        Self::new(0, 0, 0, 0)
    }
}

/// Structure sent from the clock component either when fulfilling a media time
/// request or when the time scale or clock state has changed
/// (`OMX_TIME_MEDIATIMETYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OmxTimeMediaTimeType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_client_private: OmxU32,
    pub e_update_type: OmxTimeUpdateType,
    pub n_media_timestamp: OmxTicks,
    pub n_offset: OmxTicks,
    pub n_wall_time_at_media_time: OmxTicks,
    pub x_scale: OmxS32,
    pub e_state: OmxTimeClockState,
}

impl OmxTimeMediaTimeType {
    pub const fn new(
        n_client_private: OmxU32,
        e_update_type: OmxTimeUpdateType,
        n_media_timestamp: OmxTicks,
        n_offset: OmxTicks,
        n_wall_time_at_media_time: OmxTicks,
        x_scale: OmxS32,
        e_state: OmxTimeClockState,
    ) -> Self {
        Self {
            n_size: mem::size_of::<Self>() as OmxU32,
            n_version: OmxVersionType::SPEC_1_1_2_0,
            n_client_private,
            e_update_type,
            n_media_timestamp,
            n_offset,
            n_wall_time_at_media_time,
            x_scale,
            e_state,
        }
    }

    /// Returns the Q16 `x_scale` field as a floating-point speed factor.
    pub fn scale_f64(&self) -> f64 {
        q16_to_f64(self.x_scale)
    }

    /// Computes remaining wall-clock wait duration until `n_media_timestamp`
    /// becomes current, given the clock's `current_wall_time` (clamped at 0).
    pub fn remaining_wall_time(&self, current_wall_time: OmxTicks) -> OmxTicks {
        self.n_wall_time_at_media_time
            .saturating_sub(current_wall_time)
            .max(0)
    }

    pub fn validate(&self) -> VlcResult<()> {
        validate_struct_size::<Self>(self.n_size, "OMX_TIME_MEDIATIMETYPE")
    }
}

impl Default for OmxTimeMediaTimeType {
    fn default() -> Self {
        Self::new(
            0,
            OmxTimeUpdateType::RequestFulfillment,
            0,
            0,
            0,
            OMX_TIME_SCALE_Q16_ONE,
            OmxTimeClockState::Stopped,
        )
    }
}

/// Structure representing the current media time scale factor in Q16 format
/// (`OMX_TIME_CONFIG_SCALETYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OmxTimeConfigScaleType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub x_scale: OmxS32,
}

impl OmxTimeConfigScaleType {
    pub const fn new(x_scale: OmxS32) -> Self {
        Self {
            n_size: mem::size_of::<Self>() as OmxU32,
            n_version: OmxVersionType::SPEC_1_1_2_0,
            x_scale,
        }
    }

    pub fn from_f64(scale: f64) -> VlcResult<Self> {
        Ok(Self::new(f64_to_q16(scale)?))
    }

    pub fn scale_f64(&self) -> f64 {
        q16_to_f64(self.x_scale)
    }

    pub fn validate(&self) -> VlcResult<()> {
        validate_struct_size::<Self>(self.n_size, "OMX_TIME_CONFIG_SCALETYPE")
    }
}

impl Default for OmxTimeConfigScaleType {
    fn default() -> Self {
        Self::new(OMX_TIME_SCALE_Q16_ONE)
    }
}

/// Structure representing the current mode of the media clock
/// (`OMX_TIME_CONFIG_CLOCKSTATETYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OmxTimeConfigClockStateType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub e_state: OmxTimeClockState,
    pub n_start_time: OmxTicks,
    pub n_offset: OmxTicks,
    pub n_wait_mask: OmxU32,
}

impl OmxTimeConfigClockStateType {
    pub const fn new(
        e_state: OmxTimeClockState,
        n_start_time: OmxTicks,
        n_offset: OmxTicks,
        n_wait_mask: OmxU32,
    ) -> Self {
        Self {
            n_size: mem::size_of::<Self>() as OmxU32,
            n_version: OmxVersionType::SPEC_1_1_2_0,
            e_state,
            n_start_time,
            n_offset,
            n_wait_mask,
        }
    }

    /// Returns whether `n_wait_mask` includes the specified clock port (`0..8`).
    pub const fn is_waiting_on_port(&self, port_index: OmxU32) -> bool {
        match omx_clock_port_mask(port_index) {
            Some(mask) => (self.n_wait_mask & mask) != 0,
            None => false,
        }
    }

    /// Marks the specified clock port (`0..8`) in `n_wait_mask`.
    pub fn set_wait_port(&mut self, port_index: OmxU32) -> VlcResult<()> {
        let mask = omx_clock_port_mask(port_index).ok_or_else(|| {
            VlcError::InvalidArg(format!("clock port index out of range (0..8): {port_index}"))
        })?;
        self.n_wait_mask |= mask;
        Ok(())
    }

    /// Clears the specified clock port (`0..8`) from `n_wait_mask` when it reports start time.
    pub fn clear_wait_port(&mut self, port_index: OmxU32) -> VlcResult<()> {
        let mask = omx_clock_port_mask(port_index).ok_or_else(|| {
            VlcError::InvalidArg(format!("clock port index out of range (0..8): {port_index}"))
        })?;
        self.n_wait_mask &= !mask;
        Ok(())
    }

    pub fn validate(&self) -> VlcResult<()> {
        validate_struct_size::<Self>(self.n_size, "OMX_TIME_CONFIG_CLOCKSTATETYPE")
    }
}

impl Default for OmxTimeConfigClockStateType {
    fn default() -> Self {
        Self::new(OmxTimeClockState::Stopped, 0, 0, 0)
    }
}

/// Structure representing the reference clock currently being used to compute
/// media time (`OMX_TIME_CONFIG_ACTIVEREFCLOCKTYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OmxTimeConfigActiveRefClockType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub e_clock: OmxTimeRefClockType,
}

impl OmxTimeConfigActiveRefClockType {
    pub const fn new(e_clock: OmxTimeRefClockType) -> Self {
        Self {
            n_size: mem::size_of::<Self>() as OmxU32,
            n_version: OmxVersionType::SPEC_1_1_2_0,
            e_clock,
        }
    }

    pub fn validate(&self) -> VlcResult<()> {
        validate_struct_size::<Self>(self.n_size, "OMX_TIME_CONFIG_ACTIVEREFCLOCKTYPE")
    }
}

impl Default for OmxTimeConfigActiveRefClockType {
    fn default() -> Self {
        Self::new(OmxTimeRefClockType::default())
    }
}

/// Descriptor for setting specifics of power type (`OMX_OTHER_CONFIG_POWERTYPE`).
/// Listed for backwards compatibility.
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OmxOtherConfigPowerType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub b_enable_pm: OmxBool,
}

impl OmxOtherConfigPowerType {
    pub const fn new(enable_pm: bool) -> Self {
        Self {
            n_size: mem::size_of::<Self>() as OmxU32,
            n_version: OmxVersionType::SPEC_1_1_2_0,
            b_enable_pm: OmxBool::from_bool(enable_pm),
        }
    }

    pub fn validate(&self) -> VlcResult<()> {
        validate_struct_size::<Self>(self.n_size, "OMX_OTHER_CONFIG_POWERTYPE")
    }
}

impl Default for OmxOtherConfigPowerType {
    fn default() -> Self {
        Self::new(false)
    }
}

/// Descriptor for setting specifics of stats type (`OMX_OTHER_CONFIG_STATSTYPE`).
/// Listed for backwards compatibility.
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OmxOtherConfigStatsType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
}

impl OmxOtherConfigStatsType {
    pub const fn new() -> Self {
        Self {
            n_size: mem::size_of::<Self>() as OmxU32,
            n_version: OmxVersionType::SPEC_1_1_2_0,
        }
    }

    pub fn validate(&self) -> VlcResult<()> {
        validate_struct_size::<Self>(self.n_size, "OMX_OTHER_CONFIG_STATSTYPE")
    }
}

impl Default for OmxOtherConfigStatsType {
    fn default() -> Self {
        Self::new()
    }
}

/// Port definition structure for an input or output "other" path
/// (`OMX_OTHER_PORTDEFINITIONTYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxOtherPortDefinitionType {
    pub e_format: OmxOtherFormatType,
}

impl OmxOtherPortDefinitionType {
    pub const fn new(e_format: OmxOtherFormatType) -> Self {
        Self { e_format }
    }
}

/// Port format parameter used to enumerate supported input/output formats
/// (`OMX_OTHER_PARAM_PORTFORMATTYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OmxOtherParamPortFormatType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub n_index: OmxU32,
    pub e_format: OmxOtherFormatType,
}

impl OmxOtherParamPortFormatType {
    pub const fn new(n_port_index: OmxU32, n_index: OmxU32, e_format: OmxOtherFormatType) -> Self {
        Self {
            n_size: mem::size_of::<Self>() as OmxU32,
            n_version: OmxVersionType::SPEC_1_1_2_0,
            n_port_index,
            n_index,
            e_format,
        }
    }

    pub fn validate(&self) -> VlcResult<()> {
        validate_struct_size::<Self>(self.n_size, "OMX_OTHER_PARAM_PORTFORMATTYPE")
    }
}

impl Default for OmxOtherParamPortFormatType {
    fn default() -> Self {
        Self::new(0, 0, OmxOtherFormatType::default())
    }
}

// Upstream C-name type aliases for source compatibility across OMX IL modules.
#[allow(non_camel_case_types)]
pub type OMX_U8 = OmxU8;
#[allow(non_camel_case_types)]
pub type OMX_U32 = OmxU32;
#[allow(non_camel_case_types)]
pub type OMX_S32 = OmxS32;
#[allow(non_camel_case_types)]
pub type OMX_TICKS = OmxTicks;
#[allow(non_camel_case_types)]
pub type OMX_BOOL = OmxBool;
#[allow(non_camel_case_types)]
pub type OMX_VERSIONTYPE = OmxVersionType;
#[allow(non_camel_case_types)]
pub type OMX_OTHER_FORMATTYPE = OmxOtherFormatType;
#[allow(non_camel_case_types)]
pub type OMX_TIME_SEEKMODETYPE = OmxTimeSeekModeType;
#[allow(non_camel_case_types)]
pub type OMX_TIME_CONFIG_SEEKMODETYPE = OmxTimeConfigSeekModeType;
#[allow(non_camel_case_types)]
pub type OMX_TIME_CONFIG_TIMESTAMPTYPE = OmxTimeConfigTimestampType;
#[allow(non_camel_case_types)]
pub type OMX_TIME_UPDATETYPE = OmxTimeUpdateType;
#[allow(non_camel_case_types)]
pub type OMX_TIME_REFCLOCKTYPE = OmxTimeRefClockType;
#[allow(non_camel_case_types)]
pub type OMX_TIME_CLOCKSTATE = OmxTimeClockState;
#[allow(non_camel_case_types)]
pub type OMX_TIME_CONFIG_MEDIATIMEREQUESTTYPE = OmxTimeConfigMediaTimeRequestType;
#[allow(non_camel_case_types)]
pub type OMX_TIME_MEDIATIMETYPE = OmxTimeMediaTimeType;
#[allow(non_camel_case_types)]
pub type OMX_TIME_CONFIG_SCALETYPE = OmxTimeConfigScaleType;
#[allow(non_camel_case_types)]
pub type OMX_TIME_CONFIG_CLOCKSTATETYPE = OmxTimeConfigClockStateType;
#[allow(non_camel_case_types)]
pub type OMX_TIME_CONFIG_ACTIVEREFCLOCKTYPE = OmxTimeConfigActiveRefClockType;
#[allow(non_camel_case_types)]
pub type OMX_OTHER_CONFIG_POWERTYPE = OmxOtherConfigPowerType;
#[allow(non_camel_case_types)]
pub type OMX_OTHER_CONFIG_STATSTYPE = OmxOtherConfigStatsType;
#[allow(non_camel_case_types)]
pub type OMX_OTHER_PORTDEFINITIONTYPE = OmxOtherPortDefinitionType;
#[allow(non_camel_case_types)]
pub type OMX_OTHER_PARAM_PORTFORMATTYPE = OmxOtherParamPortFormatType;

/// Converts Q16 fixed-point scale to `f64`.
pub fn q16_to_f64(x_scale: OmxS32) -> f64 {
    f64::from(x_scale) / f64::from(OMX_TIME_SCALE_Q16_ONE)
}

/// Converts a floating-point scale factor to Q16 fixed-point (`OMX_S32`).
pub fn f64_to_q16(scale: f64) -> VlcResult<OmxS32> {
    if !scale.is_finite() {
        return Err(VlcError::InvalidArg("non-finite Q16 scale factor".into()));
    }
    let scaled = (scale * f64::from(OMX_TIME_SCALE_Q16_ONE)).round();
    if scaled < f64::from(i32::MIN) || scaled > f64::from(i32::MAX) {
        return Err(VlcError::InvalidArg(format!(
            "scale factor {scale} overflows Q16 i32"
        )));
    }
    Ok(scaled as OmxS32)
}

/// Converts `OMX_TICKS` (microseconds) to `VlcTick`.
///
/// Note: `VLC_TICK_INVALID` is `0` in `crate::prelude`; negative or positive
/// OpenMAX ticks are converted directly (`0` maps to `VLC_TICK_INVALID` unless
/// caller distinguishes explicit zero media time).
pub const fn vlc_tick_from_omx_ticks(ticks: OmxTicks) -> VlcTick {
    if OMX_TICKS_PER_SECOND == CLOCK_FREQ {
        ticks
    } else {
        ticks.saturating_mul(CLOCK_FREQ) / OMX_TICKS_PER_SECOND
    }
}

/// Converts `VlcTick` to `OMX_TICKS` (microseconds), returning `None` for
/// `VLC_TICK_INVALID`.
pub const fn omx_ticks_from_vlc_tick(tick: VlcTick) -> Option<OmxTicks> {
    if tick == VLC_TICK_INVALID {
        None
    } else if OMX_TICKS_PER_SECOND == CLOCK_FREQ {
        Some(tick)
    } else {
        Some(tick.saturating_mul(OMX_TICKS_PER_SECOND) / CLOCK_FREQ)
    }
}

fn validate_struct_size<T>(n_size: OmxU32, type_name: &str) -> VlcResult<()> {
    let expected = mem::size_of::<T>();
    if (n_size as usize) < expected {
        return Err(VlcError::InvalidArg(format!(
            "{type_name} n_size={n_size} is smaller than expected {expected}"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enum_discriminants_and_clock_port_masks_match_spec() {
        assert_eq!(OmxOtherFormatType::Time as u32, 0);
        assert_eq!(OmxOtherFormatType::Binary as u32, 3);
        assert_eq!(OmxOtherFormatType::VendorReserved as u32, 1000);
        assert_eq!(OmxOtherFormatType::KhronosExtensions as u32, 0x6F00_0000);
        assert_eq!(OmxOtherFormatType::VendorStartUnused as u32, 0x7F00_0000);
        assert_eq!(OmxOtherFormatType::Max as u32, 0x7FFF_FFFF);

        assert_eq!(
            OmxOtherFormatType::try_from(2),
            Ok(OmxOtherFormatType::Stats)
        );
        assert!(OmxOtherFormatType::try_from(42).is_err());
        assert!(OmxOtherFormatType::is_vendor_reserved_code(1500));
        assert!(OmxOtherFormatType::is_khronos_extension_code(0x6F00_0001));
        assert!(OmxOtherFormatType::is_vendor_extension_code(0x7F00_0010));

        assert_eq!(omx_clock_port_mask(0), Some(OMX_CLOCKPORT0));
        assert_eq!(omx_clock_port_mask(7), Some(OMX_CLOCKPORT7));
        assert_eq!(omx_clock_port_mask(8), None);
    }

    #[test]
    fn version_packing_and_struct_sizes_work() {
        let v = OmxVersionType::SPEC_1_1_2_0;
        assert_eq!(v.to_string(), "1.1.2.0");
        assert_eq!(OmxVersionType::from_u32(v.to_u32()), v);

        let seek = OmxTimeConfigSeekModeType::new(OmxTimeSeekModeType::Accurate);
        assert!(seek.validate().is_ok());
        assert_eq!(seek.n_size as usize, mem::size_of::<OmxTimeConfigSeekModeType>());

        let mut bad = seek;
        bad.n_size = 4;
        assert!(bad.validate().is_err());

        let stats = OmxOtherConfigStatsType::default();
        assert!(stats.validate().is_ok());

        let power = OmxOtherConfigPowerType::new(true);
        assert!(bool::from(power.b_enable_pm));
    }

    #[test]
    fn q16_scale_and_clock_wait_mask_transitions() {
        let cfg = OmxTimeConfigScaleType::from_f64(2.5).expect("valid scale");
        assert_eq!(cfg.x_scale, 163_840);
        assert!((cfg.scale_f64() - 2.5).abs() < 1e-6);
        assert!(OmxTimeConfigScaleType::from_f64(f64::NAN).is_err());

        let mut clock = OmxTimeConfigClockStateType::new(
            OmxTimeClockState::WaitingForStartTime,
            0,
            -5_000,
            OMX_CLOCKPORT0 | OMX_CLOCKPORT2,
        );
        assert!(clock.is_waiting_on_port(0));
        assert!(!clock.is_waiting_on_port(1));
        assert!(clock.is_waiting_on_port(2));

        clock.clear_wait_port(0).expect("port 0");
        clock.set_wait_port(3).expect("port 3");
        assert_eq!(clock.n_wait_mask, OMX_CLOCKPORT2 | OMX_CLOCKPORT3);
        assert!(clock.set_wait_port(8).is_err());
    }

    #[test]
    fn media_time_and_tick_conversions() {
        let mt = OmxTimeMediaTimeType::new(
            7,
            OmxTimeUpdateType::RequestFulfillment,
            1_500_000,
            2_000,
            10_002_000,
            OMX_TIME_SCALE_Q16_ONE,
            OmxTimeClockState::Running,
        );
        assert_eq!(mt.remaining_wall_time(10_000_000), 2_000);
        assert_eq!(mt.remaining_wall_time(10_005_000), 0);
        assert!((mt.scale_f64() - 1.0).abs() < 1e-9);

        assert_eq!(vlc_tick_from_omx_ticks(1_250_000), 1_250_000);
        assert_eq!(omx_ticks_from_vlc_tick(VLC_TICK_INVALID), None);
        assert_eq!(omx_ticks_from_vlc_tick(500_000), Some(500_000));
    }
}
