//! Pure-Rust port of `videolan/vlc` `modules/codec/omxil/omxil_utils.h`.
//!
//! Upstream provenance:
//! - File: `modules/codec/omxil/omxil_utils.h`
//! - Copyright (C) 2010 VLC authors and VideoLAN
//! - Authors: Gildas Bazin `<gbazin@videolan.org>`
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module provides OpenMAX IL version & structure initialization helpers,
//! 64-bit tick conversion helpers, thread-safe `OmxFifo` and `OmxEventQueue`
//! primitives, `OmxFormatParam` parameter representations, codec quirk flags,
//! vendor color-format constants, status/event string formatters, and safe
//! Rust trait contracts corresponding to the C helper declarations.

#![allow(dead_code)]

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::prelude::*;

// =============================================================================
// OMX version constants & structure initialization
// =============================================================================

/// OpenMAX IL specification version (`OMX_VERSIONTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxVersion {
    pub major: u8,
    pub minor: u8,
    pub revision: u8,
    pub step: u8,
}

impl OmxVersion {
    pub const fn new(major: u8, minor: u8, revision: u8, step: u8) -> Self {
        Self {
            major,
            minor,
            revision,
            step,
        }
    }

    pub const fn to_u32(self) -> u32 {
        (self.major as u32)
            | ((self.minor as u32) << 8)
            | ((self.revision as u32) << 16)
            | ((self.step as u32) << 24)
    }

    pub const fn from_u32(raw: u32) -> Self {
        Self {
            major: (raw & 0xff) as u8,
            minor: ((raw >> 8) & 0xff) as u8,
            revision: ((raw >> 16) & 0xff) as u8,
            step: ((raw >> 24) & 0xff) as u8,
        }
    }
}

/// Android OpenMAX IL version (`__ANDROID__`: 1.0.0.0).
pub const OMX_VERSION_ANDROID: OmxVersion = OmxVersion::new(1, 0, 0, 0);
/// Raspberry Pi OpenMAX IL version (`RPI_OMX`: 1.1.2.0).
pub const OMX_VERSION_RPI: OmxVersion = OmxVersion::new(1, 1, 2, 0);
/// Standard OpenMAX IL version (1.1.1.0).
pub const OMX_VERSION_STANDARD: OmxVersion = OmxVersion::new(1, 1, 1, 0);

#[cfg(target_os = "android")]
pub const OMX_VERSION_MAJOR: u8 = 1;
#[cfg(target_os = "android")]
pub const OMX_VERSION_MINOR: u8 = 0;
#[cfg(target_os = "android")]
pub const OMX_VERSION_REV: u8 = 0;
#[cfg(target_os = "android")]
pub const OMX_VERSION_STEP: u8 = 0;

#[cfg(not(target_os = "android"))]
pub const OMX_VERSION_MAJOR: u8 = 1;
#[cfg(not(target_os = "android"))]
pub const OMX_VERSION_MINOR: u8 = 1;
#[cfg(not(target_os = "android"))]
pub const OMX_VERSION_REV: u8 = 1;
#[cfg(not(target_os = "android"))]
pub const OMX_VERSION_STEP: u8 = 0;

pub const OMX_VERSION_DEFAULT: OmxVersion = OmxVersion::new(
    OMX_VERSION_MAJOR,
    OMX_VERSION_MINOR,
    OMX_VERSION_REV,
    OMX_VERSION_STEP,
);

/// Common header metadata carried by OpenMAX IL parameter structures.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxStructHeader {
    pub n_size: u32,
    pub n_version: OmxVersion,
    pub n_port_index: u32,
}

/// Trait implemented by OpenMAX IL structures initialized via
/// `OMX_INIT_COMMON` and `OMX_INIT_STRUCTURE`.
pub trait OmxStructure: Default {
    fn omx_struct_size() -> u32 {
        std::mem::size_of::<Self>() as u32
    }

    fn set_omx_header(&mut self, n_size: u32, n_version: OmxVersion);
    fn omx_header(&self) -> (u32, OmxVersion);
}

/// Safe Rust equivalent of `OMX_INIT_COMMON(a)` using the default OMX version.
pub fn omx_init_common<T: OmxStructure>(target: &mut T) {
    omx_init_common_with_version(target, OMX_VERSION_DEFAULT);
}

/// Safe Rust equivalent of `OMX_INIT_COMMON(a)` with an explicit OMX version.
pub fn omx_init_common_with_version<T: OmxStructure>(target: &mut T, version: OmxVersion) {
    target.set_omx_header(T::omx_struct_size(), version);
}

/// Safe Rust equivalent of `OMX_INIT_STRUCTURE(a)` using the default OMX version.
pub fn omx_init_structure<T: OmxStructure>() -> T {
    omx_init_structure_with_version(OMX_VERSION_DEFAULT)
}

/// Safe Rust equivalent of `OMX_INIT_STRUCTURE(a)` with an explicit OMX version.
pub fn omx_init_structure_with_version<T: OmxStructure>(version: OmxVersion) -> T {
    let mut target = T::default();
    omx_init_common_with_version(&mut target, version);
    target
}

// =============================================================================
// OMX core enums, error codes, and tick helpers
// =============================================================================

/// OpenMAX IL component states (`OMX_STATETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum OmxStateType {
    Invalid,
    Loaded,
    Idle,
    Executing,
    Pause,
    WaitForResources,
    Other(u32),
}

impl OmxStateType {
    pub const fn from_u32(val: u32) -> Self {
        match val {
            0 => Self::Invalid,
            1 => Self::Loaded,
            2 => Self::Idle,
            3 => Self::Executing,
            4 => Self::Pause,
            5 => Self::WaitForResources,
            other => Self::Other(other),
        }
    }

    pub const fn to_u32(self) -> u32 {
        match self {
            Self::Invalid => 0,
            Self::Loaded => 1,
            Self::Idle => 2,
            Self::Executing => 3,
            Self::Pause => 4,
            Self::WaitForResources => 5,
            Self::Other(v) => v,
        }
    }

    pub const fn as_str(self) -> &'static str {
        state_to_string(self)
    }
}

impl fmt::Display for OmxStateType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// OpenMAX IL commands (`OMX_COMMANDTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum OmxCommandType {
    StateSet,
    Flush,
    PortDisable,
    PortEnable,
    MarkBuffer,
    Other(u32),
}

impl OmxCommandType {
    pub const fn from_u32(val: u32) -> Self {
        match val {
            0 => Self::StateSet,
            1 => Self::Flush,
            2 => Self::PortDisable,
            3 => Self::PortEnable,
            4 => Self::MarkBuffer,
            other => Self::Other(other),
        }
    }

    pub const fn to_u32(self) -> u32 {
        match self {
            Self::StateSet => 0,
            Self::Flush => 1,
            Self::PortDisable => 2,
            Self::PortEnable => 3,
            Self::MarkBuffer => 4,
            Self::Other(v) => v,
        }
    }

    pub const fn as_str(self) -> &'static str {
        command_to_string(self)
    }
}

impl fmt::Display for OmxCommandType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// OpenMAX IL event kinds (`OMX_EVENTTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum OmxEventType {
    CmdComplete,
    Error,
    Mark,
    PortSettingsChanged,
    BufferFlag,
    ResourcesAcquired,
    ComponentResumed,
    DynamicResourcesAvailable,
    PortFormatDetected,
    Other(u32),
}

impl OmxEventType {
    pub const fn from_u32(val: u32) -> Self {
        match val {
            0 => Self::CmdComplete,
            1 => Self::Error,
            2 => Self::Mark,
            3 => Self::PortSettingsChanged,
            4 => Self::BufferFlag,
            5 => Self::ResourcesAcquired,
            6 => Self::ComponentResumed,
            7 => Self::DynamicResourcesAvailable,
            8 => Self::PortFormatDetected,
            other => Self::Other(other),
        }
    }

    pub const fn to_u32(self) -> u32 {
        match self {
            Self::CmdComplete => 0,
            Self::Error => 1,
            Self::Mark => 2,
            Self::PortSettingsChanged => 3,
            Self::BufferFlag => 4,
            Self::ResourcesAcquired => 5,
            Self::ComponentResumed => 6,
            Self::DynamicResourcesAvailable => 7,
            Self::PortFormatDetected => 8,
            Self::Other(v) => v,
        }
    }

    pub const fn as_str(self) -> &'static str {
        event_to_string(self)
    }
}

impl fmt::Display for OmxEventType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// OpenMAX IL error codes (`OMX_ERRORTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum OmxErrorType {
    None,
    InsufficientResources,
    Undefined,
    InvalidComponentName,
    ComponentNotFound,
    InvalidComponent,
    BadParameter,
    NotImplemented,
    Underflow,
    Overflow,
    Hardware,
    InvalidState,
    StreamCorrupt,
    PortsNotCompatible,
    ResourcesLost,
    NoMore,
    VersionMismatch,
    NotReady,
    Timeout,
    SameState,
    ResourcesPreempted,
    PortUnresponsiveDuringAllocation,
    PortUnresponsiveDuringDeallocation,
    PortUnresponsiveDuringStop,
    IncorrectStateTransition,
    IncorrectStateOperation,
    UnsupportedSetting,
    UnsupportedIndex,
    BadPortIndex,
    PortUnpopulated,
    ComponentSuspended,
    DynamicResourcesUnavailable,
    MbErrorsInFrame,
    FormatNotDetected,
    ContentPipeOpenFailed,
    ContentPipeCreationFailed,
    SeperateTablesUsed,
    TunnelingUnsupported,
    Other(u32),
}

impl OmxErrorType {
    pub const fn from_u32(val: u32) -> Self {
        match val {
            0x0000_0000 => Self::None,
            0x8000_1000 => Self::InsufficientResources,
            0x8000_1001 => Self::Undefined,
            0x8000_1002 => Self::InvalidComponentName,
            0x8000_1003 => Self::ComponentNotFound,
            0x8000_1004 => Self::InvalidComponent,
            0x8000_1005 => Self::BadParameter,
            0x8000_1006 => Self::NotImplemented,
            0x8000_1007 => Self::Underflow,
            0x8000_1008 => Self::Overflow,
            0x8000_1009 => Self::Hardware,
            0x8000_100A => Self::InvalidState,
            0x8000_100B => Self::StreamCorrupt,
            0x8000_100C => Self::PortsNotCompatible,
            0x8000_100D => Self::ResourcesLost,
            0x8000_100E => Self::NoMore,
            0x8000_100F => Self::VersionMismatch,
            0x8000_1010 => Self::NotReady,
            0x8000_1011 => Self::Timeout,
            0x8000_1012 => Self::SameState,
            0x8000_1013 => Self::ResourcesPreempted,
            0x8000_1014 => Self::PortUnresponsiveDuringAllocation,
            0x8000_1015 => Self::PortUnresponsiveDuringDeallocation,
            0x8000_1016 => Self::PortUnresponsiveDuringStop,
            0x8000_1017 => Self::IncorrectStateTransition,
            0x8000_1018 => Self::IncorrectStateOperation,
            0x8000_1019 => Self::UnsupportedSetting,
            0x8000_101A => Self::UnsupportedIndex,
            0x8000_101B => Self::BadPortIndex,
            0x8000_101C => Self::PortUnpopulated,
            0x8000_101D => Self::ComponentSuspended,
            0x8000_101E => Self::DynamicResourcesUnavailable,
            0x8000_101F => Self::MbErrorsInFrame,
            0x8000_1020 => Self::FormatNotDetected,
            0x8000_1021 => Self::ContentPipeOpenFailed,
            0x8000_1022 => Self::ContentPipeCreationFailed,
            0x8000_1023 => Self::SeperateTablesUsed,
            0x8000_1024 => Self::TunnelingUnsupported,
            other => Self::Other(other),
        }
    }

    pub const fn to_u32(self) -> u32 {
        match self {
            Self::None => 0x0000_0000,
            Self::InsufficientResources => 0x8000_1000,
            Self::Undefined => 0x8000_1001,
            Self::InvalidComponentName => 0x8000_1002,
            Self::ComponentNotFound => 0x8000_1003,
            Self::InvalidComponent => 0x8000_1004,
            Self::BadParameter => 0x8000_1005,
            Self::NotImplemented => 0x8000_1006,
            Self::Underflow => 0x8000_1007,
            Self::Overflow => 0x8000_1008,
            Self::Hardware => 0x8000_1009,
            Self::InvalidState => 0x8000_100A,
            Self::StreamCorrupt => 0x8000_100B,
            Self::PortsNotCompatible => 0x8000_100C,
            Self::ResourcesLost => 0x8000_100D,
            Self::NoMore => 0x8000_100E,
            Self::VersionMismatch => 0x8000_100F,
            Self::NotReady => 0x8000_1010,
            Self::Timeout => 0x8000_1011,
            Self::SameState => 0x8000_1012,
            Self::ResourcesPreempted => 0x8000_1013,
            Self::PortUnresponsiveDuringAllocation => 0x8000_1014,
            Self::PortUnresponsiveDuringDeallocation => 0x8000_1015,
            Self::PortUnresponsiveDuringStop => 0x8000_1016,
            Self::IncorrectStateTransition => 0x8000_1017,
            Self::IncorrectStateOperation => 0x8000_1018,
            Self::UnsupportedSetting => 0x8000_1019,
            Self::UnsupportedIndex => 0x8000_101A,
            Self::BadPortIndex => 0x8000_101B,
            Self::PortUnpopulated => 0x8000_101C,
            Self::ComponentSuspended => 0x8000_101D,
            Self::DynamicResourcesUnavailable => 0x8000_101E,
            Self::MbErrorsInFrame => 0x8000_101F,
            Self::FormatNotDetected => 0x8000_1020,
            Self::ContentPipeOpenFailed => 0x8000_1021,
            Self::ContentPipeCreationFailed => 0x8000_1022,
            Self::SeperateTablesUsed => 0x8000_1023,
            Self::TunnelingUnsupported => 0x8000_1024,
            Self::Other(v) => v,
        }
    }

    pub const fn is_ok(self) -> bool {
        matches!(self, Self::None)
    }

    pub const fn as_str(self) -> &'static str {
        error_to_string(self)
    }

    pub fn into_result(self) -> Result<(), Self> {
        if self.is_ok() {
            Ok(())
        } else {
            Err(self)
        }
    }
}

impl fmt::Display for OmxErrorType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::error::Error for OmxErrorType {}

impl From<OmxErrorType> for VlcError {
    fn from(err: OmxErrorType) -> Self {
        match err {
            OmxErrorType::InsufficientResources => VlcError::NoMem,
            OmxErrorType::Timeout => VlcError::Timeout,
            OmxErrorType::NotImplemented | OmxErrorType::UnsupportedSetting | OmxErrorType::UnsupportedIndex => {
                VlcError::Unsupported(err.as_str().to_owned())
            }
            OmxErrorType::BadParameter | OmxErrorType::BadPortIndex => {
                VlcError::InvalidArg(err.as_str().to_owned())
            }
            OmxErrorType::ComponentNotFound => VlcError::NotFound(err.as_str().to_owned()),
            _ => VlcError::Generic(err.as_str().to_owned()),
        }
    }
}

/// Safe Rust equivalent of `CHECK_ERROR` macro.
pub fn check_omx_error(err: OmxErrorType) -> Result<(), OmxErrorType> {
    err.into_result()
}

/// Trait modeling `OMX_ComponentRoleEnum` safe dispatch.
pub trait OmxComponentRoleProvider {
    fn component_role_enum(&self, index: u32) -> Result<String, OmxErrorType> {
        let _ = index;
        Err(OmxErrorType::NotImplemented)
    }
}

/// 32-bit split representation of `OMX_TICKS` when `OMX_SKIP64BIT` is defined.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxTicksSplit {
    pub n_low_part: u32,
    pub n_high_part: i32,
}

/// Converts split `OMX_TICKS` (`nLowPart`, `nHighPart`) to signed 64-bit ticks (`FromOmxTicks`).
pub const fn from_omx_ticks_split(value: OmxTicksSplit) -> i64 {
    ((value.n_high_part as i64) << 32) | (value.n_low_part as i64)
}

/// Converts signed 64-bit ticks to split `OMX_TICKS` (`ToOmxTicks`).
pub const fn to_omx_ticks_split(value: i64) -> OmxTicksSplit {
    OmxTicksSplit {
        n_low_part: (value & 0xffff_ffff) as u32,
        n_high_part: (value >> 32) as i32,
    }
}

/// Converts native 64-bit `OMX_TICKS` to `i64` (`FromOmxTicks` without `OMX_SKIP64BIT`).
pub const fn from_omx_ticks(value: i64) -> i64 {
    value
}

/// Converts `i64` to native 64-bit `OMX_TICKS` (`ToOmxTicks` without `OMX_SKIP64BIT`).
pub const fn to_omx_ticks(value: i64) -> i64 {
    value
}

// =============================================================================
// OMX buffer FIFO (`OMX_FIFO_*` macros)
// =============================================================================

/// Thread-safe OpenMAX buffer FIFO replacing the intrusive `OMX_FIFO_*` macros.
#[derive(Debug)]
pub struct OmxFifo<T> {
    inner: Mutex<VecDeque<T>>,
    wait: Condvar,
}

impl<T> Default for OmxFifo<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> OmxFifo<T> {
    /// Equivalent to `OMX_FIFO_INIT`.
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(VecDeque::new()),
            wait: Condvar::new(),
        }
    }

    /// Equivalent to `OMX_FIFO_PUT`: appends an item and wakes one waiter.
    pub fn put(&self, buffer: T) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.push_back(buffer);
        self.wait.notify_one();
    }

    /// Equivalent to `OMX_FIFO_PEEK` for cloneable handles/items.
    pub fn peek_cloned(&self) -> Option<T>
    where
        T: Clone,
    {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.front().cloned()
    }

    /// Inspects the front element without removing it.
    pub fn peek_with<R>(&self, f: impl FnOnce(Option<&T>) -> R) -> R {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        f(guard.front())
    }

    /// Equivalent to `OMX_FIFO_GET`: blocks until an item is available.
    pub fn get(&self) -> T {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(item) = guard.pop_front() {
                return item;
            }
            guard = self.wait.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Equivalent to `OMX_FIFO_GET_TIMEOUT` using a `std::time::Duration`.
    pub fn get_timeout(&self, timeout: Duration) -> Option<T> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(item) = guard.pop_front() {
            return Some(item);
        }
        if timeout.is_zero() {
            return None;
        }
        let deadline = Instant::now() + timeout;
        while guard.is_empty() {
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            let remaining = deadline - now;
            let (next_guard, wait_res) = self
                .wait
                .wait_timeout(guard, remaining)
                .unwrap_or_else(|e| e.into_inner());
            guard = next_guard;
            if wait_res.timed_out() {
                break;
            }
        }
        guard.pop_front()
    }

    /// Equivalent to `OMX_FIFO_GET_TIMEOUT` accepting `VlcTick` (microseconds).
    pub fn get_timeout_ticks(&self, timeout: VlcTick) -> Option<T> {
        let dur = if timeout <= 0 {
            Duration::ZERO
        } else {
            Duration::from_micros(timeout as u64)
        };
        self.get_timeout(dur)
    }

    /// Non-blocking pop from the front of the FIFO.
    pub fn try_get(&self) -> Option<T> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.pop_front()
    }

    /// Current number of buffered items.
    pub fn len(&self) -> usize {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.len()
    }

    /// Returns `true` if no items are queued.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Drains and clears all queued items (analogous to `OMX_FIFO_DESTROY` cleanup).
    pub fn clear(&self) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.clear();
    }
}

// =============================================================================
// OMX format parameters (`OmxFormatParam`)
// =============================================================================

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OmxParamU32Type {
    pub header: OmxStructHeader,
    pub n_u32: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OmxAudioParamPcmModeType {
    pub header: OmxStructHeader,
    pub n_channels: u32,
    pub e_num_data: u32,
    pub e_endian: u32,
    pub b_interleaved: bool,
    pub n_bit_per_sample: u32,
    pub n_sampling_rate: u32,
    pub e_pcm_mode: u32,
    pub channel_mapping: [u32; 16],
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OmxAudioParamMp3Type {
    pub header: OmxStructHeader,
    pub n_channels: u32,
    pub n_bit_rate: u32,
    pub n_sample_rate: u32,
    pub n_audio_band_width: u32,
    pub e_channel_mode: u32,
    pub e_format: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OmxAudioParamAacProfileType {
    pub header: OmxStructHeader,
    pub n_channels: u32,
    pub n_sample_rate: u32,
    pub n_bit_rate: u32,
    pub n_audio_band_width: u32,
    pub n_frame_length: u32,
    pub n_aac_tools: u32,
    pub n_aac_er_tools: u32,
    pub e_aac_profile: u32,
    pub e_aac_stream_format: u32,
    pub e_channel_mode: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OmxAudioParamVorbisType {
    pub header: OmxStructHeader,
    pub n_channels: u32,
    pub n_bit_rate: u32,
    pub n_min_bit_rate: u32,
    pub n_max_bit_rate: u32,
    pub n_sample_rate: u32,
    pub n_audio_band_width: u32,
    pub n_quality: i32,
    pub b_managed: bool,
    pub b_downmix: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OmxAudioParamWmaType {
    pub header: OmxStructHeader,
    pub n_channels: u32,
    pub n_bit_rate: u32,
    pub e_format: u32,
    pub e_profile: u32,
    pub n_sampling_rate: u32,
    pub n_block_align: u32,
    pub n_encode_options: u32,
    pub n_super_block_align: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OmxAudioParamRaType {
    pub header: OmxStructHeader,
    pub n_channels: u32,
    pub n_sampling_rate: u32,
    pub n_bits_per_frame: u32,
    pub n_sample_per_frame: u32,
    pub n_num_regions: u32,
    pub n_coupling_quant_bits: u32,
    pub n_coupling_start_region: u32,
    pub e_format: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OmxAudioParamAdpcmType {
    pub header: OmxStructHeader,
    pub n_channels: u32,
    pub n_bits_per_sample: u32,
    pub n_sample_rate: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OmxAudioParamG723Type {
    pub header: OmxStructHeader,
    pub n_channels: u32,
    pub b_dtx: bool,
    pub e_bit_rate: u32,
    pub b_hi_pass_filter: bool,
    pub b_post_filter: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OmxAudioParamG726Type {
    pub header: OmxStructHeader,
    pub n_channels: u32,
    pub e_g726_mode: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OmxAudioParamG729Type {
    pub header: OmxStructHeader,
    pub n_channels: u32,
    pub b_dtx: bool,
    pub e_bit_type: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OmxAudioParamAmrType {
    pub header: OmxStructHeader,
    pub n_channels: u32,
    pub n_bit_rate: u32,
    pub e_amr_band_mode: u32,
    pub e_amr_dtx_mode: u32,
    pub e_amr_frame_format: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OmxVideoParamH263Type {
    pub header: OmxStructHeader,
    pub n_p_frames: u32,
    pub n_b_frames: u32,
    pub e_profile: u32,
    pub e_level: u32,
    pub b_plus_type_allowed: bool,
    pub n_allowed_picture_types: u32,
    pub b_force_rounding_type_to_zero: bool,
    pub n_picture_header_repetition: u32,
    pub n_gob_header_interval: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OmxVideoParamMpeg2Type {
    pub header: OmxStructHeader,
    pub n_p_frames: u32,
    pub n_b_frames: u32,
    pub e_profile: u32,
    pub e_level: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OmxVideoParamMpeg4Type {
    pub header: OmxStructHeader,
    pub n_slice_header_spacing: u32,
    pub b_svh: bool,
    pub b_gov: bool,
    pub n_p_frames: u32,
    pub n_b_frames: u32,
    pub n_i_d_c_s_threshold: u32,
    pub b_ac_pred: bool,
    pub n_max_packet_size: u32,
    pub n_time_inc_res: u32,
    pub e_profile: u32,
    pub e_level: u32,
    pub n_allowed_picture_types: u32,
    pub n_header_extension: u32,
    pub b_reversible_vlc: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OmxVideoParamWmvType {
    pub header: OmxStructHeader,
    pub e_format: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OmxVideoParamRvType {
    pub header: OmxStructHeader,
    pub e_format: u32,
    pub n_bits_per_pixel: u16,
    pub n_p_frames: u16,
    pub n_b_frames: u16,
    pub n_frame_rate: u32,
    pub n_bit_rate: u32,
    pub n_max_bit_rate: u32,
    pub n_padding_mode: u32,
    pub b_enable_post_filter: bool,
    pub b_enable_temporal_interpolation: bool,
    pub b_enable_latency_mode: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OmxVideoParamAvcType {
    pub header: OmxStructHeader,
    pub n_slice_header_spacing: u32,
    pub n_p_frames: u32,
    pub n_b_frames: u32,
    pub b_use_hadamard: bool,
    pub n_ref_frames: u32,
    pub n_ref_idx_10_active_minus_1: u32,
    pub n_ref_idx_11_active_minus_1: u32,
    pub b_enable_uep: bool,
    pub b_enable_fmo: bool,
    pub b_enable_aso: bool,
    pub b_enable_rs: bool,
    pub e_profile: u32,
    pub e_level: u32,
    pub n_allowed_picture_types: u32,
    pub b_frame_mbs_only: bool,
    pub b_mb_aff: bool,
    pub b_entropy_coding_cabac: bool,
    pub b_weighted_p_pred: bool,
    pub n_weighted_biprediciton_mode: u32,
    pub b_const_i_pred: bool,
    pub b_direct_8x8_inference: bool,
    pub b_direct_spatial_temporal: bool,
    pub n_cabac_init_idc: u32,
    pub e_loop_filter_mode: u32,
}

macro_rules! impl_omx_structure {
    ($($ty:ty),+ $(,)?) => {
        $(
            impl OmxStructure for $ty {
                fn set_omx_header(&mut self, n_size: u32, n_version: OmxVersion) {
                    self.header.n_size = n_size;
                    self.header.n_version = n_version;
                }

                fn omx_header(&self) -> (u32, OmxVersion) {
                    (self.header.n_size, self.header.n_version)
                }
            }
        )+
    };
}

impl_omx_structure!(
    OmxParamU32Type,
    OmxAudioParamPcmModeType,
    OmxAudioParamMp3Type,
    OmxAudioParamAacProfileType,
    OmxAudioParamVorbisType,
    OmxAudioParamWmaType,
    OmxAudioParamRaType,
    OmxAudioParamAdpcmType,
    OmxAudioParamG723Type,
    OmxAudioParamG726Type,
    OmxAudioParamG729Type,
    OmxAudioParamAmrType,
    OmxVideoParamH263Type,
    OmxVideoParamMpeg2Type,
    OmxVideoParamMpeg4Type,
    OmxVideoParamWmvType,
    OmxVideoParamRvType,
    OmxVideoParamAvcType,
);

/// Safe Rust equivalent of the C `OmxFormatParam` union.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OmxFormatParam {
    Common(OmxParamU32Type),
    Pcm(OmxAudioParamPcmModeType),
    Mp3(OmxAudioParamMp3Type),
    Aac(OmxAudioParamAacProfileType),
    Vorbis(OmxAudioParamVorbisType),
    Wma(OmxAudioParamWmaType),
    Ra(OmxAudioParamRaType),
    Adpcm(OmxAudioParamAdpcmType),
    G723(OmxAudioParamG723Type),
    G726(OmxAudioParamG726Type),
    G729(OmxAudioParamG729Type),
    Amr(OmxAudioParamAmrType),
    H263(OmxVideoParamH263Type),
    Mpeg2(OmxVideoParamMpeg2Type),
    Mpeg4(OmxVideoParamMpeg4Type),
    Wmv(OmxVideoParamWmvType),
    Rv(OmxVideoParamRvType),
    Avc(OmxVideoParamAvcType),
}

impl Default for OmxFormatParam {
    fn default() -> Self {
        Self::Common(omx_init_structure::<OmxParamU32Type>())
    }
}

// =============================================================================
// Events utility types & queue (`OmxEvent`, `OmxEventQueue`)
// =============================================================================

/// Optional typed payload for `OmxEvent::event_data` (replacing `OMX_PTR`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OmxEventData {
    Text(String),
    Bytes(Vec<u8>),
    OpaqueId(usize),
}

/// OpenMAX IL event record (`OmxEvent`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OmxEvent {
    pub event: OmxEventType,
    pub data_1: u32,
    pub data_2: u32,
    pub event_data: Option<OmxEventData>,
}

/// Thread-safe OpenMAX IL event queue (`OmxEventQueue`).
#[derive(Debug)]
pub struct OmxEventQueue {
    events: Mutex<VecDeque<OmxEvent>>,
    cond: Condvar,
}

impl Default for OmxEventQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl OmxEventQueue {
    /// Equivalent to `InitOmxEventQueue`.
    pub fn new() -> Self {
        Self {
            events: Mutex::new(VecDeque::new()),
            cond: Condvar::new(),
        }
    }

    /// Equivalent to `DeinitOmxEventQueue`: clears all pending events.
    pub fn deinit(&self) {
        let mut guard = self.events.lock().unwrap_or_else(|e| e.into_inner());
        guard.clear();
    }

    /// Equivalent to `PostOmxEvent`.
    pub fn post(
        &self,
        event: OmxEventType,
        data_1: u32,
        data_2: u32,
        event_data: Option<OmxEventData>,
    ) -> OmxErrorType {
        let mut guard = self.events.lock().unwrap_or_else(|e| e.into_inner());
        guard.push_back(OmxEvent {
            event,
            data_1,
            data_2,
            event_data,
        });
        self.cond.notify_all();
        OmxErrorType::None
    }

    /// Equivalent to `WaitForOmxEvent`: blocks until an event arrives.
    ///
    /// Returns `Err(OmxErrorType)` if an `OmxEventType::Error` event was dequeued.
    pub fn wait_for_event(&self) -> Result<OmxEvent, OmxErrorType> {
        let mut guard = self.events.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(ev) = guard.pop_front() {
                if ev.event == OmxEventType::Error {
                    return Err(OmxErrorType::from_u32(ev.data_1));
                }
                return Ok(ev);
            }
            guard = self.cond.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Bounded variant of `WaitForOmxEvent` returning `Err(OmxErrorType::Timeout)` on expiry.
    pub fn wait_for_event_timeout(&self, timeout: Duration) -> Result<OmxEvent, OmxErrorType> {
        let mut guard = self.events.lock().unwrap_or_else(|e| e.into_inner());
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(ev) = guard.pop_front() {
                if ev.event == OmxEventType::Error {
                    return Err(OmxErrorType::from_u32(ev.data_1));
                }
                return Ok(ev);
            }
            let now = Instant::now();
            if now >= deadline {
                return Err(OmxErrorType::Timeout);
            }
            let (next_guard, wait_res) = self
                .cond
                .wait_timeout(guard, deadline - now)
                .unwrap_or_else(|e| e.into_inner());
            guard = next_guard;
            if wait_res.timed_out() && guard.is_empty() {
                return Err(OmxErrorType::Timeout);
            }
        }
    }

    /// Equivalent to `WaitForSpecificOmxEvent`.
    pub fn wait_for_specific_event(
        &self,
        specific_event: OmxEventType,
    ) -> Result<OmxEvent, OmxErrorType> {
        loop {
            let ev = self.wait_for_raw_event();
            if ev.event == specific_event {
                return Ok(ev);
            }
            if ev.event == OmxEventType::Error {
                return Err(OmxErrorType::from_u32(ev.data_1));
            }
        }
    }

    /// Bounded variant of `WaitForSpecificOmxEvent`.
    pub fn wait_for_specific_event_timeout(
        &self,
        specific_event: OmxEventType,
        timeout: Duration,
    ) -> Result<OmxEvent, OmxErrorType> {
        let deadline = Instant::now() + timeout;
        loop {
            let now = Instant::now();
            if now >= deadline {
                // Drain any already-queued matching event without waiting.
                if let Some(ev) = self.try_pop_raw_event() {
                    if ev.event == specific_event {
                        return Ok(ev);
                    }
                    if ev.event == OmxEventType::Error {
                        return Err(OmxErrorType::from_u32(ev.data_1));
                    }
                    continue;
                }
                return Err(OmxErrorType::Timeout);
            }
            let ev = self.wait_for_raw_event_timeout(deadline - now)?;
            if ev.event == specific_event {
                return Ok(ev);
            }
            if ev.event == OmxEventType::Error {
                return Err(OmxErrorType::from_u32(ev.data_1));
            }
        }
    }

    fn try_pop_raw_event(&self) -> Option<OmxEvent> {
        let mut guard = self.events.lock().unwrap_or_else(|e| e.into_inner());
        guard.pop_front()
    }

    fn wait_for_raw_event(&self) -> OmxEvent {
        let mut guard = self.events.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(ev) = guard.pop_front() {
                return ev;
            }
            guard = self.cond.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
    }

    fn wait_for_raw_event_timeout(&self, timeout: Duration) -> Result<OmxEvent, OmxErrorType> {
        let mut guard = self.events.lock().unwrap_or_else(|e| e.into_inner());
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(ev) = guard.pop_front() {
                return Ok(ev);
            }
            let now = Instant::now();
            if now >= deadline {
                return Err(OmxErrorType::Timeout);
            }
            let (next_guard, wait_res) = self
                .cond
                .wait_timeout(guard, deadline - now)
                .unwrap_or_else(|e| e.into_inner());
            guard = next_guard;
            if wait_res.timed_out() && guard.is_empty() {
                return Err(OmxErrorType::Timeout);
            }
        }
    }

    /// Formats an `OmxEvent` into a diagnostic log line (corresponding to `PrintOmxEvent`).
    pub fn format_event(event: &OmxEvent) -> String {
        format!(
            "{} (0x{:08x}, 0x{:08x})",
            event.event.as_str(),
            event.data_1,
            event.data_2
        )
    }

    /// Number of queued events.
    pub fn len(&self) -> usize {
        let guard = self.events.lock().unwrap_or_else(|e| e.into_inner());
        guard.len()
    }

    /// Returns `true` if no events are queued.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

// =============================================================================
// Logging string converters (`StateToString`, `CommandToString`, etc.)
// =============================================================================

/// Equivalent to `StateToString`.
pub const fn state_to_string(state: OmxStateType) -> &'static str {
    match state {
        OmxStateType::Invalid => "OMX_StateInvalid",
        OmxStateType::Loaded => "OMX_StateLoaded",
        OmxStateType::Idle => "OMX_StateIdle",
        OmxStateType::Executing => "OMX_StateExecuting",
        OmxStateType::Pause => "OMX_StatePause",
        OmxStateType::WaitForResources => "OMX_StateWaitForResources",
        OmxStateType::Other(_) => "OMX_StateUnknown",
    }
}

/// Equivalent to `CommandToString`.
pub const fn command_to_string(command: OmxCommandType) -> &'static str {
    match command {
        OmxCommandType::StateSet => "OMX_CommandStateSet",
        OmxCommandType::Flush => "OMX_CommandFlush",
        OmxCommandType::PortDisable => "OMX_CommandPortDisable",
        OmxCommandType::PortEnable => "OMX_CommandPortEnable",
        OmxCommandType::MarkBuffer => "OMX_CommandMarkBuffer",
        OmxCommandType::Other(_) => "OMX_CommandUnknown",
    }
}

/// Equivalent to `EventToString`.
pub const fn event_to_string(event: OmxEventType) -> &'static str {
    match event {
        OmxEventType::CmdComplete => "OMX_EventCmdComplete",
        OmxEventType::Error => "OMX_EventError",
        OmxEventType::Mark => "OMX_EventMark",
        OmxEventType::PortSettingsChanged => "OMX_EventPortSettingsChanged",
        OmxEventType::BufferFlag => "OMX_EventBufferFlag",
        OmxEventType::ResourcesAcquired => "OMX_EventResourcesAcquired",
        OmxEventType::ComponentResumed => "OMX_EventComponentResumed",
        OmxEventType::DynamicResourcesAvailable => "OMX_EventDynamicResourcesAvailable",
        OmxEventType::PortFormatDetected => "OMX_EventPortFormatDetected",
        OmxEventType::Other(_) => "OMX_EventUnknown",
    }
}

/// Equivalent to `ErrorToString`.
pub const fn error_to_string(error: OmxErrorType) -> &'static str {
    match error {
        OmxErrorType::None => "OMX_ErrorNone",
        OmxErrorType::InsufficientResources => "OMX_ErrorInsufficientResources",
        OmxErrorType::Undefined => "OMX_ErrorUndefined",
        OmxErrorType::InvalidComponentName => "OMX_ErrorInvalidComponentName",
        OmxErrorType::ComponentNotFound => "OMX_ErrorComponentNotFound",
        OmxErrorType::InvalidComponent => "OMX_ErrorInvalidComponent",
        OmxErrorType::BadParameter => "OMX_ErrorBadParameter",
        OmxErrorType::NotImplemented => "OMX_ErrorNotImplemented",
        OmxErrorType::Underflow => "OMX_ErrorUnderflow",
        OmxErrorType::Overflow => "OMX_ErrorOverflow",
        OmxErrorType::Hardware => "OMX_ErrorHardware",
        OmxErrorType::InvalidState => "OMX_ErrorInvalidState",
        OmxErrorType::StreamCorrupt => "OMX_ErrorStreamCorrupt",
        OmxErrorType::PortsNotCompatible => "OMX_ErrorPortsNotCompatible",
        OmxErrorType::ResourcesLost => "OMX_ErrorResourcesLost",
        OmxErrorType::NoMore => "OMX_ErrorNoMore",
        OmxErrorType::VersionMismatch => "OMX_ErrorVersionMismatch",
        OmxErrorType::NotReady => "OMX_ErrorNotReady",
        OmxErrorType::Timeout => "OMX_ErrorTimeout",
        OmxErrorType::SameState => "OMX_ErrorSameState",
        OmxErrorType::ResourcesPreempted => "OMX_ErrorResourcesPreempted",
        OmxErrorType::PortUnresponsiveDuringAllocation => "OMX_ErrorPortUnresponsiveDuringAllocation",
        OmxErrorType::PortUnresponsiveDuringDeallocation => "OMX_ErrorPortUnresponsiveDuringDeallocation",
        OmxErrorType::PortUnresponsiveDuringStop => "OMX_ErrorPortUnresponsiveDuringStop",
        OmxErrorType::IncorrectStateTransition => "OMX_ErrorIncorrectStateTransition",
        OmxErrorType::IncorrectStateOperation => "OMX_ErrorIncorrectStateOperation",
        OmxErrorType::UnsupportedSetting => "OMX_ErrorUnsupportedSetting",
        OmxErrorType::UnsupportedIndex => "OMX_ErrorUnsupportedIndex",
        OmxErrorType::BadPortIndex => "OMX_ErrorBadPortIndex",
        OmxErrorType::PortUnpopulated => "OMX_ErrorPortUnpopulated",
        OmxErrorType::ComponentSuspended => "OMX_ErrorComponentSuspended",
        OmxErrorType::DynamicResourcesUnavailable => "OMX_ErrorDynamicResourcesUnavailable",
        OmxErrorType::MbErrorsInFrame => "OMX_ErrorMbErrorsInFrame",
        OmxErrorType::FormatNotDetected => "OMX_ErrorFormatNotDetected",
        OmxErrorType::ContentPipeOpenFailed => "OMX_ErrorContentPipeOpenFailed",
        OmxErrorType::ContentPipeCreationFailed => "OMX_ErrorContentPipeCreationFailed",
        OmxErrorType::SeperateTablesUsed => "OMX_ErrorSeperateTablesUsed",
        OmxErrorType::TunnelingUnsupported => "OMX_ErrorTunnelingUnsupported",
        OmxErrorType::Other(_) => "OMX_ErrorUnknown",
    }
}

// =============================================================================
// Codec quirks (`OMXCODEC_*`)
// =============================================================================

pub const OMXCODEC_NO_QUIRKS: u32 = 0;
pub const OMXCODEC_QUIRKS_NEED_CSD: u32 = 0x1;
pub const OMXCODEC_VIDEO_QUIRKS_IGNORE_PADDING: u32 = 0x2;
pub const OMXCODEC_VIDEO_QUIRKS_SUPPORT_INTERLACED: u32 = 0x4;
pub const OMXCODEC_AUDIO_QUIRKS_NEED_CHANNELS: u32 = 0x8;

/// Strongly-typed bitmask for OpenMAX codec quirks (`OMXCodec_GetQuirks`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxCodecQuirks(pub u32);

impl OmxCodecQuirks {
    pub const NONE: Self = Self(OMXCODEC_NO_QUIRKS);
    pub const NEED_CSD: Self = Self(OMXCODEC_QUIRKS_NEED_CSD);
    pub const VIDEO_IGNORE_PADDING: Self = Self(OMXCODEC_VIDEO_QUIRKS_IGNORE_PADDING);
    pub const VIDEO_SUPPORT_INTERLACED: Self = Self(OMXCODEC_VIDEO_QUIRKS_SUPPORT_INTERLACED);
    pub const AUDIO_NEED_CHANNELS: Self = Self(OMXCODEC_AUDIO_QUIRKS_NEED_CHANNELS);

    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }
}

// =============================================================================
// Vendor-specific color formats & indices
// =============================================================================

pub const OMX_QCOM_COLOR_FORMAT_YVU420_SEMI_PLANAR: u32 = 0x7FA3_0C00;
pub const OMX_TI_COLOR_FORMAT_YUV420_PACKED_SEMI_PLANAR: u32 = 0x7F00_0100;
pub const QOMX_COLOR_FORMAT_YUV420_PACKED_SEMI_PLANAR_64X32_TILE_2M8KA: u32 = 0x7FA3_0C03;
pub const OMX_QCOM_COLOR_FORMAT_YUV420_PACKED_SEMI_PLANAR_32M: u32 = 0x7FA3_0C04;
pub const OMX_INDEX_VENDOR_SET_YUV420P_MODE: u32 = 0x7F00_0003;

// =============================================================================
// OpenMAX coding/color/index identifiers & API contracts
// =============================================================================

/// OpenMAX IL video coding type (`OMX_VIDEO_CODINGTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OmxVideoCodingType(pub u32);

/// OpenMAX IL audio coding type (`OMX_AUDIO_CODINGTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OmxAudioCodingType(pub u32);

/// OpenMAX IL color format type (`OMX_COLOR_FORMATTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OmxColorFormatType(pub u32);

/// OpenMAX IL parameter/config index (`OMX_INDEXTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OmxIndexType(pub u32);

/// Chroma layout measurements returned by `get_vlc_chroma_sizes`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ChromaSizeInfo {
    pub size: u32,
    pub pitch: u32,
    pub chroma_pitch_div: u32,
}

/// Audio parameter bundle returned by `get_audio_parameters`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxAudioParameters {
    pub channels: u8,
    pub samplerate: u32,
    pub bitrate: u32,
    pub bps: u32,
    pub blocksize: u32,
}

/// Minimal elementary stream format descriptor used by the format mapping API contract.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OmxEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub profile: i32,
    pub level: i32,
    pub width: u32,
    pub height: u32,
    pub channels: u8,
    pub samplerate: u32,
    pub bitrate: u32,
}

/// Picture copy contract (`CopyOmxPicture` / `CopyVlcPicture`).
pub trait OmxPictureTransfer {
    fn copy_omx_picture(
        &mut self,
        color_format: OmxColorFormatType,
        slice_height: i32,
        src_stride: i32,
        src: &[u8],
        chroma_div: i32,
    ) -> VlcResult<()>;

    fn copy_vlc_picture(&mut self, src_planes: &[&[u8]], dst_buf: &mut [u8]) -> VlcResult<usize>;
}

/// Format, role, quirk, and H.264 profile mapping contract matching `omxil_utils.h`.
pub trait OmxCodecMapper {
    fn is_blacklisted(&self, name: &str) -> bool;
    fn get_quirks(&self, category: EsCategory, codec: VlcFourcc, name: &str) -> OmxCodecQuirks;
    fn get_omx_video_format(&self, fmt: &OmxEsFormat) -> OmxVideoCodingType;
    fn get_vlc_video_format(&self, omx_codec: OmxVideoCodingType) -> VlcFourcc;
    fn get_omx_audio_format(&self, fourcc: VlcFourcc) -> OmxAudioCodingType;
    fn omx_to_vlc_audio_format(&self, omx_codec: OmxAudioCodingType) -> VlcFourcc;
    fn get_omx_role(&self, fmt: &OmxEsFormat, encoder: bool) -> Option<&'static str>;
    fn get_omx_chroma_format(&self, fourcc: VlcFourcc) -> OmxColorFormatType;
    fn get_vlc_chroma_format(&self, omx_color: OmxColorFormatType) -> VlcFourcc;
    fn get_vlc_chroma_sizes(
        &self,
        fourcc: VlcFourcc,
        width: u32,
        height: u32,
    ) -> Option<ChromaSizeInfo>;
    fn convert_omx_to_profile_idc(&self, codec: VlcFourcc, profile_type: i32) -> i32;
}

/// Audio parameter get/set contract (`SetAudioParameters`, `GetAudioParameters`, `GetAudioParamSize`).
pub trait OmxAudioParamOps {
    fn set_audio_parameters(
        &mut self,
        param: &mut OmxFormatParam,
        port: u32,
        encoding: OmxAudioCodingType,
        codec: VlcFourcc,
        params: OmxAudioParameters,
    ) -> OmxErrorType;

    fn get_audio_parameters(
        &self,
        param: &mut OmxFormatParam,
        port: u32,
        encoding: OmxAudioCodingType,
    ) -> Result<OmxAudioParameters, OmxErrorType>;

    fn get_audio_param_size(&self, index: OmxIndexType) -> u32;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn omx_version_and_structure_init() {
        assert_eq!(OMX_VERSION_ANDROID, OmxVersion::new(1, 0, 0, 0));
        assert_eq!(OMX_VERSION_RPI, OmxVersion::new(1, 1, 2, 0));
        assert_eq!(OMX_VERSION_STANDARD, OmxVersion::new(1, 1, 1, 0));

        let param: OmxParamU32Type = omx_init_structure_with_version(OMX_VERSION_RPI);
        let (size, ver) = param.omx_header();
        assert_eq!(size, std::mem::size_of::<OmxParamU32Type>() as u32);
        assert_eq!(ver, OMX_VERSION_RPI);
        assert_eq!(param.n_u32, 0);

        let mut common = OmxParamU32Type {
            n_u32: 42,
            ..Default::default()
        };
        omx_init_common(&mut common);
        assert_eq!(common.header.n_version, OMX_VERSION_DEFAULT);
        assert_eq!(common.n_u32, 42);
    }

    #[test]
    fn omx_ticks_split_roundtrip() {
        let samples = [
            0_i64,
            1_i64,
            -1_i64,
            0x1_0000_0000_i64,
            -0x1_0000_0001_i64,
            i64::MIN,
            i64::MAX,
            CLOCK_FREQ * 1234 + 567,
        ];
        for &ts in &samples {
            let split = to_omx_ticks_split(ts);
            assert_eq!(from_omx_ticks_split(split), ts);
            assert_eq!(from_omx_ticks(to_omx_ticks(ts)), ts);
        }
    }

    #[test]
    fn omx_fifo_put_peek_get_and_timeout() {
        let fifo = OmxFifo::new();
        assert!(fifo.is_empty());
        assert_eq!(fifo.get_timeout(Duration::from_millis(1)), None);
        assert_eq!(fifo.get_timeout_ticks(0), None);

        fifo.put(10_u32);
        fifo.put(20_u32);
        assert_eq!(fifo.len(), 2);
        assert_eq!(fifo.peek_cloned(), Some(10));
        assert_eq!(fifo.get(), 10);
        assert_eq!(fifo.get_timeout_ticks(vlc_tick_from_ms(1)), Some(20));
        assert!(fifo.is_empty());
    }

    #[test]
    fn omx_event_queue_post_and_wait_specific() {
        let queue = OmxEventQueue::new();
        assert_eq!(
            queue.post(OmxEventType::Mark, 1, 2, None),
            OmxErrorType::None
        );
        assert_eq!(
            queue.post(
                OmxEventType::PortSettingsChanged,
                0,
                1,
                Some(OmxEventData::Text("port1".to_owned()))
            ),
            OmxErrorType::None
        );

        let ev = queue
            .wait_for_specific_event_timeout(
                OmxEventType::PortSettingsChanged,
                Duration::from_millis(5),
            )
            .expect("expected PortSettingsChanged event");
        assert_eq!(ev.data_2, 1);
        assert_eq!(
            OmxEventQueue::format_event(&ev),
            "OMX_EventPortSettingsChanged (0x00000000, 0x00000001)"
        );

        assert_eq!(
            queue.post(
                OmxEventType::Error,
                OmxErrorType::BadParameter.to_u32(),
                0,
                None
            ),
            OmxErrorType::None
        );
        assert_eq!(
            queue.wait_for_event_timeout(Duration::from_millis(5)),
            Err(OmxErrorType::BadParameter)
        );
    }

    #[test]
    fn quirks_vendor_formats_and_strings() {
        let quirks = OmxCodecQuirks::NEED_CSD.union(OmxCodecQuirks::VIDEO_IGNORE_PADDING);
        assert_eq!(quirks.bits(), 0x3);
        assert!(quirks.contains(OmxCodecQuirks::NEED_CSD));
        assert!(!quirks.contains(OmxCodecQuirks::AUDIO_NEED_CHANNELS));

        assert_eq!(OMX_QCOM_COLOR_FORMAT_YVU420_SEMI_PLANAR, 0x7FA3_0C00);
        assert_eq!(OMX_TI_COLOR_FORMAT_YUV420_PACKED_SEMI_PLANAR, 0x7F00_0100);
        assert_eq!(
            QOMX_COLOR_FORMAT_YUV420_PACKED_SEMI_PLANAR_64X32_TILE_2M8KA,
            0x7FA3_0C03
        );
        assert_eq!(
            OMX_QCOM_COLOR_FORMAT_YUV420_PACKED_SEMI_PLANAR_32M,
            0x7FA3_0C04
        );
        assert_eq!(OMX_INDEX_VENDOR_SET_YUV420P_MODE, 0x7F00_0003);

        assert_eq!(state_to_string(OmxStateType::Executing), "OMX_StateExecuting");
        assert_eq!(
            command_to_string(OmxCommandType::PortEnable),
            "OMX_CommandPortEnable"
        );
        assert_eq!(event_to_string(OmxEventType::BufferFlag), "OMX_EventBufferFlag");
        assert_eq!(
            error_to_string(OmxErrorType::InsufficientResources),
            "OMX_ErrorInsufficientResources"
        );
    }
}
