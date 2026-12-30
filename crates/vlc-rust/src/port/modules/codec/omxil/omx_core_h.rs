//! Pure-Rust port of `videolan/vlc` `modules/codec/omxil/OMX_Core.h`.
//!
//! # Provenance & Licensing
//! - Upstream VLC path: `modules/codec/omxil/OMX_Core.h` (~1431 LOC)
//! - VLC licensing: LGPL-2.1-or-later / GPL-2.0-or-later
//! - Upstream header copyright: Copyright (c) 2008 The Khronos Group Inc.
//!   (OpenMAX IL version 1.1.2, MIT-style Khronos permission notice).
//!
//! # Scope
//! Provides the OpenMAX IL 1.1.2 core enumerations, error codes, buffer flags,
//! buffer/extra-data/tunnel/priority/role structures, callback & component
//! interface traits, state-transition validation, and core registry APIs
//! (`OMX_Init`, `OMX_Deinit`, `OMX_ComponentNameEnum`, `OMX_GetHandle`,
//! `OMX_FreeHandle`, `OMX_SetupTunnel`, `OMX_GetContentPipe`,
//! `OMX_GetComponentsOfRole`, `OMX_GetRolesOfComponent`) in 100% safe Rust.

#![allow(non_camel_case_types, non_upper_case_globals)]

use std::any::Any;
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::sync::Arc;

#[allow(unused_imports)]
use crate::prelude::*;

// ---------------------------------------------------------------------------
// Foundational OpenMAX IL primitive aliases (self-contained from OMX_Types.h
// and OMX_Index.h so this module requires no sibling header modules)
// ---------------------------------------------------------------------------

pub type OMX_U8 = u8;
pub type OMX_S8 = i8;
pub type OMX_U16 = u16;
pub type OMX_S16 = i16;
pub type OMX_U32 = u32;
pub type OMX_S32 = i32;
pub type OMX_U64 = u64;
pub type OMX_S64 = i64;

/// Microsecond-resolution OpenMAX IL timestamp (`OMX_TICKS`).
pub type OmxTicks = i64;
pub type OMX_TICKS = OmxTicks;

/// Number of `OMX_TICKS` units per second (1 MHz, matching VLC's `CLOCK_FREQ`).
pub const OMX_TICKS_PER_SECOND: i64 = CLOCK_FREQ;

/// Wildcard index selecting all entities/ports (`OMX_ALL`).
pub const OMX_ALL: u32 = 0xFFFF_FFFF;

/// Component name and role names are limited to 128 bytes including trailing NUL.
pub const OMX_MAX_STRINGNAME_SIZE: usize = 128;

/// 128-byte unique runtime component identifier (`OMX_UUIDTYPE`).
pub type OmxUuid = [u8; 128];
pub type OMX_UUIDTYPE = OmxUuid;

/// Opaque type-erased shared payload replacing `OMX_PTR` in safe Rust.
pub type OmxAnyPtr = Arc<dyn Any + Send + Sync>;

/// Safe opaque handle identifier replacing `OMX_HANDLETYPE`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct OmxHandleId(pub u64);

pub type OMX_HANDLETYPE = OmxHandleId;

/// OpenMAX IL parameter/configuration index (`OMX_INDEXTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct OmxIndexType(pub u32);

pub type OMX_INDEXTYPE = OmxIndexType;

impl OmxIndexType {
    pub const KHRONOS_EXTENSIONS: u32 = 0x6F00_0000;
    pub const VENDOR_START_UNUSED: u32 = 0x7F00_0000;
    pub const MAX: u32 = 0x7FFF_FFFF;

    pub const fn new(raw: u32) -> Self {
        Self(raw)
    }

    pub const fn is_vendor_extension(self) -> bool {
        self.0 >= Self::VENDOR_START_UNUSED && self.0 < Self::MAX
    }
}

/// Component/structure version word (`OMX_VERSIONTYPE`).
///
/// Mirrors the C union layout (`nVersionMajor`, `nVersionMinor`, `nRevision`,
/// `nStep` packed into little-endian `u32` `nVersion`) without `unsafe`.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxVersionType {
    raw: u32,
}

pub type OMX_VERSIONTYPE = OmxVersionType;

impl OmxVersionType {
    /// Standard OpenMAX IL 1.1.0.0 structure version.
    pub const SPEC_1_1_0: Self = Self::from_parts(1, 1, 0, 0);
    /// OpenMAX IL 1.1.2.0 specification version.
    pub const SPEC_1_1_2: Self = Self::from_parts(1, 1, 2, 0);

    pub const fn from_parts(major: u8, minor: u8, revision: u8, step: u8) -> Self {
        Self {
            raw: u32::from_le_bytes([major, minor, revision, step]),
        }
    }

    pub const fn from_u32(n_version: u32) -> Self {
        Self { raw: n_version }
    }

    pub const fn as_u32(self) -> u32 {
        self.raw
    }

    pub const fn major(self) -> u8 {
        self.raw.to_le_bytes()[0]
    }

    pub const fn minor(self) -> u8 {
        self.raw.to_le_bytes()[1]
    }

    pub const fn revision(self) -> u8 {
        self.raw.to_le_bytes()[2]
    }

    pub const fn step(self) -> u8 {
        self.raw.to_le_bytes()[3]
    }
}

impl fmt::Debug for OmxVersionType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "OmxVersionType({}.{}.{}.{})",
            self.major(),
            self.minor(),
            self.revision(),
            self.step()
        )
    }
}

impl fmt::Display for OmxVersionType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}.{}.{}.{}",
            self.major(),
            self.minor(),
            self.revision(),
            self.step()
        )
    }
}

/// Application mark token passed with `OMX_CommandMarkBuffer` (`OMX_MARKTYPE`).
#[derive(Clone, Debug, Default)]
pub struct OmxMark {
    pub mark_target_component: Option<OmxHandleId>,
    pub mark_data: Option<OmxAnyPtr>,
}

pub type OMX_MARKTYPE = OmxMark;

// ---------------------------------------------------------------------------
// OMX_COMMANDTYPE
// ---------------------------------------------------------------------------

/// Specifies the action in `OMX_SendCommand` (`OMX_COMMANDTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum OmxCommand {
    /// Change the component state.
    StateSet = 0,
    /// Flush the data queue(s) of a component.
    Flush = 1,
    /// Disable a port on a component.
    PortDisable = 2,
    /// Enable a port on a component.
    PortEnable = 3,
    /// Mark a component/buffer for observation.
    MarkBuffer = 4,
    /// Reserved region for introducing Khronos Standard Extensions.
    KhronosExtensions = 0x6F00_0000,
    /// Reserved region for introducing Vendor Extensions.
    VendorStartUnused = 0x7F00_0000,
    /// Maximum enum value sentinel.
    Max = 0x7FFF_FFFF,
}

pub type OMX_COMMANDTYPE = OmxCommand;

pub const OMX_CommandStateSet: OmxCommand = OmxCommand::StateSet;
pub const OMX_CommandFlush: OmxCommand = OmxCommand::Flush;
pub const OMX_CommandPortDisable: OmxCommand = OmxCommand::PortDisable;
pub const OMX_CommandPortEnable: OmxCommand = OmxCommand::PortEnable;
pub const OMX_CommandMarkBuffer: OmxCommand = OmxCommand::MarkBuffer;
pub const OMX_CommandKhronosExtensions: OmxCommand = OmxCommand::KhronosExtensions;
pub const OMX_CommandVendorStartUnused: OmxCommand = OmxCommand::VendorStartUnused;
pub const OMX_CommandMax: OmxCommand = OmxCommand::Max;

impl OmxCommand {
    pub const fn as_u32(self) -> u32 {
        self as u32
    }
}

impl TryFrom<u32> for OmxCommand {
    type Error = OmxError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::StateSet),
            1 => Ok(Self::Flush),
            2 => Ok(Self::PortDisable),
            3 => Ok(Self::PortEnable),
            4 => Ok(Self::MarkBuffer),
            0x6F00_0000 => Ok(Self::KhronosExtensions),
            0x7F00_0000 => Ok(Self::VendorStartUnused),
            0x7FFF_FFFF => Ok(Self::Max),
            _ => Err(OmxError::BadParameter),
        }
    }
}

// ---------------------------------------------------------------------------
// OMX_STATETYPE
// ---------------------------------------------------------------------------

/// Indicates or requests the component operational state (`OMX_STATETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum OmxState {
    /// Component has detected internal data structure corruption.
    Invalid = 0,
    /// Component has been loaded; only parameter/config calls are allowed.
    Loaded = 1,
    /// Component initialization is complete and resources are acquired.
    Idle = 2,
    /// Component is actively processing data buffers.
    Executing = 3,
    /// Component has received the pause command.
    Pause = 4,
    /// Component is waiting for resources (after preemption or before allocation).
    WaitForResources = 5,
    /// Reserved region for Khronos Standard Extensions.
    KhronosExtensions = 0x6F00_0000,
    /// Reserved region for Vendor Extensions.
    VendorStartUnused = 0x7F00_0000,
    /// Maximum enum value sentinel.
    Max = 0x7FFF_FFFF,
}

pub type OMX_STATETYPE = OmxState;

pub const OMX_StateInvalid: OmxState = OmxState::Invalid;
pub const OMX_StateLoaded: OmxState = OmxState::Loaded;
pub const OMX_StateIdle: OmxState = OmxState::Idle;
pub const OMX_StateExecuting: OmxState = OmxState::Executing;
pub const OMX_StatePause: OmxState = OmxState::Pause;
pub const OMX_StateWaitForResources: OmxState = OmxState::WaitForResources;
pub const OMX_StateKhronosExtensions: OmxState = OmxState::KhronosExtensions;
pub const OMX_StateVendorStartUnused: OmxState = OmxState::VendorStartUnused;
pub const OMX_StateMax: OmxState = OmxState::Max;

impl OmxState {
    pub const fn as_u32(self) -> u32 {
        self as u32
    }

    /// Validates an OpenMAX IL 1.1.2 component state transition.
    ///
    /// Returns `Ok(())` when `self -> target` is a permitted IL transition,
    /// `Err(OmxError::InvalidState)` if `self == OmxState::Invalid`,
    /// `Err(OmxError::SameState)` if `self == target`, or
    /// `Err(OmxError::IncorrectStateTransition)` otherwise.
    pub const fn validate_transition(self, target: Self) -> Result<(), OmxError> {
        if matches!(self, Self::Invalid) {
            return Err(OmxError::InvalidState);
        }
        if matches!(target, Self::Invalid) {
            return Ok(());
        }
        if (self as u32) == (target as u32) {
            return Err(OmxError::SameState);
        }
        let allowed = matches!(
            (self, target),
            (Self::Loaded, Self::Idle)
                | (Self::Loaded, Self::WaitForResources)
                | (Self::WaitForResources, Self::Loaded)
                | (Self::WaitForResources, Self::Idle)
                | (Self::Idle, Self::Loaded)
                | (Self::Idle, Self::Executing)
                | (Self::Idle, Self::Pause)
                | (Self::Executing, Self::Idle)
                | (Self::Executing, Self::Pause)
                | (Self::Pause, Self::Executing)
                | (Self::Pause, Self::Idle)
        );
        if allowed {
            Ok(())
        } else {
            Err(OmxError::IncorrectStateTransition)
        }
    }
}

impl TryFrom<u32> for OmxState {
    type Error = OmxError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Invalid),
            1 => Ok(Self::Loaded),
            2 => Ok(Self::Idle),
            3 => Ok(Self::Executing),
            4 => Ok(Self::Pause),
            5 => Ok(Self::WaitForResources),
            0x6F00_0000 => Ok(Self::KhronosExtensions),
            0x7F00_0000 => Ok(Self::VendorStartUnused),
            0x7FFF_FFFF => Ok(Self::Max),
            _ => Err(OmxError::BadParameter),
        }
    }
}

// ---------------------------------------------------------------------------
// OMX_ERRORTYPE
// ---------------------------------------------------------------------------

/// Standard OpenMAX IL errors (`OMX_ERRORTYPE`), including vendor range
/// `0x90000000..=0x9000FFFF`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum OmxError {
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
    /// Separate table information is being used (upstream spelling preserved).
    SeperateTablesUsed,
    TunnelingUnsupported,
    KhronosExtensions,
    VendorStartUnused,
    Max,
    /// Vendor-specific error in `0x90000000..=0x9000FFFF` (stored as signed `i32`).
    Vendor(i32),
    /// Any other unrecognized `OMX_S32` code.
    Unknown(i32),
}

pub type OMX_ERRORTYPE = OmxError;
pub type OmxResult<T> = Result<T, OmxError>;

pub const OMX_ErrorNone: OmxError = OmxError::None;
pub const OMX_ErrorInsufficientResources: OmxError = OmxError::InsufficientResources;
pub const OMX_ErrorUndefined: OmxError = OmxError::Undefined;
pub const OMX_ErrorInvalidComponentName: OmxError = OmxError::InvalidComponentName;
pub const OMX_ErrorComponentNotFound: OmxError = OmxError::ComponentNotFound;
pub const OMX_ErrorInvalidComponent: OmxError = OmxError::InvalidComponent;
pub const OMX_ErrorBadParameter: OmxError = OmxError::BadParameter;
pub const OMX_ErrorNotImplemented: OmxError = OmxError::NotImplemented;
pub const OMX_ErrorUnderflow: OmxError = OmxError::Underflow;
pub const OMX_ErrorOverflow: OmxError = OmxError::Overflow;
pub const OMX_ErrorHardware: OmxError = OmxError::Hardware;
pub const OMX_ErrorInvalidState: OmxError = OmxError::InvalidState;
pub const OMX_ErrorStreamCorrupt: OmxError = OmxError::StreamCorrupt;
pub const OMX_ErrorPortsNotCompatible: OmxError = OmxError::PortsNotCompatible;
pub const OMX_ErrorResourcesLost: OmxError = OmxError::ResourcesLost;
pub const OMX_ErrorNoMore: OmxError = OmxError::NoMore;
pub const OMX_ErrorVersionMismatch: OmxError = OmxError::VersionMismatch;
pub const OMX_ErrorNotReady: OmxError = OmxError::NotReady;
pub const OMX_ErrorTimeout: OmxError = OmxError::Timeout;
pub const OMX_ErrorSameState: OmxError = OmxError::SameState;
pub const OMX_ErrorResourcesPreempted: OmxError = OmxError::ResourcesPreempted;
pub const OMX_ErrorPortUnresponsiveDuringAllocation: OmxError =
    OmxError::PortUnresponsiveDuringAllocation;
pub const OMX_ErrorPortUnresponsiveDuringDeallocation: OmxError =
    OmxError::PortUnresponsiveDuringDeallocation;
pub const OMX_ErrorPortUnresponsiveDuringStop: OmxError = OmxError::PortUnresponsiveDuringStop;
pub const OMX_ErrorIncorrectStateTransition: OmxError = OmxError::IncorrectStateTransition;
pub const OMX_ErrorIncorrectStateOperation: OmxError = OmxError::IncorrectStateOperation;
pub const OMX_ErrorUnsupportedSetting: OmxError = OmxError::UnsupportedSetting;
pub const OMX_ErrorUnsupportedIndex: OmxError = OmxError::UnsupportedIndex;
pub const OMX_ErrorBadPortIndex: OmxError = OmxError::BadPortIndex;
pub const OMX_ErrorPortUnpopulated: OmxError = OmxError::PortUnpopulated;
pub const OMX_ErrorComponentSuspended: OmxError = OmxError::ComponentSuspended;
pub const OMX_ErrorDynamicResourcesUnavailable: OmxError = OmxError::DynamicResourcesUnavailable;
pub const OMX_ErrorMbErrorsInFrame: OmxError = OmxError::MbErrorsInFrame;
pub const OMX_ErrorFormatNotDetected: OmxError = OmxError::FormatNotDetected;
pub const OMX_ErrorContentPipeOpenFailed: OmxError = OmxError::ContentPipeOpenFailed;
pub const OMX_ErrorContentPipeCreationFailed: OmxError = OmxError::ContentPipeCreationFailed;
pub const OMX_ErrorSeperateTablesUsed: OmxError = OmxError::SeperateTablesUsed;
pub const OMX_ErrorTunnelingUnsupported: OmxError = OmxError::TunnelingUnsupported;
pub const OMX_ErrorKhronosExtensions: OmxError = OmxError::KhronosExtensions;
pub const OMX_ErrorVendorStartUnused: OmxError = OmxError::VendorStartUnused;
pub const OMX_ErrorMax: OmxError = OmxError::Max;

impl OmxError {
    pub const VENDOR_RANGE_START: u32 = 0x9000_0000;
    pub const VENDOR_RANGE_END: u32 = 0x9000_FFFF;

    pub const fn is_ok(self) -> bool {
        matches!(self, Self::None)
    }

    pub fn into_result(self) -> OmxResult<()> {
        if self.is_ok() { Ok(()) } else { Err(self) }
    }

    pub const fn as_i32(self) -> i32 {
        match self {
            Self::None => 0,
            Self::InsufficientResources => 0x8000_1000u32 as i32,
            Self::Undefined => 0x8000_1001u32 as i32,
            Self::InvalidComponentName => 0x8000_1002u32 as i32,
            Self::ComponentNotFound => 0x8000_1003u32 as i32,
            Self::InvalidComponent => 0x8000_1004u32 as i32,
            Self::BadParameter => 0x8000_1005u32 as i32,
            Self::NotImplemented => 0x8000_1006u32 as i32,
            Self::Underflow => 0x8000_1007u32 as i32,
            Self::Overflow => 0x8000_1008u32 as i32,
            Self::Hardware => 0x8000_1009u32 as i32,
            Self::InvalidState => 0x8000_100Au32 as i32,
            Self::StreamCorrupt => 0x8000_100Bu32 as i32,
            Self::PortsNotCompatible => 0x8000_100Cu32 as i32,
            Self::ResourcesLost => 0x8000_100Du32 as i32,
            Self::NoMore => 0x8000_100Eu32 as i32,
            Self::VersionMismatch => 0x8000_100Fu32 as i32,
            Self::NotReady => 0x8000_1010u32 as i32,
            Self::Timeout => 0x8000_1011u32 as i32,
            Self::SameState => 0x8000_1012u32 as i32,
            Self::ResourcesPreempted => 0x8000_1013u32 as i32,
            Self::PortUnresponsiveDuringAllocation => 0x8000_1014u32 as i32,
            Self::PortUnresponsiveDuringDeallocation => 0x8000_1015u32 as i32,
            Self::PortUnresponsiveDuringStop => 0x8000_1016u32 as i32,
            Self::IncorrectStateTransition => 0x8000_1017u32 as i32,
            Self::IncorrectStateOperation => 0x8000_1018u32 as i32,
            Self::UnsupportedSetting => 0x8000_1019u32 as i32,
            Self::UnsupportedIndex => 0x8000_101Au32 as i32,
            Self::BadPortIndex => 0x8000_101Bu32 as i32,
            Self::PortUnpopulated => 0x8000_101Cu32 as i32,
            Self::ComponentSuspended => 0x8000_101Du32 as i32,
            Self::DynamicResourcesUnavailable => 0x8000_101Eu32 as i32,
            Self::MbErrorsInFrame => 0x8000_101Fu32 as i32,
            Self::FormatNotDetected => 0x8000_1020u32 as i32,
            Self::ContentPipeOpenFailed => 0x8000_1021u32 as i32,
            Self::ContentPipeCreationFailed => 0x8000_1022u32 as i32,
            Self::SeperateTablesUsed => 0x8000_1023u32 as i32,
            Self::TunnelingUnsupported => 0x8000_1024u32 as i32,
            Self::KhronosExtensions => 0x8F00_0000u32 as i32,
            Self::VendorStartUnused => 0x9000_0000u32 as i32,
            Self::Max => 0x7FFF_FFFF,
            Self::Vendor(code) | Self::Unknown(code) => code,
        }
    }

    pub const fn from_i32(code: i32) -> Self {
        let u = code as u32;
        match u {
            0 => Self::None,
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
            0x8F00_0000 => Self::KhronosExtensions,
            0x9000_0000 => Self::VendorStartUnused,
            0x7FFF_FFFF => Self::Max,
            0x9000_0001..=0x9000_FFFF => Self::Vendor(code),
            _ => Self::Unknown(code),
        }
    }
}

impl fmt::Display for OmxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => write!(f, "OMX_ErrorNone"),
            Self::InsufficientResources => write!(f, "OMX_ErrorInsufficientResources"),
            Self::Undefined => write!(f, "OMX_ErrorUndefined"),
            Self::InvalidComponentName => write!(f, "OMX_ErrorInvalidComponentName"),
            Self::ComponentNotFound => write!(f, "OMX_ErrorComponentNotFound"),
            Self::InvalidComponent => write!(f, "OMX_ErrorInvalidComponent"),
            Self::BadParameter => write!(f, "OMX_ErrorBadParameter"),
            Self::NotImplemented => write!(f, "OMX_ErrorNotImplemented"),
            Self::Underflow => write!(f, "OMX_ErrorUnderflow"),
            Self::Overflow => write!(f, "OMX_ErrorOverflow"),
            Self::Hardware => write!(f, "OMX_ErrorHardware"),
            Self::InvalidState => write!(f, "OMX_ErrorInvalidState"),
            Self::StreamCorrupt => write!(f, "OMX_ErrorStreamCorrupt"),
            Self::PortsNotCompatible => write!(f, "OMX_ErrorPortsNotCompatible"),
            Self::ResourcesLost => write!(f, "OMX_ErrorResourcesLost"),
            Self::NoMore => write!(f, "OMX_ErrorNoMore"),
            Self::VersionMismatch => write!(f, "OMX_ErrorVersionMismatch"),
            Self::NotReady => write!(f, "OMX_ErrorNotReady"),
            Self::Timeout => write!(f, "OMX_ErrorTimeout"),
            Self::SameState => write!(f, "OMX_ErrorSameState"),
            Self::ResourcesPreempted => write!(f, "OMX_ErrorResourcesPreempted"),
            Self::PortUnresponsiveDuringAllocation => {
                write!(f, "OMX_ErrorPortUnresponsiveDuringAllocation")
            }
            Self::PortUnresponsiveDuringDeallocation => {
                write!(f, "OMX_ErrorPortUnresponsiveDuringDeallocation")
            }
            Self::PortUnresponsiveDuringStop => {
                write!(f, "OMX_ErrorPortUnresponsiveDuringStop")
            }
            Self::IncorrectStateTransition => write!(f, "OMX_ErrorIncorrectStateTransition"),
            Self::IncorrectStateOperation => write!(f, "OMX_ErrorIncorrectStateOperation"),
            Self::UnsupportedSetting => write!(f, "OMX_ErrorUnsupportedSetting"),
            Self::UnsupportedIndex => write!(f, "OMX_ErrorUnsupportedIndex"),
            Self::BadPortIndex => write!(f, "OMX_ErrorBadPortIndex"),
            Self::PortUnpopulated => write!(f, "OMX_ErrorPortUnpopulated"),
            Self::ComponentSuspended => write!(f, "OMX_ErrorComponentSuspended"),
            Self::DynamicResourcesUnavailable => {
                write!(f, "OMX_ErrorDynamicResourcesUnavailable")
            }
            Self::MbErrorsInFrame => write!(f, "OMX_ErrorMbErrorsInFrame"),
            Self::FormatNotDetected => write!(f, "OMX_ErrorFormatNotDetected"),
            Self::ContentPipeOpenFailed => write!(f, "OMX_ErrorContentPipeOpenFailed"),
            Self::ContentPipeCreationFailed => write!(f, "OMX_ErrorContentPipeCreationFailed"),
            Self::SeperateTablesUsed => write!(f, "OMX_ErrorSeperateTablesUsed"),
            Self::TunnelingUnsupported => write!(f, "OMX_ErrorTunnelingUnsupported"),
            Self::KhronosExtensions => write!(f, "OMX_ErrorKhronosExtensions"),
            Self::VendorStartUnused => write!(f, "OMX_ErrorVendorStartUnused"),
            Self::Max => write!(f, "OMX_ErrorMax"),
            Self::Vendor(c) => write!(f, "OMX_ErrorVendor(0x{:08X})", *c as u32),
            Self::Unknown(c) => write!(f, "OMX_ErrorUnknown(0x{:08X})", *c as u32),
        }
    }
}

impl std::error::Error for OmxError {}

impl From<OmxError> for VlcError {
    fn from(err: OmxError) -> Self {
        match err {
            OmxError::InsufficientResources | OmxError::DynamicResourcesUnavailable => {
                VlcError::NoMem
            }
            OmxError::Timeout => VlcError::Timeout,
            OmxError::ComponentNotFound | OmxError::NoMore => {
                VlcError::NotFound(err.to_string())
            }
            OmxError::NotImplemented
            | OmxError::UnsupportedSetting
            | OmxError::UnsupportedIndex
            | OmxError::TunnelingUnsupported => VlcError::Unsupported(err.to_string()),
            OmxError::BadParameter
            | OmxError::BadPortIndex
            | OmxError::InvalidComponentName => VlcError::InvalidArg(err.to_string()),
            OmxError::ContentPipeOpenFailed | OmxError::ContentPipeCreationFailed => {
                VlcError::Io(err.to_string())
            }
            _ => VlcError::Generic(err.to_string()),
        }
    }
}

// ---------------------------------------------------------------------------
// Component Registration, Priority Management & Role Parameters
// ---------------------------------------------------------------------------

/// Factory function instantiating an OpenMAX IL component (`OMX_COMPONENTINITTYPE`).
pub type OmxComponentFactory = Arc<dyn Fn() -> Box<dyn OmxComponent> + Send + Sync>;

/// Static/dynamic component registry entry (`OMX_COMPONENTREGISTERTYPE`).
#[derive(Clone)]
pub struct OmxComponentRegisterEntry {
    pub name: String,
    pub roles: Vec<String>,
    pub initialize: OmxComponentFactory,
}

pub type OMX_COMPONENTREGISTERTYPE = OmxComponentRegisterEntry;

impl fmt::Debug for OmxComponentRegisterEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OmxComponentRegisterEntry")
            .field("name", &self.name)
            .field("roles", &self.roles)
            .finish_non_exhaustive()
    }
}

/// Resource and policy management priority (`OMX_PRIORITYMGMTTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxPriorityMgmt {
    pub size: u32,
    pub version: OmxVersionType,
    pub group_priority: u32,
    pub group_id: u32,
}

pub type OMX_PRIORITYMGMTTYPE = OmxPriorityMgmt;

/// Standard component role parameter (`OMX_PARAM_COMPONENTROLETYPE`).
#[derive(Clone, Eq, PartialEq)]
pub struct OmxParamComponentRole {
    pub size: u32,
    pub version: OmxVersionType,
    pub role: [u8; OMX_MAX_STRINGNAME_SIZE],
}

pub type OMX_PARAM_COMPONENTROLETYPE = OmxParamComponentRole;

impl Default for OmxParamComponentRole {
    fn default() -> Self {
        Self {
            size: std::mem::size_of::<Self>() as u32,
            version: OmxVersionType::SPEC_1_1_2,
            role: [0u8; OMX_MAX_STRINGNAME_SIZE],
        }
    }
}

impl fmt::Debug for OmxParamComponentRole {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OmxParamComponentRole")
            .field("size", &self.size)
            .field("version", &self.version)
            .field("role", &self.role_str())
            .finish()
    }
}

impl OmxParamComponentRole {
    /// Writes a NUL-terminated role string into the 128-byte buffer.
    pub fn set_role(&mut self, role: &str) -> OmxResult<()> {
        let bytes = role.as_bytes();
        if bytes.len() >= OMX_MAX_STRINGNAME_SIZE {
            return Err(OmxError::BadParameter);
        }
        self.role.fill(0);
        self.role[..bytes.len()].copy_from_slice(bytes);
        Ok(())
    }

    /// Reads the NUL-terminated role string slice.
    pub fn role_str(&self) -> &str {
        let len = self
            .role
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(self.role.len());
        std::str::from_utf8(&self.role[..len]).unwrap_or("")
    }
}

// ---------------------------------------------------------------------------
// Buffer Flags & Buffer Header
// ---------------------------------------------------------------------------

pub const OMX_BUFFERFLAG_EOS: u32 = 0x0000_0001;
pub const OMX_BUFFERFLAG_STARTTIME: u32 = 0x0000_0002;
pub const OMX_BUFFERFLAG_DECODEONLY: u32 = 0x0000_0004;
pub const OMX_BUFFERFLAG_DATACORRUPT: u32 = 0x0000_0008;
pub const OMX_BUFFERFLAG_ENDOFFRAME: u32 = 0x0000_0010;
pub const OMX_BUFFERFLAG_SYNCFRAME: u32 = 0x0000_0020;
pub const OMX_BUFFERFLAG_EXTRADATA: u32 = 0x0000_0040;
pub const OMX_BUFFERFLAG_CODECCONFIG: u32 = 0x0000_0080;

/// Bitflags carried by `OmxBufferHeader::flags`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxBufferFlags(pub u32);

impl OmxBufferFlags {
    pub const EOS: Self = Self(OMX_BUFFERFLAG_EOS);
    pub const STARTTIME: Self = Self(OMX_BUFFERFLAG_STARTTIME);
    pub const DECODEONLY: Self = Self(OMX_BUFFERFLAG_DECODEONLY);
    pub const DATACORRUPT: Self = Self(OMX_BUFFERFLAG_DATACORRUPT);
    pub const ENDOFFRAME: Self = Self(OMX_BUFFERFLAG_ENDOFFRAME);
    pub const SYNCFRAME: Self = Self(OMX_BUFFERFLAG_SYNCFRAME);
    pub const EXTRADATA: Self = Self(OMX_BUFFERFLAG_EXTRADATA);
    pub const CODECCONFIG: Self = Self(OMX_BUFFERFLAG_CODECCONFIG);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }

    pub const fn is_eos(self) -> bool {
        self.contains(Self::EOS)
    }

    pub const fn is_starttime(self) -> bool {
        self.contains(Self::STARTTIME)
    }

    pub const fn is_decode_only(self) -> bool {
        self.contains(Self::DECODEONLY)
    }

    pub const fn is_data_corrupt(self) -> bool {
        self.contains(Self::DATACORRUPT)
    }

    pub const fn is_end_of_frame(self) -> bool {
        self.contains(Self::ENDOFFRAME)
    }

    pub const fn is_sync_frame(self) -> bool {
        self.contains(Self::SYNCFRAME)
    }

    pub const fn has_extra_data(self) -> bool {
        self.contains(Self::EXTRADATA)
    }

    pub const fn is_codec_config(self) -> bool {
        self.contains(Self::CODECCONFIG)
    }
}

/// Buffer header passed between IL client and component (`OMX_BUFFERHEADERTYPE`).
#[derive(Clone, Debug)]
pub struct OmxBufferHeader {
    pub size: u32,
    pub version: OmxVersionType,
    pub buffer: Vec<u8>,
    pub alloc_len: u32,
    pub filled_len: u32,
    pub offset: u32,
    pub app_private: Option<OmxAnyPtr>,
    pub platform_private: Option<OmxAnyPtr>,
    pub input_port_private: Option<OmxAnyPtr>,
    pub output_port_private: Option<OmxAnyPtr>,
    pub mark_target_component: Option<OmxHandleId>,
    pub mark_data: Option<OmxAnyPtr>,
    pub tick_count: u32,
    pub time_stamp: OmxTicks,
    pub flags: OmxBufferFlags,
    pub output_port_index: u32,
    pub input_port_index: u32,
}

pub type OMX_BUFFERHEADERTYPE = OmxBufferHeader;

impl Default for OmxBufferHeader {
    fn default() -> Self {
        Self {
            size: std::mem::size_of::<Self>() as u32,
            version: OmxVersionType::SPEC_1_1_2,
            buffer: Vec::new(),
            alloc_len: 0,
            filled_len: 0,
            offset: 0,
            app_private: None,
            platform_private: None,
            input_port_private: None,
            output_port_private: None,
            mark_target_component: None,
            mark_data: None,
            tick_count: 0,
            time_stamp: 0,
            flags: OmxBufferFlags::default(),
            output_port_index: 0,
            input_port_index: 0,
        }
    }
}

impl OmxBufferHeader {
    /// Allocates a new zeroed buffer header of `alloc_len` bytes.
    pub fn with_capacity(alloc_len: usize) -> OmxResult<Self> {
        let alloc_u32 = u32::try_from(alloc_len).map_err(|_| OmxError::BadParameter)?;
        Ok(Self {
            buffer: vec![0u8; alloc_len],
            alloc_len: alloc_u32,
            ..Self::default()
        })
    }

    /// Wraps an existing byte vector as the buffer payload.
    pub fn from_vec(data: Vec<u8>, filled_len: u32, offset: u32) -> OmxResult<Self> {
        let alloc_len = u32::try_from(data.len()).map_err(|_| OmxError::BadParameter)?;
        let end = offset
            .checked_add(filled_len)
            .ok_or(OmxError::BadParameter)?;
        if end > alloc_len {
            return Err(OmxError::BadParameter);
        }
        Ok(Self {
            buffer: data,
            alloc_len,
            filled_len,
            offset,
            ..Self::default()
        })
    }

    /// Returns the valid payload slice `buffer[offset..offset + filled_len]`.
    pub fn valid_slice(&self) -> OmxResult<&[u8]> {
        let start = self.offset as usize;
        let end = start
            .checked_add(self.filled_len as usize)
            .ok_or(OmxError::BadParameter)?;
        self.buffer
            .get(start..end)
            .ok_or(OmxError::BadParameter)
    }

    /// Converts the valid payload and timestamp into a `VlcFrame`.
    pub fn to_vlc_frame(&self) -> OmxResult<VlcFrame> {
        let payload = self.valid_slice()?.to_vec();
        let mut frame = VlcFrame::new(payload);
        frame.pts = if self.time_stamp >= 0 {
            self.time_stamp.saturating_add(VLC_TICK_0)
        } else {
            VLC_TICK_INVALID
        };
        frame.flags = self.flags.0;
        Ok(frame)
    }

    /// Builds an `OmxBufferHeader` from a `VlcFrame`.
    pub fn from_vlc_frame(frame: &VlcFrame, input_port_index: u32) -> OmxResult<Self> {
        let filled_len =
            u32::try_from(frame.data.len()).map_err(|_| OmxError::BadParameter)?;
        let mut hdr = Self::from_vec(frame.data.clone(), filled_len, 0)?;
        hdr.time_stamp = if frame.pts > VLC_TICK_INVALID {
            frame.pts.saturating_sub(VLC_TICK_0)
        } else {
            0
        };
        hdr.flags = OmxBufferFlags(frame.flags);
        hdr.input_port_index = input_port_index;
        Ok(hdr)
    }
}

// ---------------------------------------------------------------------------
// Extra Data
// ---------------------------------------------------------------------------

/// Possible extra-data payload types (`OMX_EXTRADATATYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum OmxExtraDataType {
    /// Indicates that no more extra data sections follow.
    None = 0,
    /// The data payload contains quantization data.
    Quantization = 1,
    /// Reserved region for Khronos Standard Extensions.
    KhronosExtensions = 0x6F00_0000,
    /// Reserved region for Vendor Extensions.
    VendorStartUnused = 0x7F00_0000,
    /// Maximum enum value sentinel.
    Max = 0x7FFF_FFFF,
}

pub type OMX_EXTRADATATYPE = OmxExtraDataType;

pub const OMX_ExtraDataNone: OmxExtraDataType = OmxExtraDataType::None;
pub const OMX_ExtraDataQuantization: OmxExtraDataType = OmxExtraDataType::Quantization;
pub const OMX_ExtraDataKhronosExtensions: OmxExtraDataType =
    OmxExtraDataType::KhronosExtensions;
pub const OMX_ExtraDataVendorStartUnused: OmxExtraDataType =
    OmxExtraDataType::VendorStartUnused;
pub const OMX_ExtraDataMax: OmxExtraDataType = OmxExtraDataType::Max;

impl TryFrom<u32> for OmxExtraDataType {
    type Error = OmxError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::None),
            1 => Ok(Self::Quantization),
            0x6F00_0000 => Ok(Self::KhronosExtensions),
            0x7F00_0000 => Ok(Self::VendorStartUnused),
            0x7FFF_FFFF => Ok(Self::Max),
            _ => Err(OmxError::BadParameter),
        }
    }
}

/// Extra-data section header and supporting payload (`OMX_OTHER_EXTRADATATYPE`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OmxOtherExtraData {
    pub size: u32,
    pub version: OmxVersionType,
    pub port_index: u32,
    pub extra_type: OmxExtraDataType,
    pub data_size: u32,
    pub data: Vec<u8>,
}

pub type OMX_OTHER_EXTRADATATYPE = OmxOtherExtraData;

impl OmxOtherExtraData {
    /// Parses a sequence of 32-bit-aligned `OMX_OTHER_EXTRADATATYPE` records
    /// from an extra-data byte slice appended after frame data.
    pub fn parse_chain(bytes: &[u8]) -> OmxResult<Vec<Self>> {
        // Minimum header: nSize(4) + nVersion(4) + nPortIndex(4) + eType(4) + nDataSize(4) = 20 bytes
        const HEADER_BYTES: usize = 20;
        let mut cursor = 0usize;
        let mut out = Vec::new();

        while cursor < bytes.len() {
            if bytes.len() - cursor < HEADER_BYTES {
                return Err(OmxError::StreamCorrupt);
            }
            let read_u32 = |off: usize| -> u32 {
                u32::from_le_bytes([
                    bytes[off],
                    bytes[off + 1],
                    bytes[off + 2],
                    bytes[off + 3],
                ])
            };
            let size = read_u32(cursor);
            let version = OmxVersionType::from_u32(read_u32(cursor + 4));
            let port_index = read_u32(cursor + 8);
            let extra_type = OmxExtraDataType::try_from(read_u32(cursor + 12))?;
            let data_size = read_u32(cursor + 16);

            let record_len = usize::try_from(size).map_err(|_| OmxError::StreamCorrupt)?;
            let payload_len = usize::try_from(data_size).map_err(|_| OmxError::StreamCorrupt)?;
            let record_end = cursor
                .checked_add(record_len)
                .ok_or(OmxError::StreamCorrupt)?;
            let payload_end_rel = HEADER_BYTES
                .checked_add(payload_len)
                .ok_or(OmxError::StreamCorrupt)?;
            if record_len < HEADER_BYTES || record_end > bytes.len() || payload_end_rel > record_len
            {
                return Err(OmxError::StreamCorrupt);
            }
            if extra_type == OmxExtraDataType::None {
                break;
            }
            let data_start = cursor + HEADER_BYTES;
            let data = bytes[data_start..data_start + payload_len].to_vec();
            out.push(Self {
                size,
                version,
                port_index,
                extra_type,
                data_size,
                data,
            });
            cursor += record_len;
        }
        Ok(out)
    }
}

// ---------------------------------------------------------------------------
// Port Parameters, Events & Callbacks
// ---------------------------------------------------------------------------

/// Domain port count & starting index (`OMX_PORT_PARAM_TYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxPortParam {
    pub size: u32,
    pub version: OmxVersionType,
    pub ports: u32,
    pub start_port_number: u32,
}

pub type OMX_PORT_PARAM_TYPE = OmxPortParam;

/// Component event notification types (`OMX_EVENTTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum OmxEventType {
    /// Component has successfully completed a command.
    CmdComplete = 0,
    /// Component has detected an error condition.
    Error = 1,
    /// Component has detected a buffer mark.
    Mark = 2,
    /// Component is reporting a port settings change.
    PortSettingsChanged = 3,
    /// Component has detected an EOS / buffer flag event.
    BufferFlag = 4,
    /// Component has been granted resources and transitions to Idle.
    ResourcesAcquired = 5,
    /// Component resumed due to reacquisition of resources.
    ComponentResumed = 6,
    /// Component has acquired previously unavailable dynamic resources.
    DynamicResourcesAvailable = 7,
    /// Component has detected a supported format.
    PortFormatDetected = 8,
    /// Reserved region for Khronos Standard Extensions.
    KhronosExtensions = 0x6F00_0000,
    /// Reserved region for Vendor Extensions.
    VendorStartUnused = 0x7F00_0000,
    /// Maximum enum value sentinel.
    Max = 0x7FFF_FFFF,
}

pub type OMX_EVENTTYPE = OmxEventType;

pub const OMX_EventCmdComplete: OmxEventType = OmxEventType::CmdComplete;
pub const OMX_EventError: OmxEventType = OmxEventType::Error;
pub const OMX_EventMark: OmxEventType = OmxEventType::Mark;
pub const OMX_EventPortSettingsChanged: OmxEventType = OmxEventType::PortSettingsChanged;
pub const OMX_EventBufferFlag: OmxEventType = OmxEventType::BufferFlag;
pub const OMX_EventResourcesAcquired: OmxEventType = OmxEventType::ResourcesAcquired;
pub const OMX_EventComponentResumed: OmxEventType = OmxEventType::ComponentResumed;
pub const OMX_EventDynamicResourcesAvailable: OmxEventType =
    OmxEventType::DynamicResourcesAvailable;
pub const OMX_EventPortFormatDetected: OmxEventType = OmxEventType::PortFormatDetected;
pub const OMX_EventKhronosExtensions: OmxEventType = OmxEventType::KhronosExtensions;
pub const OMX_EventVendorStartUnused: OmxEventType = OmxEventType::VendorStartUnused;
pub const OMX_EventMax: OmxEventType = OmxEventType::Max;

/// Application callback interface registered via `GetHandle` (`OMX_CALLBACKTYPE`).
pub trait OmxCallbacks: Send + Sync {
    fn event_handler(
        &self,
        component: OmxHandleId,
        app_data: Option<&(dyn Any + Send + Sync)>,
        event: OmxEventType,
        data1: u32,
        data2: u32,
        event_data: Option<&(dyn Any + Send + Sync)>,
    ) -> OmxError;

    fn empty_buffer_done(
        &self,
        component: OmxHandleId,
        app_data: Option<&(dyn Any + Send + Sync)>,
        buffer: OmxBufferHeader,
    ) -> OmxError;

    fn fill_buffer_done(
        &self,
        component: OmxHandleId,
        app_data: Option<&(dyn Any + Send + Sync)>,
        buffer: OmxBufferHeader,
    ) -> OmxError;
}

// ---------------------------------------------------------------------------
// Buffer Supplier & Tunneling
// ---------------------------------------------------------------------------

/// Port buffer supplier preference for tunneling (`OMX_BUFFERSUPPLIERTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum OmxBufferSupplier {
    /// Port supplying the buffers is unspecified / don't care.
    Unspecified = 0,
    /// Input port supplies the buffers.
    Input = 1,
    /// Output port supplies the buffers.
    Output = 2,
    /// Reserved region for Khronos Standard Extensions.
    KhronosExtensions = 0x6F00_0000,
    /// Reserved region for Vendor Extensions.
    VendorStartUnused = 0x7F00_0000,
    /// Maximum enum value sentinel.
    Max = 0x7FFF_FFFF,
}

pub type OMX_BUFFERSUPPLIERTYPE = OmxBufferSupplier;

pub const OMX_BufferSupplyUnspecified: OmxBufferSupplier = OmxBufferSupplier::Unspecified;
pub const OMX_BufferSupplyInput: OmxBufferSupplier = OmxBufferSupplier::Input;
pub const OMX_BufferSupplyOutput: OmxBufferSupplier = OmxBufferSupplier::Output;
pub const OMX_BufferSupplyKhronosExtensions: OmxBufferSupplier =
    OmxBufferSupplier::KhronosExtensions;
pub const OMX_BufferSupplyVendorStartUnused: OmxBufferSupplier =
    OmxBufferSupplier::VendorStartUnused;
pub const OMX_BufferSupplyMax: OmxBufferSupplier = OmxBufferSupplier::Max;

/// Buffer supplier parameter (`OMX_PARAM_BUFFERSUPPLIERTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OmxParamBufferSupplier {
    pub size: u32,
    pub version: OmxVersionType,
    pub port_index: u32,
    pub buffer_supplier: OmxBufferSupplier,
}

pub type OMX_PARAM_BUFFERSUPPLIERTYPE = OmxParamBufferSupplier;

/// Indicates that buffers received by an input port of a tunnel are read-only.
pub const OMX_PORTTUNNELFLAG_READONLY: u32 = 0x0000_0001;

/// Tunnel negotiation descriptor passed between ports (`OMX_TUNNELSETUPTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OmxTunnelSetup {
    pub tunnel_flags: u32,
    pub supplier: OmxBufferSupplier,
}

pub type OMX_TUNNELSETUPTYPE = OmxTunnelSetup;

impl Default for OmxTunnelSetup {
    fn default() -> Self {
        Self {
            tunnel_flags: 0,
            supplier: OmxBufferSupplier::Unspecified,
        }
    }
}

// ---------------------------------------------------------------------------
// Component Interface Trait & Macro-Equivalent Dispatch Functions
// ---------------------------------------------------------------------------

/// Metadata returned by `OMX_GetComponentVersion`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OmxComponentVersionInfo {
    pub component_name: String,
    pub component_version: OmxVersionType,
    pub spec_version: OmxVersionType,
    pub component_uuid: OmxUuid,
}

/// Safe trait representing an OpenMAX IL component (`OMX_COMPONENTTYPE`).
pub trait OmxComponent: Send + Sync {
    fn set_callbacks(
        &mut self,
        callbacks: Arc<dyn OmxCallbacks>,
        app_data: Option<OmxAnyPtr>,
    ) -> OmxError;

    fn get_component_version(&self) -> OmxResult<OmxComponentVersionInfo>;

    fn send_command(
        &mut self,
        cmd: OmxCommand,
        param: u32,
        cmd_data: Option<&OmxMark>,
    ) -> OmxError;

    fn get_parameter(&self, index: OmxIndexType, param: &mut dyn Any) -> OmxError;
    fn set_parameter(&mut self, index: OmxIndexType, param: &dyn Any) -> OmxError;
    fn get_config(&self, index: OmxIndexType, config: &mut dyn Any) -> OmxError;
    fn set_config(&mut self, index: OmxIndexType, config: &dyn Any) -> OmxError;

    fn get_extension_index(&self, parameter_name: &str) -> OmxResult<OmxIndexType>;
    fn get_state(&self) -> OmxResult<OmxState>;

    fn component_tunnel_request(
        &mut self,
        port: u32,
        tunneled_comp: Option<OmxHandleId>,
        tunneled_port: u32,
        tunnel_setup: Option<&mut OmxTunnelSetup>,
    ) -> OmxError;

    fn use_buffer(
        &mut self,
        port_index: u32,
        app_private: Option<OmxAnyPtr>,
        buffer: Vec<u8>,
    ) -> OmxResult<OmxBufferHeader>;

    fn allocate_buffer(
        &mut self,
        port_index: u32,
        app_private: Option<OmxAnyPtr>,
        size_bytes: u32,
    ) -> OmxResult<OmxBufferHeader>;

    fn free_buffer(&mut self, port_index: u32, buffer: OmxBufferHeader) -> OmxError;
    fn empty_this_buffer(&mut self, buffer: OmxBufferHeader) -> OmxError;
    fn fill_this_buffer(&mut self, buffer: OmxBufferHeader) -> OmxError;

    fn use_egl_image(
        &mut self,
        port_index: u32,
        app_private: Option<OmxAnyPtr>,
        egl_image: OmxAnyPtr,
    ) -> OmxResult<OmxBufferHeader> {
        let _ = (port_index, app_private, egl_image);
        Err(OmxError::NotImplemented)
    }

    fn component_deinit(&mut self) -> OmxError {
        OmxError::None
    }
}

/// Rust equivalent of `OMX_GetComponentVersion`.
pub fn omx_get_component_version(
    component: &dyn OmxComponent,
) -> OmxResult<OmxComponentVersionInfo> {
    component.get_component_version()
}

/// Rust equivalent of `OMX_SendCommand`.
pub fn omx_send_command(
    component: &mut dyn OmxComponent,
    cmd: OmxCommand,
    param: u32,
    cmd_data: Option<&OmxMark>,
) -> OmxError {
    component.send_command(cmd, param, cmd_data)
}

/// Rust equivalent of `OMX_GetParameter`.
pub fn omx_get_parameter(
    component: &dyn OmxComponent,
    param_index: OmxIndexType,
    param_struct: &mut dyn Any,
) -> OmxError {
    component.get_parameter(param_index, param_struct)
}

/// Rust equivalent of `OMX_SetParameter`.
pub fn omx_set_parameter(
    component: &mut dyn OmxComponent,
    param_index: OmxIndexType,
    param_struct: &dyn Any,
) -> OmxError {
    component.set_parameter(param_index, param_struct)
}

/// Rust equivalent of `OMX_GetConfig`.
pub fn omx_get_config(
    component: &dyn OmxComponent,
    config_index: OmxIndexType,
    config_struct: &mut dyn Any,
) -> OmxError {
    component.get_config(config_index, config_struct)
}

/// Rust equivalent of `OMX_SetConfig`.
pub fn omx_set_config(
    component: &mut dyn OmxComponent,
    config_index: OmxIndexType,
    config_struct: &dyn Any,
) -> OmxError {
    component.set_config(config_index, config_struct)
}

/// Rust equivalent of `OMX_GetExtensionIndex`.
pub fn omx_get_extension_index(
    component: &dyn OmxComponent,
    parameter_name: &str,
) -> OmxResult<OmxIndexType> {
    if parameter_name.len() >= OMX_MAX_STRINGNAME_SIZE {
        return Err(OmxError::BadParameter);
    }
    component.get_extension_index(parameter_name)
}

/// Rust equivalent of `OMX_GetState`.
pub fn omx_get_state(component: &dyn OmxComponent) -> OmxResult<OmxState> {
    component.get_state()
}

/// Rust equivalent of `OMX_UseBuffer`.
pub fn omx_use_buffer(
    component: &mut dyn OmxComponent,
    port_index: u32,
    app_private: Option<OmxAnyPtr>,
    buffer: Vec<u8>,
) -> OmxResult<OmxBufferHeader> {
    component.use_buffer(port_index, app_private, buffer)
}

/// Rust equivalent of `OMX_AllocateBuffer`.
pub fn omx_allocate_buffer(
    component: &mut dyn OmxComponent,
    port_index: u32,
    app_private: Option<OmxAnyPtr>,
    size_bytes: u32,
) -> OmxResult<OmxBufferHeader> {
    component.allocate_buffer(port_index, app_private, size_bytes)
}

/// Rust equivalent of `OMX_FreeBuffer`.
pub fn omx_free_buffer(
    component: &mut dyn OmxComponent,
    port_index: u32,
    buffer: OmxBufferHeader,
) -> OmxError {
    component.free_buffer(port_index, buffer)
}

/// Rust equivalent of `OMX_EmptyThisBuffer`.
pub fn omx_empty_this_buffer(
    component: &mut dyn OmxComponent,
    buffer: OmxBufferHeader,
) -> OmxError {
    component.empty_this_buffer(buffer)
}

/// Rust equivalent of `OMX_FillThisBuffer`.
pub fn omx_fill_this_buffer(
    component: &mut dyn OmxComponent,
    buffer: OmxBufferHeader,
) -> OmxError {
    component.fill_this_buffer(buffer)
}

/// Rust equivalent of `OMX_UseEGLImage`.
pub fn omx_use_egl_image(
    component: &mut dyn OmxComponent,
    port_index: u32,
    app_private: Option<OmxAnyPtr>,
    egl_image: OmxAnyPtr,
) -> OmxResult<OmxBufferHeader> {
    component.use_egl_image(port_index, app_private, egl_image)
}

// ---------------------------------------------------------------------------
// OpenMAX IL Core API (`OMX_Init`, `OMX_Deinit`, `OMX_GetHandle`, etc.)
// ---------------------------------------------------------------------------

/// Core runtime registry implementing the `OMX_Core.h` core entry points.
#[derive(Default)]
pub struct OmxCoreRegistry {
    initialized: bool,
    components: BTreeMap<String, OmxComponentRegisterEntry>,
    instances: HashMap<OmxHandleId, Box<dyn OmxComponent>>,
    next_handle_id: u64,
}

impl OmxCoreRegistry {
    pub fn new() -> Self {
        Self {
            initialized: false,
            components: BTreeMap::new(),
            instances: HashMap::new(),
            next_handle_id: 1,
        }
    }

    /// Registers a component implementation with its supported standard roles.
    pub fn register_component(&mut self, entry: OmxComponentRegisterEntry) -> OmxResult<()> {
        if entry.name.is_empty() || entry.name.len() >= OMX_MAX_STRINGNAME_SIZE {
            return Err(OmxError::InvalidComponentName);
        }
        for role in &entry.roles {
            if role.is_empty() || role.len() >= OMX_MAX_STRINGNAME_SIZE {
                return Err(OmxError::BadParameter);
            }
        }
        self.components.insert(entry.name.clone(), entry);
        Ok(())
    }

    /// Initializes the OMX core (`OMX_Init`).
    pub fn init(&mut self) -> OmxResult<()> {
        if self.initialized {
            return Err(OmxError::InvalidState);
        }
        self.initialized = true;
        Ok(())
    }

    /// Deinitializes the OMX core (`OMX_Deinit`).
    ///
    /// Returns an error if components are still loaded.
    pub fn deinit(&mut self) -> OmxResult<()> {
        if !self.initialized {
            return Err(OmxError::InvalidState);
        }
        if !self.instances.is_empty() {
            return Err(OmxError::InsufficientResources);
        }
        self.initialized = false;
        Ok(())
    }

    pub const fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Enumerates recognized component names by index (`OMX_ComponentNameEnum`).
    pub fn component_name_enum(&self, index: u32) -> OmxResult<String> {
        if !self.initialized {
            return Err(OmxError::InvalidState);
        }
        self.components
            .keys()
            .nth(index as usize)
            .cloned()
            .ok_or(OmxError::NoMore)
    }

    /// Instantiates a component and returns its handle (`OMX_GetHandle`).
    pub fn get_handle(
        &mut self,
        component_name: &str,
        app_data: Option<OmxAnyPtr>,
        callbacks: Arc<dyn OmxCallbacks>,
    ) -> OmxResult<OmxHandleId> {
        if !self.initialized {
            return Err(OmxError::InvalidState);
        }
        if component_name.is_empty() || component_name.len() >= OMX_MAX_STRINGNAME_SIZE {
            return Err(OmxError::InvalidComponentName);
        }
        let entry = self
            .components
            .get(component_name)
            .ok_or(OmxError::ComponentNotFound)?;
        let mut instance = (entry.initialize)();
        let cb_err = instance.set_callbacks(callbacks, app_data);
        if !cb_err.is_ok() {
            return Err(cb_err);
        }
        let id = OmxHandleId(self.next_handle_id);
        self.next_handle_id = self.next_handle_id.saturating_add(1);
        self.instances.insert(id, instance);
        Ok(id)
    }

    /// Looks up an active component instance by handle.
    pub fn get_instance(&self, handle: OmxHandleId) -> OmxResult<&dyn OmxComponent> {
        self.instances
            .get(&handle)
            .map(|c| c.as_ref())
            .ok_or(OmxError::InvalidComponent)
    }

    /// Looks up a mutable active component instance by handle.
    pub fn get_instance_mut(&mut self, handle: OmxHandleId) -> OmxResult<&mut dyn OmxComponent> {
        match self.instances.get_mut(&handle) {
            Some(c) => Ok(c.as_mut()),
            None => Err(OmxError::InvalidComponent),
        }
    }

    /// Deinitializes and unloads a component handle (`OMX_FreeHandle`).
    pub fn free_handle(&mut self, handle: OmxHandleId) -> OmxResult<()> {
        if !self.initialized {
            return Err(OmxError::InvalidState);
        }
        let mut comp = self
            .instances
            .remove(&handle)
            .ok_or(OmxError::InvalidComponent)?;
        comp.component_deinit().into_result()
    }

    /// Connects an output port to an input port (`OMX_SetupTunnel`), or
    /// configures either port for IL-client communication when the peer is `None`.
    pub fn setup_tunnel(
        &mut self,
        output: Option<(OmxHandleId, u32)>,
        input: Option<(OmxHandleId, u32)>,
    ) -> OmxResult<()> {
        if !self.initialized {
            return Err(OmxError::InvalidState);
        }
        match (output, input) {
            (None, None) => Err(OmxError::BadParameter),
            (Some((h_out, p_out)), None) => {
                let out_comp = self
                    .instances
                    .get_mut(&h_out)
                    .ok_or(OmxError::InvalidComponent)?;
                out_comp
                    .component_tunnel_request(p_out, None, 0, None)
                    .into_result()
            }
            (None, Some((h_in, p_in))) => {
                let in_comp = self
                    .instances
                    .get_mut(&h_in)
                    .ok_or(OmxError::InvalidComponent)?;
                in_comp
                    .component_tunnel_request(p_in, None, 0, None)
                    .into_result()
            }
            (Some((h_out, p_out)), Some((h_in, p_in))) => {
                let mut setup = OmxTunnelSetup::default();
                if h_out == h_in {
                    let comp = self
                        .instances
                        .get_mut(&h_out)
                        .ok_or(OmxError::InvalidComponent)?;
                    let err_out = comp.component_tunnel_request(
                        p_out,
                        Some(h_in),
                        p_in,
                        Some(&mut setup),
                    );
                    if !err_out.is_ok() {
                        let _ = comp.component_tunnel_request(p_out, None, 0, None);
                        return Err(err_out);
                    }
                    let err_in = comp.component_tunnel_request(
                        p_in,
                        Some(h_out),
                        p_out,
                        Some(&mut setup),
                    );
                    if !err_in.is_ok() {
                        let _ = comp.component_tunnel_request(p_out, None, 0, None);
                        let _ = comp.component_tunnel_request(p_in, None, 0, None);
                        return Err(err_in);
                    }
                    return Ok(());
                }

                let mut out_comp = self
                    .instances
                    .remove(&h_out)
                    .ok_or(OmxError::InvalidComponent)?;
                let mut in_comp = match self.instances.remove(&h_in) {
                    Some(c) => c,
                    None => {
                        self.instances.insert(h_out, out_comp);
                        return Err(OmxError::InvalidComponent);
                    }
                };

                let res = (|| -> OmxResult<()> {
                    let err_out = out_comp.component_tunnel_request(
                        p_out,
                        Some(h_in),
                        p_in,
                        Some(&mut setup),
                    );
                    if !err_out.is_ok() {
                        let _ = out_comp.component_tunnel_request(p_out, None, 0, None);
                        return Err(err_out);
                    }
                    let err_in = in_comp.component_tunnel_request(
                        p_in,
                        Some(h_out),
                        p_out,
                        Some(&mut setup),
                    );
                    if !err_in.is_ok() {
                        let _ = out_comp.component_tunnel_request(p_out, None, 0, None);
                        let _ = in_comp.component_tunnel_request(p_in, None, 0, None);
                        return Err(err_in);
                    }
                    Ok(())
                })();

                self.instances.insert(h_out, out_comp);
                self.instances.insert(h_in, in_comp);
                res
            }
        }
    }

    /// Acquires a content pipe handle for `uri` (`OMX_GetContentPipe`).
    pub fn get_content_pipe(&self, uri: &str) -> OmxResult<OmxHandleId> {
        if !self.initialized {
            return Err(OmxError::InvalidState);
        }
        if uri.is_empty() {
            return Err(OmxError::ContentPipeOpenFailed);
        }
        Err(OmxError::NotImplemented)
    }

    /// Returns all registered component names implementing `role`
    /// (`OMX_GetComponentsOfRole`).
    pub fn get_components_of_role(&self, role: &str) -> OmxResult<Vec<String>> {
        if !self.initialized {
            return Err(OmxError::InvalidState);
        }
        if role.is_empty() || role.len() >= OMX_MAX_STRINGNAME_SIZE {
            return Err(OmxError::BadParameter);
        }
        Ok(self
            .components
            .values()
            .filter(|entry| entry.roles.iter().any(|r| r == role))
            .map(|entry| entry.name.clone())
            .collect())
    }

    /// Returns all roles supported by `component_name` (`OMX_GetRolesOfComponent`).
    pub fn get_roles_of_component(&self, component_name: &str) -> OmxResult<Vec<String>> {
        if !self.initialized {
            return Err(OmxError::InvalidState);
        }
        if component_name.is_empty() || component_name.len() >= OMX_MAX_STRINGNAME_SIZE {
            return Err(OmxError::InvalidComponentName);
        }
        let entry = self
            .components
            .get(component_name)
            .ok_or(OmxError::ComponentNotFound)?;
        Ok(entry.roles.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DummyCallbacks;
    impl OmxCallbacks for DummyCallbacks {
        fn event_handler(
            &self,
            _component: OmxHandleId,
            _app_data: Option<&(dyn Any + Send + Sync)>,
            _event: OmxEventType,
            _data1: u32,
            _data2: u32,
            _event_data: Option<&(dyn Any + Send + Sync)>,
        ) -> OmxError {
            OmxError::None
        }

        fn empty_buffer_done(
            &self,
            _component: OmxHandleId,
            _app_data: Option<&(dyn Any + Send + Sync)>,
            _buffer: OmxBufferHeader,
        ) -> OmxError {
            OmxError::None
        }

        fn fill_buffer_done(
            &self,
            _component: OmxHandleId,
            _app_data: Option<&(dyn Any + Send + Sync)>,
            _buffer: OmxBufferHeader,
        ) -> OmxError {
            OmxError::None
        }
    }

    struct DummyComponent {
        state: OmxState,
        name: String,
    }

    impl OmxComponent for DummyComponent {
        fn set_callbacks(
            &mut self,
            _callbacks: Arc<dyn OmxCallbacks>,
            _app_data: Option<OmxAnyPtr>,
        ) -> OmxError {
            OmxError::None
        }

        fn get_component_version(&self) -> OmxResult<OmxComponentVersionInfo> {
            Ok(OmxComponentVersionInfo {
                component_name: self.name.clone(),
                component_version: OmxVersionType::from_parts(1, 0, 0, 0),
                spec_version: OmxVersionType::SPEC_1_1_2,
                component_uuid: [0u8; 128],
            })
        }

        fn send_command(
            &mut self,
            cmd: OmxCommand,
            param: u32,
            _cmd_data: Option<&OmxMark>,
        ) -> OmxError {
            match cmd {
                OmxCommand::StateSet => match OmxState::try_from(param) {
                    Ok(target) => match self.state.validate_transition(target) {
                        Ok(()) => {
                            self.state = target;
                            OmxError::None
                        }
                        Err(e) => e,
                    },
                    Err(e) => e,
                },
                _ => OmxError::None,
            }
        }

        fn get_parameter(&self, _index: OmxIndexType, _param: &mut dyn Any) -> OmxError {
            OmxError::UnsupportedIndex
        }

        fn set_parameter(&mut self, _index: OmxIndexType, _param: &dyn Any) -> OmxError {
            OmxError::UnsupportedIndex
        }

        fn get_config(&self, _index: OmxIndexType, _config: &mut dyn Any) -> OmxError {
            OmxError::UnsupportedIndex
        }

        fn set_config(&mut self, _index: OmxIndexType, _config: &dyn Any) -> OmxError {
            OmxError::UnsupportedIndex
        }

        fn get_extension_index(&self, _parameter_name: &str) -> OmxResult<OmxIndexType> {
            Err(OmxError::NotImplemented)
        }

        fn get_state(&self) -> OmxResult<OmxState> {
            Ok(self.state)
        }

        fn component_tunnel_request(
            &mut self,
            _port: u32,
            _tunneled_comp: Option<OmxHandleId>,
            _tunneled_port: u32,
            tunnel_setup: Option<&mut OmxTunnelSetup>,
        ) -> OmxError {
            if let Some(setup) = tunnel_setup {
                if setup.supplier == OmxBufferSupplier::Unspecified {
                    setup.supplier = OmxBufferSupplier::Output;
                }
            }
            OmxError::None
        }

        fn use_buffer(
            &mut self,
            port_index: u32,
            app_private: Option<OmxAnyPtr>,
            buffer: Vec<u8>,
        ) -> OmxResult<OmxBufferHeader> {
            let mut hdr = OmxBufferHeader::from_vec(buffer, 0, 0)?;
            hdr.input_port_index = port_index;
            hdr.app_private = app_private;
            Ok(hdr)
        }

        fn allocate_buffer(
            &mut self,
            port_index: u32,
            app_private: Option<OmxAnyPtr>,
            size_bytes: u32,
        ) -> OmxResult<OmxBufferHeader> {
            let mut hdr = OmxBufferHeader::with_capacity(size_bytes as usize)?;
            hdr.output_port_index = port_index;
            hdr.app_private = app_private;
            Ok(hdr)
        }

        fn free_buffer(&mut self, _port_index: u32, _buffer: OmxBufferHeader) -> OmxError {
            OmxError::None
        }

        fn empty_this_buffer(&mut self, _buffer: OmxBufferHeader) -> OmxError {
            OmxError::None
        }

        fn fill_this_buffer(&mut self, _buffer: OmxBufferHeader) -> OmxError {
            OmxError::None
        }
    }

    #[test]
    fn error_code_roundtrip_and_vendor_range() {
        let standard = [
            OmxError::None,
            OmxError::InsufficientResources,
            OmxError::BadParameter,
            OmxError::SeperateTablesUsed,
            OmxError::TunnelingUnsupported,
            OmxError::Max,
        ];
        for err in standard {
            assert_eq!(OmxError::from_i32(err.as_i32()), err);
        }
        let vendor_code = 0x9000_0042u32 as i32;
        assert_eq!(OmxError::from_i32(vendor_code), OmxError::Vendor(vendor_code));
        assert_eq!(OmxError::Vendor(vendor_code).as_i32(), vendor_code);
    }

    #[test]
    fn version_and_state_machine_transitions() {
        let ver = OmxVersionType::SPEC_1_1_2;
        assert_eq!((ver.major(), ver.minor(), ver.revision(), ver.step()), (1, 1, 2, 0));
        assert_eq!(OmxVersionType::from_u32(ver.as_u32()), ver);

        assert_eq!(OmxState::Loaded.validate_transition(OmxState::Idle), Ok(()));
        assert_eq!(OmxState::Idle.validate_transition(OmxState::Executing), Ok(()));
        assert_eq!(OmxState::Executing.validate_transition(OmxState::Pause), Ok(()));
        assert_eq!(
            OmxState::Loaded.validate_transition(OmxState::Executing),
            Err(OmxError::IncorrectStateTransition)
        );
        assert_eq!(
            OmxState::Idle.validate_transition(OmxState::Idle),
            Err(OmxError::SameState)
        );
        assert_eq!(
            OmxState::Invalid.validate_transition(OmxState::Loaded),
            Err(OmxError::InvalidState)
        );
    }

    #[test]
    fn buffer_header_flags_and_vlc_frame_bridge() {
        let mut hdr = OmxBufferHeader::from_vec(vec![10, 20, 30, 40, 50], 3, 1).unwrap();
        hdr.time_stamp = 250_000;
        hdr.flags.insert(OmxBufferFlags::SYNCFRAME);
        hdr.flags.insert(OmxBufferFlags::ENDOFFRAME);
        assert_eq!(hdr.valid_slice().unwrap(), &[20, 30, 40]);
        assert!(hdr.flags.is_sync_frame());
        assert!(hdr.flags.is_end_of_frame());
        assert!(!hdr.flags.is_eos());

        let frame = hdr.to_vlc_frame().unwrap();
        assert_eq!(frame.data, vec![20, 30, 40]);
        assert_eq!(frame.pts, 250_000 + VLC_TICK_0);
        let roundtrip = OmxBufferHeader::from_vlc_frame(&frame, 0).unwrap();
        assert_eq!(roundtrip.time_stamp, 250_000);
        assert_eq!(roundtrip.valid_slice().unwrap(), &[20, 30, 40]);
    }

    #[test]
    fn extra_data_chain_parsing() {
        // Record 1: Quantization (size = 24, data_size = 4, data = [1, 2, 3, 4])
        // Record 2: None terminator (size = 20, data_size = 0)
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&24u32.to_le_bytes());
        bytes.extend_from_slice(&OmxVersionType::SPEC_1_1_2.as_u32().to_le_bytes());
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(&(OmxExtraDataType::Quantization as u32).to_le_bytes());
        bytes.extend_from_slice(&4u32.to_le_bytes());
        bytes.extend_from_slice(&[1, 2, 3, 4]);

        bytes.extend_from_slice(&20u32.to_le_bytes());
        bytes.extend_from_slice(&OmxVersionType::SPEC_1_1_2.as_u32().to_le_bytes());
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(&(OmxExtraDataType::None as u32).to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());

        let parsed = OmxOtherExtraData::parse_chain(&bytes).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].extra_type, OmxExtraDataType::Quantization);
        assert_eq!(parsed[0].data, vec![1, 2, 3, 4]);
    }

    #[test]
    fn core_registry_lifecycle_roles_and_tunnel() {
        let mut core = OmxCoreRegistry::new();
        core.register_component(OmxComponentRegisterEntry {
            name: "OMX.VLC.video_decoder.avc".to_string(),
            roles: vec!["video_decoder.avc".to_string()],
            initialize: Arc::new(|| {
                Box::new(DummyComponent {
                    state: OmxState::Loaded,
                    name: "OMX.VLC.video_decoder.avc".to_string(),
                })
            }),
        })
        .unwrap();
        core.register_component(OmxComponentRegisterEntry {
            name: "OMX.VLC.video_renderer".to_string(),
            roles: vec!["iv_renderer.yuv".to_string()],
            initialize: Arc::new(|| {
                Box::new(DummyComponent {
                    state: OmxState::Loaded,
                    name: "OMX.VLC.video_renderer".to_string(),
                })
            }),
        })
        .unwrap();

        core.init().unwrap();
        assert_eq!(
            core.component_name_enum(0).unwrap(),
            "OMX.VLC.video_decoder.avc"
        );
        assert_eq!(core.component_name_enum(2), Err(OmxError::NoMore));
        assert_eq!(
            core.get_components_of_role("video_decoder.avc").unwrap(),
            vec!["OMX.VLC.video_decoder.avc"]
        );
        assert_eq!(
            core.get_roles_of_component("OMX.VLC.video_renderer").unwrap(),
            vec!["iv_renderer.yuv"]
        );

        let cb: Arc<dyn OmxCallbacks> = Arc::new(DummyCallbacks);
        let dec = core
            .get_handle("OMX.VLC.video_decoder.avc", None, Arc::clone(&cb))
            .unwrap();
        let ren = core
            .get_handle("OMX.VLC.video_renderer", None, cb)
            .unwrap();

        // Deinit must fail while handles are active.
        assert_eq!(core.deinit(), Err(OmxError::InsufficientResources));

        // Verify get_instance and get_instance_mut dispatch helpers.
        assert_eq!(
            omx_get_state(core.get_instance(dec).unwrap()),
            Ok(OmxState::Loaded)
        );
        assert_eq!(
            omx_send_command(
                core.get_instance_mut(dec).unwrap(),
                OmxCommand::StateSet,
                OmxState::Idle.as_u32(),
                None,
            ),
            OmxError::None
        );
        assert_eq!(
            omx_get_state(core.get_instance(dec).unwrap()),
            Ok(OmxState::Idle)
        );
        assert!(matches!(
            core.get_instance_mut(OmxHandleId(9999)),
            Err(OmxError::InvalidComponent)
        ));

        core.setup_tunnel(Some((dec, 1)), Some((ren, 0))).unwrap();
        core.free_handle(dec).unwrap();
        core.free_handle(ren).unwrap();
        core.deinit().unwrap();
    }
}
