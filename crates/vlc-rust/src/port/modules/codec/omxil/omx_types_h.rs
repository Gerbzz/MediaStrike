//! Pure-Rust port of `videolan/vlc` `modules/codec/omxil/OMX_Types.h`
//! (OpenMAX IL version 1.1.2 primitive type definitions).
//!
//! Upstream provenance:
//! - Source file: `modules/codec/omxil/OMX_Types.h` in `videolan/vlc`
//! - Upstream licensing: Khronos Group MIT-style header notice; integrated into
//!   VideoLAN VLC under LGPL-2.1-or-later / GPL-2.0-or-later.
//!
//! This module contains 100% safe pure-Rust equivalents of the OpenMAX IL
//! primitive types, handles, bounded value structs, enums, microsecond tick
//! representations, and packed component/specification version descriptors.

use std::fmt;
use std::ops::Not;

use crate::prelude::*;

/// Wildcard index selecting all entities of the same type (e.g. all channels
/// or all ports on an OpenMAX IL component).
pub const OMX_ALL: u32 = 0xFFFF_FFFF;

/// Number of OpenMAX IL ticks per second (1 microsecond per tick, matching
/// VLC's `CLOCK_FREQ`).
pub const OMX_TICKS_PER_SECOND: i64 = CLOCK_FREQ;

/// Standard OpenMAX IL 1.1 specification major version.
pub const OMX_VERSION_MAJOR: u8 = 1;
/// Standard OpenMAX IL 1.1 specification minor version.
pub const OMX_VERSION_MINOR: u8 = 1;
/// Standard OpenMAX IL 1.1.0.0 specification revision.
pub const OMX_VERSION_REVISION: u8 = 0;
/// Standard OpenMAX IL 1.1.0.0 specification step.
pub const OMX_VERSION_STEP: u8 = 0;

/// 8-bit unsigned quantity (`OMX_U8`).
pub type OmxU8 = u8;
/// 8-bit signed quantity (`OMX_S8`).
pub type OmxS8 = i8;
/// 16-bit unsigned quantity (`OMX_U16`).
pub type OmxU16 = u16;
/// 16-bit signed quantity (`OMX_S16`).
pub type OmxS16 = i16;
/// 32-bit unsigned quantity (`OMX_U32`).
pub type OmxU32 = u32;
/// 32-bit signed quantity (`OMX_S32`).
pub type OmxS32 = i32;
/// 64-bit unsigned quantity (`OMX_U64`).
pub type OmxU64 = u64;
/// 64-bit signed quantity (`OMX_S64`).
pub type OmxS64 = i64;

/// 32-bit OpenMAX IL boolean type (`OMX_BOOL`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxBool {
    #[default]
    False = 0,
    True = 1,
    Max = 0x7FFF_FFFF,
}

impl OmxBool {
    /// Returns `true` if this value represents logical true (`OmxBool::True`).
    pub const fn is_true(self) -> bool {
        !matches!(self, Self::False)
    }

    /// Returns `true` if this value is `OmxBool::False`.
    pub const fn is_false(self) -> bool {
        matches!(self, Self::False)
    }

    /// Converts a raw C `OMX_BOOL` integer into `OmxBool` using C truthiness
    /// (`0 => False`, non-zero => `True`).
    pub const fn from_c_raw(raw: u32) -> Self {
        if raw == 0 { Self::False } else { Self::True }
    }

    /// Returns the underlying 32-bit representation.
    pub const fn as_u32(self) -> u32 {
        self as u32
    }
}

impl From<bool> for OmxBool {
    fn from(v: bool) -> Self {
        if v { Self::True } else { Self::False }
    }
}

impl From<OmxBool> for bool {
    fn from(v: OmxBool) -> Self {
        v.is_true()
    }
}

impl TryFrom<u32> for OmxBool {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::False),
            1 => Ok(Self::True),
            0x7FFF_FFFF => Ok(Self::Max),
            other => Err(VlcError::InvalidArg(format!(
                "invalid OMX_BOOL discriminant: 0x{other:08x}"
            ))),
        }
    }
}

impl Not for OmxBool {
    type Output = Self;

    fn not(self) -> Self::Output {
        if self.is_false() { Self::True } else { Self::False }
    }
}

/// Safe opaque pointer token mirroring `OMX_PTR` (`void*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxPtr(pub usize);

impl OmxPtr {
    /// Null pointer token.
    pub const NULL: Self = Self(0);

    /// Creates an opaque pointer token from an address/identifier.
    pub const fn new(addr: usize) -> Self {
        Self(addr)
    }

    /// Returns `true` when the token is zero/null.
    pub const fn is_null(self) -> bool {
        self.0 == 0
    }

    /// Returns the numeric address/identifier.
    pub const fn addr(self) -> usize {
        self.0
    }
}

impl From<usize> for OmxPtr {
    fn from(addr: usize) -> Self {
        Self(addr)
    }
}

/// Safe opaque component handle mirroring `OMX_HANDLETYPE` (`void*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxHandle(pub usize);

impl OmxHandle {
    /// Null component handle.
    pub const NULL: Self = Self(0);

    /// Creates a handle from a numeric identifier/address.
    pub const fn new(id: usize) -> Self {
        Self(id)
    }

    /// Returns `true` if the handle is null (`0`).
    pub const fn is_null(self) -> bool {
        self.0 == 0
    }

    /// Returns the underlying numeric handle identifier.
    pub const fn as_usize(self) -> usize {
        self.0
    }
}

impl From<usize> for OmxHandle {
    fn from(id: usize) -> Self {
        Self(id)
    }
}

/// Platform native device reference mirroring `OMX_NATIVE_DEVICETYPE`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxNativeDeviceType(pub usize);

impl OmxNativeDeviceType {
    /// Null native device handle.
    pub const NULL: Self = Self(0);

    /// Returns `true` if the handle is null (`0`).
    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// Platform native window reference mirroring `OMX_NATIVE_WINDOWTYPE`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxNativeWindowType(pub usize);

impl OmxNativeWindowType {
    /// Null native window handle.
    pub const NULL: Self = Self(0);

    /// Returns `true` if the handle is null (`0`).
    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// Null-terminated C string equivalent (`OMX_STRING`).
pub type OmxString = String;

/// Byte buffer equivalent (`OMX_BYTE`).
pub type OmxByte = Vec<u8>;

/// 128-byte runtime unique identifier (`OMX_UUIDTYPE`).
pub type OmxUuidType = [u8; 128];

/// Copies `bytes` into a zero-padded 128-byte `OmxUuidType`, returning an error
/// if the input exceeds 128 bytes.
pub fn omx_uuid_from_slice(bytes: &[u8]) -> VlcResult<OmxUuidType> {
    if bytes.len() > 128 {
        return Err(VlcError::InvalidArg(format!(
            "OMX_UUIDTYPE exceeds 128 bytes (got {})",
            bytes.len()
        )));
    }
    let mut uuid = [0u8; 128];
    uuid[..bytes.len()].copy_from_slice(bytes);
    Ok(uuid)
}

/// Port direction enumeration (`OMX_DIRTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxDirType {
    /// Port is an input port (`OMX_DirInput`).
    #[default]
    Input = 0,
    /// Port is an output port (`OMX_DirOutput`).
    Output = 1,
    /// Sentinel max value (`OMX_DirMax`).
    Max = 0x7FFF_FFFF,
}

impl OmxDirType {
    /// Returns `true` if this is an input port.
    pub const fn is_input(self) -> bool {
        matches!(self, Self::Input)
    }

    /// Returns `true` if this is an output port.
    pub const fn is_output(self) -> bool {
        matches!(self, Self::Output)
    }

    /// Returns the opposite port direction for `Input`/`Output`, or `None` for `Max`.
    pub const fn opposite(self) -> Option<Self> {
        match self {
            Self::Input => Some(Self::Output),
            Self::Output => Some(Self::Input),
            Self::Max => None,
        }
    }
}

impl TryFrom<u32> for OmxDirType {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Input),
            1 => Ok(Self::Output),
            0x7FFF_FFFF => Ok(Self::Max),
            other => Err(VlcError::InvalidArg(format!(
                "invalid OMX_DIRTYPE discriminant: 0x{other:08x}"
            ))),
        }
    }
}

/// Bit/byte ordering for numerical data (`OMX_ENDIANTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxEndianType {
    /// Big endian (`OMX_EndianBig`).
    #[default]
    Big = 0,
    /// Little endian (`OMX_EndianLittle`).
    Little = 1,
    /// Sentinel max value (`OMX_EndianMax`).
    Max = 0x7FFF_FFFF,
}

impl OmxEndianType {
    /// Returns the host platform's native endianness.
    pub const fn native() -> Self {
        if cfg!(target_endian = "big") {
            Self::Big
        } else {
            Self::Little
        }
    }
}

impl TryFrom<u32> for OmxEndianType {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Big),
            1 => Ok(Self::Little),
            0x7FFF_FFFF => Ok(Self::Max),
            other => Err(VlcError::InvalidArg(format!(
                "invalid OMX_ENDIANTYPE discriminant: 0x{other:08x}"
            ))),
        }
    }
}

/// Signedness indicator for numerical data (`OMX_NUMERICALDATATYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxNumericalDataType {
    /// Signed data (`OMX_NumericalDataSigned`).
    #[default]
    Signed = 0,
    /// Unsigned data (`OMX_NumericalDataUnsigned`).
    Unsigned = 1,
    /// Sentinel max value (`OMX_NumercialDataMax`).
    Max = 0x7FFF_FFFF,
}

impl TryFrom<u32> for OmxNumericalDataType {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Signed),
            1 => Ok(Self::Unsigned),
            0x7FFF_FFFF => Ok(Self::Max),
            other => Err(VlcError::InvalidArg(format!(
                "invalid OMX_NUMERICALDATATYPE discriminant: 0x{other:08x}"
            ))),
        }
    }
}

/// Unsigned bounded 32-bit value type (`OMX_BU32`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxBu32 {
    /// Actual value (`nValue`).
    pub n_value: OmxU32,
    /// Minimum allowed value (`nMin`, `n_value >= n_min`).
    pub n_min: OmxU32,
    /// Maximum allowed value (`nMax`, `n_value <= n_max`).
    pub n_max: OmxU32,
}

impl OmxBu32 {
    /// Creates a bounded unsigned value, validating `n_min <= n_value <= n_max`.
    pub fn new(n_value: OmxU32, n_min: OmxU32, n_max: OmxU32) -> VlcResult<Self> {
        let bounded = Self {
            n_value,
            n_min,
            n_max,
        };
        bounded.validate()?;
        Ok(bounded)
    }

    /// Returns `true` if `n_min <= n_max` and `n_value` is within `[n_min, n_max]`.
    pub const fn is_valid(self) -> bool {
        self.n_min <= self.n_max && self.n_value >= self.n_min && self.n_value <= self.n_max
    }

    /// Validates that bounds are coherent and `n_value` lies within `[n_min, n_max]`.
    pub fn validate(self) -> VlcResult<()> {
        if self.n_min > self.n_max {
            return Err(VlcError::InvalidArg(format!(
                "OMX_BU32 invalid range: min {} > max {}",
                self.n_min, self.n_max
            )));
        }
        if self.n_value < self.n_min || self.n_value > self.n_max {
            return Err(VlcError::InvalidArg(format!(
                "OMX_BU32 value {} out of bounds [{}..={}]",
                self.n_value, self.n_min, self.n_max
            )));
        }
        Ok(())
    }

    /// Sets `n_value` after verifying it lies within `[n_min, n_max]`.
    pub fn set_value(&mut self, value: OmxU32) -> VlcResult<()> {
        if self.n_min > self.n_max {
            return Err(VlcError::InvalidArg(format!(
                "OMX_BU32 invalid range: min {} > max {}",
                self.n_min, self.n_max
            )));
        }
        if value < self.n_min || value > self.n_max {
            return Err(VlcError::InvalidArg(format!(
                "OMX_BU32 value {value} out of bounds [{}..={}]",
                self.n_min, self.n_max
            )));
        }
        self.n_value = value;
        Ok(())
    }

    /// Clamps `n_value` into `[n_min, n_max]`. Returns an error if `n_min > n_max`.
    pub fn clamp(&mut self) -> VlcResult<()> {
        if self.n_min > self.n_max {
            return Err(VlcError::InvalidArg(format!(
                "OMX_BU32 invalid range: min {} > max {}",
                self.n_min, self.n_max
            )));
        }
        self.n_value = self.n_value.clamp(self.n_min, self.n_max);
        Ok(())
    }
}

/// Signed bounded 32-bit value type (`OMX_BS32`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxBs32 {
    /// Actual value (`nValue`).
    pub n_value: OmxS32,
    /// Minimum allowed value (`nMin`, `n_value >= n_min`).
    pub n_min: OmxS32,
    /// Maximum allowed value (`nMax`, `n_value <= n_max`).
    pub n_max: OmxS32,
}

impl OmxBs32 {
    /// Creates a bounded signed value, validating `n_min <= n_value <= n_max`.
    pub fn new(n_value: OmxS32, n_min: OmxS32, n_max: OmxS32) -> VlcResult<Self> {
        let bounded = Self {
            n_value,
            n_min,
            n_max,
        };
        bounded.validate()?;
        Ok(bounded)
    }

    /// Returns `true` if `n_min <= n_max` and `n_value` is within `[n_min, n_max]`.
    pub const fn is_valid(self) -> bool {
        self.n_min <= self.n_max && self.n_value >= self.n_min && self.n_value <= self.n_max
    }

    /// Validates that bounds are coherent and `n_value` lies within `[n_min, n_max]`.
    pub fn validate(self) -> VlcResult<()> {
        if self.n_min > self.n_max {
            return Err(VlcError::InvalidArg(format!(
                "OMX_BS32 invalid range: min {} > max {}",
                self.n_min, self.n_max
            )));
        }
        if self.n_value < self.n_min || self.n_value > self.n_max {
            return Err(VlcError::InvalidArg(format!(
                "OMX_BS32 value {} out of bounds [{}..={}]",
                self.n_value, self.n_min, self.n_max
            )));
        }
        Ok(())
    }

    /// Sets `n_value` after verifying it lies within `[n_min, n_max]`.
    pub fn set_value(&mut self, value: OmxS32) -> VlcResult<()> {
        if self.n_min > self.n_max {
            return Err(VlcError::InvalidArg(format!(
                "OMX_BS32 invalid range: min {} > max {}",
                self.n_min, self.n_max
            )));
        }
        if value < self.n_min || value > self.n_max {
            return Err(VlcError::InvalidArg(format!(
                "OMX_BS32 value {value} out of bounds [{}..={}]",
                self.n_min, self.n_max
            )));
        }
        self.n_value = value;
        Ok(())
    }

    /// Clamps `n_value` into `[n_min, n_max]`. Returns an error if `n_min > n_max`.
    pub fn clamp(&mut self) -> VlcResult<()> {
        if self.n_min > self.n_max {
            return Err(VlcError::InvalidArg(format!(
                "OMX_BS32 invalid range: min {} > max {}",
                self.n_min, self.n_max
            )));
        }
        self.n_value = self.n_value.clamp(self.n_min, self.n_max);
        Ok(())
    }
}

/// Signed 64-bit microsecond timestamp or duration (`OMX_TICKS`).
pub type OmxTicks = OmxS64;

/// Split 64-bit representation of `OMX_TICKS` for `OMX_SKIP64BIT` targets.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxTicksParts {
    /// Low 32 bits of the signed 64-bit tick value (`nLowPart`).
    pub n_low_part: OmxU32,
    /// High 32 bits of the signed 64-bit tick value (`nHighPart`).
    pub n_high_part: OmxU32,
}

impl OmxTicksParts {
    /// Splits a signed 64-bit `OmxTicks` value into `(n_low_part, n_high_part)`.
    pub const fn from_ticks(ticks: OmxTicks) -> Self {
        let bits = ticks as u64;
        Self {
            n_low_part: (bits & 0xFFFF_FFFF) as OmxU32,
            n_high_part: (bits >> 32) as OmxU32,
        }
    }

    /// Reconstructs the signed 64-bit `OmxTicks` value from its two 32-bit halves.
    pub const fn to_ticks(self) -> OmxTicks {
        (((self.n_high_part as u64) << 32) | (self.n_low_part as u64)) as OmxTicks
    }
}

impl From<OmxTicks> for OmxTicksParts {
    fn from(ticks: OmxTicks) -> Self {
        Self::from_ticks(ticks)
    }
}

impl From<OmxTicksParts> for OmxTicks {
    fn from(parts: OmxTicksParts) -> Self {
        parts.to_ticks()
    }
}

/// Converts whole seconds into `OmxTicks` (microseconds), saturating on overflow.
pub const fn omx_ticks_from_sec(sec: i64) -> OmxTicks {
    sec.saturating_mul(OMX_TICKS_PER_SECOND)
}

/// Converts milliseconds into `OmxTicks` (microseconds), saturating on overflow.
pub const fn omx_ticks_from_ms(ms: i64) -> OmxTicks {
    ms.saturating_mul(OMX_TICKS_PER_SECOND / 1_000)
}

/// Converts `OmxTicks` to whole seconds (truncating toward zero).
pub const fn sec_from_omx_ticks(ticks: OmxTicks) -> i64 {
    ticks / OMX_TICKS_PER_SECOND
}

/// Converts `OmxTicks` to whole milliseconds (truncating toward zero).
pub const fn ms_from_omx_ticks(ticks: OmxTicks) -> i64 {
    ticks / (OMX_TICKS_PER_SECOND / 1_000)
}

/// Converts a VLC presentation/decode timestamp (`VlcTick`) into `OmxTicks`
/// relative to `VLC_TICK_0`, returning an error on `VLC_TICK_INVALID`.
pub fn omx_ticks_from_vlc_pts(pts: VlcTick) -> VlcResult<OmxTicks> {
    if pts == VLC_TICK_INVALID {
        return Err(VlcError::InvalidArg(
            "cannot convert VLC_TICK_INVALID to OMX_TICKS".to_owned(),
        ));
    }
    Ok(pts.saturating_sub(VLC_TICK_0))
}

/// Converts `OmxTicks` back into a VLC timestamp relative to `VLC_TICK_0`.
pub const fn vlc_pts_from_omx_ticks(ticks: OmxTicks) -> VlcTick {
    VLC_TICK_0.saturating_add(ticks)
}

/// Buffer mark descriptor (`OMX_MARKTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxMarkType {
    /// Component that will generate a mark event upon processing the mark.
    pub h_mark_target_component: OmxHandle,
    /// Application-specific data associated with the mark.
    pub p_mark_data: OmxPtr,
}

/// Unpacked component/specification version fields matching `OMX_VERSIONTYPE::s`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxVersionParts {
    /// Major version (`nVersionMajor`).
    pub n_version_major: OmxU8,
    /// Minor version (`nVersionMinor`).
    pub n_version_minor: OmxU8,
    /// Revision version (`nRevision`).
    pub n_revision: OmxU8,
    /// Step version (`nStep`).
    pub n_step: OmxU8,
}

impl fmt::Display for OmxVersionParts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}.{}.{}.{}",
            self.n_version_major, self.n_version_minor, self.n_revision, self.n_step
        )
    }
}

/// Safe representation of the `OMX_VERSIONTYPE` union.
///
/// Packs `[nVersionMajor, nVersionMinor, nRevision, nStep]` in little-endian
/// byte order inside a single 32-bit `n_version` word, matching the standard
/// C ABI layout of `OMX_VERSIONTYPE` on x86/ARM targets without `unsafe`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxVersionType {
    /// Packed 32-bit version word (`nVersion`).
    pub n_version: OmxU32,
}

impl OmxVersionType {
    /// OpenMAX IL 1.1.0.0 specification version (`1.1.0.0`).
    pub const SPEC_1_1_0_0: Self = Self::from_parts(
        OMX_VERSION_MAJOR,
        OMX_VERSION_MINOR,
        OMX_VERSION_REVISION,
        OMX_VERSION_STEP,
    );

    /// OpenMAX IL 1.1.2.0 header version (`1.1.2.0`).
    pub const SPEC_1_1_2_0: Self = Self::from_parts(1, 1, 2, 0);

    /// Packs version components `(major, minor, revision, step)` into a 32-bit word.
    pub const fn from_parts(
        major: OmxU8,
        minor: OmxU8,
        revision: OmxU8,
        step: OmxU8,
    ) -> Self {
        Self {
            n_version: u32::from_le_bytes([major, minor, revision, step]),
        }
    }

    /// Creates an `OmxVersionType` from an unpacked `OmxVersionParts`.
    pub const fn from_struct(s: OmxVersionParts) -> Self {
        Self::from_parts(
            s.n_version_major,
            s.n_version_minor,
            s.n_revision,
            s.n_step,
        )
    }

    /// Creates an `OmxVersionType` from a raw 32-bit `nVersion` value.
    pub const fn from_raw(n_version: OmxU32) -> Self {
        Self { n_version }
    }

    /// Unpacks the 32-bit word into `OmxVersionParts` (analogous to `.s` in C).
    pub const fn parts(self) -> OmxVersionParts {
        let [major, minor, revision, step] = self.n_version.to_le_bytes();
        OmxVersionParts {
            n_version_major: major,
            n_version_minor: minor,
            n_revision: revision,
            n_step: step,
        }
    }

    /// Returns `nVersionMajor`.
    pub const fn major(self) -> OmxU8 {
        self.parts().n_version_major
    }

    /// Returns `nVersionMinor`.
    pub const fn minor(self) -> OmxU8 {
        self.parts().n_version_minor
    }

    /// Returns `nRevision`.
    pub const fn revision(self) -> OmxU8 {
        self.parts().n_revision
    }

    /// Returns `nStep`.
    pub const fn step(self) -> OmxU8 {
        self.parts().n_step
    }

    /// Returns the raw 32-bit `nVersion` word.
    pub const fn raw(self) -> OmxU32 {
        self.n_version
    }

    /// Checks whether this version matches the given major/minor specification version.
    pub const fn matches_major_minor(self, major: OmxU8, minor: OmxU8) -> bool {
        let p = self.parts();
        p.n_version_major == major && p.n_version_minor == minor
    }
}

impl From<OmxVersionParts> for OmxVersionType {
    fn from(s: OmxVersionParts) -> Self {
        Self::from_struct(s)
    }
}

impl From<OmxVersionType> for OmxVersionParts {
    fn from(v: OmxVersionType) -> Self {
        v.parts()
    }
}

impl From<u32> for OmxVersionType {
    fn from(n_version: u32) -> Self {
        Self { n_version }
    }
}

impl From<OmxVersionType> for u32 {
    fn from(v: OmxVersionType) -> Self {
        v.n_version
    }
}

impl fmt::Display for OmxVersionType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.parts().fmt(f)
    }
}

// ---------------------------------------------------------------------------
// Upstream C-identifier compatibility aliases
// ---------------------------------------------------------------------------

#[allow(non_camel_case_types)]
pub type OMX_U8 = OmxU8;
#[allow(non_camel_case_types)]
pub type OMX_S8 = OmxS8;
#[allow(non_camel_case_types)]
pub type OMX_U16 = OmxU16;
#[allow(non_camel_case_types)]
pub type OMX_S16 = OmxS16;
#[allow(non_camel_case_types)]
pub type OMX_U32 = OmxU32;
#[allow(non_camel_case_types)]
pub type OMX_S32 = OmxS32;
#[allow(non_camel_case_types)]
pub type OMX_U64 = OmxU64;
#[allow(non_camel_case_types)]
pub type OMX_S64 = OmxS64;

#[allow(non_camel_case_types)]
pub type OMX_BOOL = OmxBool;
#[allow(non_upper_case_globals)]
pub const OMX_FALSE: OmxBool = OmxBool::False;
#[allow(non_upper_case_globals)]
pub const OMX_TRUE: OmxBool = OmxBool::True;
#[allow(non_upper_case_globals)]
pub const OMX_BOOL_MAX: OmxBool = OmxBool::Max;

#[allow(non_camel_case_types)]
pub type OMX_PTR = OmxPtr;
#[allow(non_camel_case_types)]
pub type OMX_STRING = OmxString;
#[allow(non_camel_case_types)]
pub type OMX_BYTE = OmxByte;
#[allow(non_camel_case_types)]
pub type OMX_UUIDTYPE = OmxUuidType;

#[allow(non_camel_case_types)]
pub type OMX_DIRTYPE = OmxDirType;
#[allow(non_upper_case_globals)]
pub const OMX_DirInput: OmxDirType = OmxDirType::Input;
#[allow(non_upper_case_globals)]
pub const OMX_DirOutput: OmxDirType = OmxDirType::Output;
#[allow(non_upper_case_globals)]
pub const OMX_DirMax: OmxDirType = OmxDirType::Max;

#[allow(non_camel_case_types)]
pub type OMX_ENDIANTYPE = OmxEndianType;
#[allow(non_upper_case_globals)]
pub const OMX_EndianBig: OmxEndianType = OmxEndianType::Big;
#[allow(non_upper_case_globals)]
pub const OMX_EndianLittle: OmxEndianType = OmxEndianType::Little;
#[allow(non_upper_case_globals)]
pub const OMX_EndianMax: OmxEndianType = OmxEndianType::Max;

#[allow(non_camel_case_types)]
pub type OMX_NUMERICALDATATYPE = OmxNumericalDataType;
#[allow(non_upper_case_globals)]
pub const OMX_NumericalDataSigned: OmxNumericalDataType = OmxNumericalDataType::Signed;
#[allow(non_upper_case_globals)]
pub const OMX_NumericalDataUnsigned: OmxNumericalDataType = OmxNumericalDataType::Unsigned;
#[allow(non_upper_case_globals)]
pub const OMX_NumercialDataMax: OmxNumericalDataType = OmxNumericalDataType::Max;

#[allow(non_camel_case_types)]
pub type OMX_BU32 = OmxBu32;
#[allow(non_camel_case_types)]
pub type OMX_BS32 = OmxBs32;
#[allow(non_camel_case_types)]
pub type OMX_TICKS = OmxTicks;
#[allow(non_camel_case_types)]
pub type OMX_HANDLETYPE = OmxHandle;
#[allow(non_camel_case_types)]
pub type OMX_MARKTYPE = OmxMarkType;
#[allow(non_camel_case_types)]
pub type OMX_NATIVE_DEVICETYPE = OmxNativeDeviceType;
#[allow(non_camel_case_types)]
pub type OMX_NATIVE_WINDOWTYPE = OmxNativeWindowType;
#[allow(non_camel_case_types)]
pub type OMX_VERSIONTYPE = OmxVersionType;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_constants_and_primitive_enums() {
        assert_eq!(OMX_ALL, 0xFFFF_FFFF);
        assert_eq!(OMX_TICKS_PER_SECOND, 1_000_000);
        assert_eq!(OMX_TICKS_PER_SECOND, CLOCK_FREQ);

        assert_eq!(OMX_FALSE.as_u32(), 0);
        assert_eq!(OMX_TRUE.as_u32(), 1);
        assert_eq!(OMX_BOOL_MAX.as_u32(), 0x7FFF_FFFF);
        assert_eq!(!OMX_FALSE, OMX_TRUE);
        assert_eq!(!OMX_TRUE, OMX_FALSE);
        assert_eq!(OmxBool::from_c_raw(42), OMX_TRUE);
        assert_eq!(OmxBool::from_c_raw(0), OMX_FALSE);
        assert!(OmxBool::try_from(2).is_err());

        assert_eq!(OMX_DirInput.opposite(), Some(OMX_DirOutput));
        assert_eq!(OMX_DirOutput.opposite(), Some(OMX_DirInput));
        assert_eq!(OMX_DirMax.opposite(), None);
        assert_eq!(OmxDirType::try_from(1), Ok(OMX_DirOutput));
        assert!(OmxDirType::try_from(9).is_err());

        assert_eq!(OmxEndianType::try_from(0), Ok(OMX_EndianBig));
        assert_eq!(OmxEndianType::try_from(1), Ok(OMX_EndianLittle));
        assert_eq!(
            OmxNumericalDataType::try_from(0x7FFF_FFFF),
            Ok(OMX_NumercialDataMax)
        );
    }

    #[test]
    fn test_bounded_values_bu32_and_bs32() {
        let mut u = OmxBu32::new(50, 10, 100).expect("valid OMX_BU32");
        assert!(u.is_valid());
        assert!(u.set_value(100).is_ok());
        assert!(u.set_value(101).is_err());
        u.n_value = 5;
        assert!(!u.is_valid());
        u.clamp().expect("clamp valid range");
        assert_eq!(u.n_value, 10);
        assert!(OmxBu32::new(5, 20, 10).is_err());

        let mut s = OmxBs32::new(-10, -50, 50).expect("valid OMX_BS32");
        assert!(s.set_value(-50).is_ok());
        assert!(s.set_value(-51).is_err());
        s.n_value = 200;
        s.clamp().expect("clamp valid signed range");
        assert_eq!(s.n_value, 50);
    }

    #[test]
    fn test_ticks_and_split_64bit_roundtrip() {
        assert_eq!(omx_ticks_from_sec(3), 3_000_000);
        assert_eq!(omx_ticks_from_ms(250), 250_000);
        assert_eq!(sec_from_omx_ticks(3_500_000), 3);
        assert_eq!(ms_from_omx_ticks(-250_000), -250);

        assert!(omx_ticks_from_vlc_pts(VLC_TICK_INVALID).is_err());
        let omx_t = omx_ticks_from_vlc_pts(VLC_TICK_0 + 42_000).expect("valid pts");
        assert_eq!(omx_t, 42_000);
        assert_eq!(vlc_pts_from_omx_ticks(omx_t), VLC_TICK_0 + 42_000);

        for sample in [0_i64, 1, -1, 123_456_789_012, -987_654_321_098, i64::MIN, i64::MAX] {
            let split = OmxTicksParts::from_ticks(sample);
            assert_eq!(split.to_ticks(), sample);
        }
    }

    #[test]
    fn test_version_type_mark_handles_and_uuid() {
        let v = OmxVersionType::SPEC_1_1_0_0;
        assert_eq!(v.major(), 1);
        assert_eq!(v.minor(), 1);
        assert_eq!(v.revision(), 0);
        assert_eq!(v.step(), 0);
        assert_eq!(v.raw(), 0x0000_0101);
        assert_eq!(v.to_string(), "1.1.0.0");
        assert!(v.matches_major_minor(1, 1));
        assert!(!v.matches_major_minor(1, 2));

        let v2 = OmxVersionType::from_parts(1, 2, 3, 4);
        assert_eq!(OmxVersionParts::from(v2).to_string(), "1.2.3.4");
        assert_eq!(OmxVersionType::from(v2.raw()), v2);

        let mark = OmxMarkType::default();
        assert!(mark.h_mark_target_component.is_null());
        assert!(mark.p_mark_data.is_null());

        let uuid = omx_uuid_from_slice(b"omx-component-uuid").expect("fits in 128 bytes");
        assert_eq!(&uuid[..18], b"omx-component-uuid");
        assert_eq!(uuid[18], 0);
        assert!(omx_uuid_from_slice(&[0xAA; 129]).is_err());
    }
}
