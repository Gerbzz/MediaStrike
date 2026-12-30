//! Pure-Rust port of `videolan/vlc` `modules/codec/omxil/OMX_Component.h`
//! (OpenMAX IL version 1.1.2 component interface definitions).
//!
//! # Provenance & License
//! - Upstream VLC path: `modules/codec/omxil/OMX_Component.h`
//! - VLC distribution license: LGPL-2.1-or-later / GPL-2.0-or-later
//! - Original OpenMAX IL header copyright: Copyright (c) 2008 The Khronos Group Inc. (MIT-style permission)
//!
//! This module provides safe, self-contained Rust equivalents of all OpenMAX IL
//! 1.1.2 component interface enumerations, parameter/config structures, metadata
//! descriptors, port definitions, and the `OMX_COMPONENTTYPE` method contract.

use std::fmt;

use crate::prelude::*;

/// Wildcard index selecting all entities / all ports (`OMX_ALL`).
pub const OMX_ALL: u32 = 0xFFFF_FFFF;

/// Maximum component or role string name length in bytes including NUL (`OMX_MAX_STRINGNAME_SIZE`).
pub const OMX_MAX_STRINGNAME_SIZE: usize = 128;

/// Maximum metadata key / language-country buffer length (`128` bytes).
pub const OMX_METADATA_FIELD_SIZE: usize = 128;

/// Microseconds per second in OpenMAX IL timestamps (`OMX_TICKS_PER_SECOND`).
pub const OMX_TICKS_PER_SECOND: i64 = CLOCK_FREQ;

/// Tunnel flag indicating input port may not modify buffer data (`OMX_PORTTUNNELFLAG_READONLY`).
pub const OMX_PORTTUNNELFLAG_READONLY: u32 = 0x0000_0001;

/// End of Stream buffer flag (`OMX_BUFFERFLAG_EOS`).
pub const OMX_BUFFERFLAG_EOS: u32 = 0x0000_0001;
/// Start Time buffer flag (`OMX_BUFFERFLAG_STARTTIME`).
pub const OMX_BUFFERFLAG_STARTTIME: u32 = 0x0000_0002;
/// Decode Only buffer flag (`OMX_BUFFERFLAG_DECODEONLY`).
pub const OMX_BUFFERFLAG_DECODEONLY: u32 = 0x0000_0004;
/// Data Corrupt buffer flag (`OMX_BUFFERFLAG_DATACORRUPT`).
pub const OMX_BUFFERFLAG_DATACORRUPT: u32 = 0x0000_0008;
/// End of Frame buffer flag (`OMX_BUFFERFLAG_ENDOFFRAME`).
pub const OMX_BUFFERFLAG_ENDOFFRAME: u32 = 0x0000_0010;
/// Sync Frame buffer flag (`OMX_BUFFERFLAG_SYNCFRAME`).
pub const OMX_BUFFERFLAG_SYNCFRAME: u32 = 0x0000_0020;
/// Extra Data present buffer flag (`OMX_BUFFERFLAG_EXTRADATA`).
pub const OMX_BUFFERFLAG_EXTRADATA: u32 = 0x0000_0040;
/// Codec Config buffer flag (`OMX_BUFFERFLAG_CODECCONFIG`).
pub const OMX_BUFFERFLAG_CODECCONFIG: u32 = 0x0000_0080;

/// Reserved start of Khronos extension enum values.
pub const OMX_KHRONOS_EXTENSIONS_START: u32 = 0x6F00_0000;
/// Reserved start of vendor extension enum values.
pub const OMX_VENDOR_START_UNUSED: u32 = 0x7F00_0000;

/// Opaque component handle (`OMX_HANDLETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxHandle(pub u64);

/// Opaque content pipe handle (`OMX_PARAM_CONTENTPIPETYPE::hPipe`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxContentPipeHandle(pub u64);

/// Opaque native device handle (`OMX_NATIVE_DEVICETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxNativeDevice(pub u64);

/// Opaque native window handle (`OMX_NATIVE_WINDOWTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxNativeWindow(pub u64);

/// Opaque EGLImage handle passed to `UseEGLImage`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxEglImageHandle(pub u64);

/// Unique runtime identifier for a component instance (`OMX_UUIDTYPE`).
pub type OmxUuid = [u8; 128];

/// OpenMAX IL specification or component version (`OMX_VERSIONTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OmxVersion {
    pub major: u8,
    pub minor: u8,
    pub revision: u8,
    pub step: u8,
}

impl OmxVersion {
    /// Standard structure version for OpenMAX IL 1.1 (`1.1.0.0`).
    pub const IL_1_1_0_0: Self = Self::new(1, 1, 0, 0);
    /// OpenMAX IL 1.1.2 header version (`1.1.2.0`).
    pub const IL_1_1_2_0: Self = Self::new(1, 1, 2, 0);

    pub const fn new(major: u8, minor: u8, revision: u8, step: u8) -> Self {
        Self {
            major,
            minor,
            revision,
            step,
        }
    }

    /// Pack into the 32-bit `nVersion` representation (little-endian field order).
    pub const fn to_u32(self) -> u32 {
        u32::from_le_bytes([self.major, self.minor, self.revision, self.step])
    }

    /// Unpack from the 32-bit `nVersion` representation.
    pub const fn from_u32(raw: u32) -> Self {
        let [major, minor, revision, step] = raw.to_le_bytes();
        Self {
            major,
            minor,
            revision,
            step,
        }
    }
}

impl Default for OmxVersion {
    fn default() -> Self {
        Self::IL_1_1_2_0
    }
}

/// Port direction (`OMX_DIRTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxDir {
    #[default]
    Input = 0,
    Output = 1,
    Max = 0x7FFF_FFFF,
}

impl OmxDir {
    pub const fn from_u32(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::Input),
            1 => Some(Self::Output),
            0x7FFF_FFFF => Some(Self::Max),
            _ => None,
        }
    }
}

/// Component command (`OMX_COMMANDTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum OmxCommand {
    StateSet = 0,
    Flush = 1,
    PortDisable = 2,
    PortEnable = 3,
    MarkBuffer = 4,
    KhronosExtensions = 0x6F00_0000,
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

impl OmxCommand {
    pub const fn from_u32(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::StateSet),
            1 => Some(Self::Flush),
            2 => Some(Self::PortDisable),
            3 => Some(Self::PortEnable),
            4 => Some(Self::MarkBuffer),
            0x6F00_0000 => Some(Self::KhronosExtensions),
            0x7F00_0000 => Some(Self::VendorStartUnused),
            0x7FFF_FFFF => Some(Self::Max),
            _ => None,
        }
    }
}

/// Component execution state (`OMX_STATETYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxState {
    Invalid = 0,
    #[default]
    Loaded = 1,
    Idle = 2,
    Executing = 3,
    Pause = 4,
    WaitForResources = 5,
    KhronosExtensions = 0x6F00_0000,
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

impl OmxState {
    pub const fn from_u32(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::Invalid),
            1 => Some(Self::Loaded),
            2 => Some(Self::Idle),
            3 => Some(Self::Executing),
            4 => Some(Self::Pause),
            5 => Some(Self::WaitForResources),
            0x6F00_0000 => Some(Self::KhronosExtensions),
            0x7F00_0000 => Some(Self::VendorStartUnused),
            0x7FFF_FFFF => Some(Self::Max),
            _ => None,
        }
    }

    /// Check whether a state transition from `self` to `target` is permitted by
    /// the OpenMAX IL 1.1.2 component state machine.
    pub fn validate_transition(self, target: Self) -> OmxResult<()> {
        if self == Self::Invalid {
            return Err(OmxError::InvalidState);
        }
        if self == target {
            return Err(OmxError::SameState);
        }
        let allowed = match (self, target) {
            (Self::Loaded, Self::Idle | Self::WaitForResources) => true,
            (Self::WaitForResources, Self::Loaded | Self::Idle) => true,
            (Self::Idle, Self::Loaded | Self::Executing | Self::Pause) => true,
            (Self::Executing, Self::Idle | Self::Pause) => true,
            (Self::Pause, Self::Idle | Self::Executing) => true,
            (_, Self::Invalid) => true,
            _ => false,
        };
        if allowed {
            Ok(())
        } else {
            Err(OmxError::IncorrectStateTransition)
        }
    }
}

/// OpenMAX IL error codes (`OMX_ERRORTYPE`).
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
    SeperateTablesUsed,
    TunnelingUnsupported,
    Vendor(u32),
}

impl OmxError {
    pub const fn to_u32(self) -> u32 {
        match self {
            Self::None => 0,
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
            Self::Vendor(code) => code,
        }
    }

    pub const fn from_u32(raw: u32) -> Self {
        match raw {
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
            other => Self::Vendor(other),
        }
    }
}

impl fmt::Display for OmxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?} (0x{:08x})", self.to_u32())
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
            OmxError::BadParameter | OmxError::BadPortIndex | OmxError::InvalidComponentName => {
                VlcError::InvalidArg(err.to_string())
            }
            OmxError::ContentPipeOpenFailed | OmxError::ContentPipeCreationFailed => {
                VlcError::Io(err.to_string())
            }
            _ => VlcError::Generic(err.to_string()),
        }
    }
}

/// Result alias for OpenMAX IL component operations.
pub type OmxResult<T> = Result<T, OmxError>;

/// Convert an `OmxResult<T>` into a `VlcResult<T>`.
pub fn omx_result_to_vlc<T>(res: OmxResult<T>) -> VlcResult<T> {
    res.map_err(VlcError::from)
}

/// Parameter / config index (`OMX_INDEXTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OmxIndex(pub u32);

/// Component callback event type (`OMX_EVENTTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum OmxEvent {
    CmdComplete = 0,
    Error = 1,
    Mark = 2,
    PortSettingsChanged = 3,
    BufferFlag = 4,
    ResourcesAcquired = 5,
    ComponentResumed = 6,
    DynamicResourcesAvailable = 7,
    PortFormatDetected = 8,
    KhronosExtensions = 0x6F00_0000,
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

/// Tunnel buffer supplier preference (`OMX_BUFFERSUPPLIERTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxBufferSupplier {
    #[default]
    Unspecified = 0,
    Input = 1,
    Output = 2,
    KhronosExtensions = 0x6F00_0000,
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

/// Tunnel setup structure exchanged in `ComponentTunnelRequest` (`OMX_TUNNELSETUPTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct OmxTunnelSetup {
    pub tunnel_flags: u32,
    pub supplier: OmxBufferSupplier,
}

/// Buffer mark metadata (`OMX_MARKTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct OmxMark {
    pub mark_target_component: OmxHandle,
    pub mark_data: u64,
}

/// Safe representation of `OMX_BUFFERHEADERTYPE`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OmxBufferHeader {
    pub size: u32,
    pub version: OmxVersion,
    pub buffer: Vec<u8>,
    pub alloc_len: u32,
    pub filled_len: u32,
    pub offset: u32,
    pub app_private: u64,
    pub platform_private: u64,
    pub input_port_private: u64,
    pub output_port_private: u64,
    pub mark: Option<OmxMark>,
    pub tick_count: u32,
    pub timestamp: VlcTick,
    pub flags: u32,
    pub output_port_index: u32,
    pub input_port_index: u32,
}

impl Default for OmxBufferHeader {
    fn default() -> Self {
        Self {
            size: 0,
            version: OmxVersion::IL_1_1_2_0,
            buffer: Vec::new(),
            alloc_len: 0,
            filled_len: 0,
            offset: 0,
            app_private: 0,
            platform_private: 0,
            input_port_private: 0,
            output_port_private: 0,
            mark: None,
            tick_count: 0,
            timestamp: VLC_TICK_INVALID,
            flags: 0,
            output_port_index: OMX_ALL,
            input_port_index: OMX_ALL,
        }
    }
}

impl OmxBufferHeader {
    /// Allocate a new buffer header backed by `alloc_len` zeroed bytes.
    pub fn with_capacity(alloc_len: u32) -> Self {
        Self {
            buffer: vec![0u8; alloc_len as usize],
            alloc_len,
            ..Self::default()
        }
    }

    /// Return the active payload slice (`offset..offset + filled_len`), clamped safely.
    pub fn payload(&self) -> &[u8] {
        let start = (self.offset as usize).min(self.buffer.len());
        let end = start.saturating_add(self.filled_len as usize).min(self.buffer.len());
        &self.buffer[start..end]
    }
}

// ============================================================================
// Definitions directly from modules/codec/omxil/OMX_Component.h
// ============================================================================

/// Port domain (`OMX_PORTDOMAINTYPE`, `OMX_Component.h:50`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxPortDomain {
    #[default]
    Audio = 0,
    Video = 1,
    Image = 2,
    Other = 3,
    KhronosExtensions = 0x6F00_0000,
    VendorStartUnused = 0x7F00_0000,
    /// Note: upstream header defines `OMX_PortDomainMax = 0x7ffffff` (7 hex digits).
    Max = 0x07FF_FFFF,
}

impl OmxPortDomain {
    pub const fn from_u32(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::Audio),
            1 => Some(Self::Video),
            2 => Some(Self::Image),
            3 => Some(Self::Other),
            0x6F00_0000 => Some(Self::KhronosExtensions),
            0x7F00_0000 => Some(Self::VendorStartUnused),
            0x07FF_FFFF => Some(Self::Max),
            _ => None,
        }
    }

    /// Map an OpenMAX IL port domain to the corresponding VLC [`EsCategory`].
    pub const fn to_es_category(self) -> EsCategory {
        match self {
            Self::Audio => EsCategory::Audio,
            Self::Video | Self::Image => EsCategory::Video,
            Self::Other => EsCategory::Data,
            Self::KhronosExtensions | Self::VendorStartUnused | Self::Max => EsCategory::Unknown,
        }
    }
}

/// Audio port format descriptor (`OMX_AUDIO_PORTDEFINITIONTYPE`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OmxAudioPortDefinition {
    pub mime_type: String,
    pub native_render: OmxNativeDevice,
    pub flag_error_concealment: bool,
    pub encoding: u32,
}

/// Video port format descriptor (`OMX_VIDEO_PORTDEFINITIONTYPE`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OmxVideoPortDefinition {
    pub mime_type: String,
    pub native_render: OmxNativeDevice,
    pub frame_width: u32,
    pub frame_height: u32,
    pub stride: i32,
    pub slice_height: u32,
    pub bitrate: u32,
    /// Q16 frames per second.
    pub x_framerate: u32,
    pub flag_error_concealment: bool,
    pub compression_format: u32,
    pub color_format: u32,
    pub native_window: OmxNativeWindow,
}

/// Image port format descriptor (`OMX_IMAGE_PORTDEFINITIONTYPE`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OmxImagePortDefinition {
    pub mime_type: String,
    pub native_render: OmxNativeDevice,
    pub frame_width: u32,
    pub frame_height: u32,
    pub stride: i32,
    pub slice_height: u32,
    pub flag_error_concealment: bool,
    pub compression_format: u32,
    pub color_format: u32,
    pub native_window: OmxNativeWindow,
}

/// Other-domain port format descriptor (`OMX_OTHER_PORTDEFINITIONTYPE`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OmxOtherPortDefinition {
    pub format: u32,
}

/// Safe tagged representation of the `format` union inside `OMX_PARAM_PORTDEFINITIONTYPE`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum OmxPortFormat {
    Audio(OmxAudioPortDefinition),
    Video(OmxVideoPortDefinition),
    Image(OmxImagePortDefinition),
    Other(OmxOtherPortDefinition),
}

impl Default for OmxPortFormat {
    fn default() -> Self {
        Self::Audio(OmxAudioPortDefinition::default())
    }
}

impl OmxPortFormat {
    /// Domain corresponding to this union variant.
    pub const fn domain(&self) -> OmxPortDomain {
        match self {
            Self::Audio(_) => OmxPortDomain::Audio,
            Self::Video(_) => OmxPortDomain::Video,
            Self::Image(_) => OmxPortDomain::Image,
            Self::Other(_) => OmxPortDomain::Other,
        }
    }
}

/// Port definition parameter (`OMX_PARAM_PORTDEFINITIONTYPE`, `OMX_Component.h:61`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OmxParamPortDefinition {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub dir: OmxDir,
    pub buffer_count_actual: u32,
    pub buffer_count_min: u32,
    pub buffer_size: u32,
    pub enabled: bool,
    pub populated: bool,
    pub domain: OmxPortDomain,
    pub format: OmxPortFormat,
    pub buffers_contiguous: bool,
    pub buffer_alignment: u32,
}

impl Default for OmxParamPortDefinition {
    fn default() -> Self {
        Self {
            size: 0,
            version: OmxVersion::IL_1_1_2_0,
            port_index: 0,
            dir: OmxDir::Input,
            buffer_count_actual: 0,
            buffer_count_min: 1,
            buffer_size: 0,
            enabled: true,
            populated: false,
            domain: OmxPortDomain::Audio,
            format: OmxPortFormat::default(),
            buffers_contiguous: false,
            buffer_alignment: 0,
        }
    }
}

impl OmxParamPortDefinition {
    /// Validate invariants specified in `OMX_Component.h`:
    /// - `domain` matches `format` variant
    /// - `buffer_count_actual >= buffer_count_min`
    /// - disabled ports cannot be populated
    pub fn validate(&self) -> OmxResult<()> {
        if self.domain != self.format.domain() {
            return Err(OmxError::BadParameter);
        }
        if self.buffer_count_actual < self.buffer_count_min {
            return Err(OmxError::BadParameter);
        }
        if !self.enabled && self.populated {
            return Err(OmxError::BadParameter);
        }
        Ok(())
    }

    /// Check whether this output port definition is tunnel-compatible with an input port.
    pub fn is_tunnel_compatible_with(&self, peer: &Self) -> bool {
        self.dir != peer.dir && self.domain == peer.domain && self.format == peer.format
    }
}

/// Generic U32 parameter (`OMX_PARAM_U32TYPE`, `OMX_Component.h:89`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct OmxParamU32 {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub value: u32,
}

/// Suspension policy (`OMX_SUSPENSIONPOLICYTYPE`, `OMX_Component.h:97`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxSuspensionPolicy {
    #[default]
    Disabled = 0,
    Enabled = 1,
    KhronosExtensions = 0x6F00_0000,
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

impl OmxSuspensionPolicy {
    pub const fn from_u32(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::Disabled),
            1 => Some(Self::Enabled),
            0x6F00_0000 => Some(Self::KhronosExtensions),
            0x7F00_0000 => Some(Self::VendorStartUnused),
            0x7FFF_FFFF => Some(Self::Max),
            _ => None,
        }
    }
}

/// Suspension policy parameter (`OMX_PARAM_SUSPENSIONPOLICYTYPE`, `OMX_Component.h:106`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct OmxParamSuspensionPolicy {
    pub size: u32,
    pub version: OmxVersion,
    pub policy: OmxSuspensionPolicy,
}

/// Component suspension state (`OMX_SUSPENSIONTYPE`, `OMX_Component.h:113`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxSuspensionType {
    #[default]
    NotSuspended = 0,
    Suspended = 1,
    KhronosExtensions = 0x6F00_0000,
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

impl OmxSuspensionType {
    pub const fn from_u32(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::NotSuspended),
            1 => Some(Self::Suspended),
            0x6F00_0000 => Some(Self::KhronosExtensions),
            0x7F00_0000 => Some(Self::VendorStartUnused),
            0x7FFF_FFFF => Some(Self::Max),
            _ => None,
        }
    }
}

/// Suspension parameter (`OMX_PARAM_SUSPENSIONTYPE`, `OMX_Component.h:122`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct OmxParamSuspension {
    pub size: u32,
    pub version: OmxVersion,
    pub suspension_type: OmxSuspensionType,
}

/// Boolean config (`OMX_CONFIG_BOOLEANTYPE`, `OMX_Component.h:128`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct OmxConfigBoolean {
    pub size: u32,
    pub version: OmxVersion,
    pub enabled: bool,
}

/// Content URI parameter (`OMX_PARAM_CONTENTURITYPE`, `OMX_Component.h:136`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OmxParamContentUri {
    pub size: u32,
    pub version: OmxVersion,
    pub content_uri: Vec<u8>,
}

impl OmxParamContentUri {
    pub fn from_uri(uri: &str) -> Self {
        let bytes = uri.as_bytes().to_vec();
        Self {
            size: bytes.len() as u32,
            version: OmxVersion::IL_1_1_2_0,
            content_uri: bytes,
        }
    }

    pub fn uri_str(&self) -> Result<&str, std::str::Utf8Error> {
        let trimmed = match self.content_uri.iter().position(|&b| b == 0) {
            Some(pos) => &self.content_uri[..pos],
            None => &self.content_uri[..],
        };
        std::str::from_utf8(trimmed)
    }
}

/// Content pipe parameter (`OMX_PARAM_CONTENTPIPETYPE`, `OMX_Component.h:146`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct OmxParamContentPipe {
    pub size: u32,
    pub version: OmxVersion,
    pub pipe: OmxContentPipeHandle,
}

/// Resource concealment policy (`OMX_RESOURCECONCEALMENTTYPE`, `OMX_Component.h:154`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct OmxResourceConcealment {
    pub size: u32,
    pub version: OmxVersion,
    pub resource_concealment_forbidden: bool,
}

/// Metadata character encoding (`OMX_METADATACHARSETTYPE`, `OMX_Component.h:165`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxMetadataCharset {
    #[default]
    Unknown = 0,
    Ascii = 1,
    Binary = 2,
    CodePage1252 = 3,
    Utf8 = 4,
    JavaConformantUtf8 = 5,
    Utf7 = 6,
    ImapUtf7 = 7,
    Utf16Le = 8,
    Utf16Be = 9,
    Gb12345 = 10,
    HzGb2312 = 11,
    Gb2312 = 12,
    Gb18030 = 13,
    Gbk = 14,
    Big5 = 15,
    Iso8859_1 = 16,
    Iso8859_2 = 17,
    Iso8859_3 = 18,
    Iso8859_4 = 19,
    Iso8859_5 = 20,
    Iso8859_6 = 21,
    Iso8859_7 = 22,
    Iso8859_8 = 23,
    Iso8859_9 = 24,
    Iso8859_10 = 25,
    Iso8859_13 = 26,
    Iso8859_14 = 27,
    Iso8859_15 = 28,
    ShiftJis = 29,
    Iso2022Jp = 30,
    Iso2022Jp1 = 31,
    IsoEucJp = 32,
    Sms7Bit = 33,
    KhronosExtensions = 0x6F00_0000,
    VendorStartUnused = 0x7F00_0000,
    TypeMax = 0x7FFF_FFFF,
}

impl OmxMetadataCharset {
    pub const fn from_u32(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::Unknown),
            1 => Some(Self::Ascii),
            2 => Some(Self::Binary),
            3 => Some(Self::CodePage1252),
            4 => Some(Self::Utf8),
            5 => Some(Self::JavaConformantUtf8),
            6 => Some(Self::Utf7),
            7 => Some(Self::ImapUtf7),
            8 => Some(Self::Utf16Le),
            9 => Some(Self::Utf16Be),
            10 => Some(Self::Gb12345),
            11 => Some(Self::HzGb2312),
            12 => Some(Self::Gb2312),
            13 => Some(Self::Gb18030),
            14 => Some(Self::Gbk),
            15 => Some(Self::Big5),
            16 => Some(Self::Iso8859_1),
            17 => Some(Self::Iso8859_2),
            18 => Some(Self::Iso8859_3),
            19 => Some(Self::Iso8859_4),
            20 => Some(Self::Iso8859_5),
            21 => Some(Self::Iso8859_6),
            22 => Some(Self::Iso8859_7),
            23 => Some(Self::Iso8859_8),
            24 => Some(Self::Iso8859_9),
            25 => Some(Self::Iso8859_10),
            26 => Some(Self::Iso8859_13),
            27 => Some(Self::Iso8859_14),
            28 => Some(Self::Iso8859_15),
            29 => Some(Self::ShiftJis),
            30 => Some(Self::Iso2022Jp),
            31 => Some(Self::Iso2022Jp1),
            32 => Some(Self::IsoEucJp),
            33 => Some(Self::Sms7Bit),
            0x6F00_0000 => Some(Self::KhronosExtensions),
            0x7F00_0000 => Some(Self::VendorStartUnused),
            0x7FFF_FFFF => Some(Self::TypeMax),
            _ => None,
        }
    }
}

/// Metadata scope (`OMX_METADATASCOPETYPE`, `OMX_Component.h:206`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxMetadataScope {
    #[default]
    AllLevels = 0,
    TopLevel = 1,
    PortLevel = 2,
    NodeLevel = 3,
    KhronosExtensions = 0x6F00_0000,
    VendorStartUnused = 0x7F00_0000,
    TypeMax = 0x7FFF_FFFF,
}

impl OmxMetadataScope {
    pub const fn from_u32(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::AllLevels),
            1 => Some(Self::TopLevel),
            2 => Some(Self::PortLevel),
            3 => Some(Self::NodeLevel),
            0x6F00_0000 => Some(Self::KhronosExtensions),
            0x7F00_0000 => Some(Self::VendorStartUnused),
            0x7FFF_FFFF => Some(Self::TypeMax),
            _ => None,
        }
    }
}

/// Metadata search mode (`OMX_METADATASEARCHMODETYPE`, `OMX_Component.h:218`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxMetadataSearchMode {
    #[default]
    ValueSizeByIndex = 0,
    ItemByIndex = 1,
    NextItemByKey = 2,
    KhronosExtensions = 0x6F00_0000,
    VendorStartUnused = 0x7F00_0000,
    TypeMax = 0x7FFF_FFFF,
}

impl OmxMetadataSearchMode {
    pub const fn from_u32(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::ValueSizeByIndex),
            1 => Some(Self::ItemByIndex),
            2 => Some(Self::NextItemByKey),
            0x6F00_0000 => Some(Self::KhronosExtensions),
            0x7F00_0000 => Some(Self::VendorStartUnused),
            0x7FFF_FFFF => Some(Self::TypeMax),
            _ => None,
        }
    }
}

/// Metadata item count config (`OMX_CONFIG_METADATAITEMCOUNTTYPE`, `OMX_Component.h:228`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct OmxConfigMetadataItemCount {
    pub size: u32,
    pub version: OmxVersion,
    pub scope_mode: OmxMetadataScope,
    pub scope_specifier: u32,
    pub metadata_item_count: u32,
}

/// Metadata item config (`OMX_CONFIG_METADATAITEMTYPE`, `OMX_Component.h:238`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OmxConfigMetadataItem {
    pub size: u32,
    pub version: OmxVersion,
    pub scope_mode: OmxMetadataScope,
    pub scope_specifier: u32,
    pub metadata_item_index: u32,
    pub search_mode: OmxMetadataSearchMode,
    pub key_charset: OmxMetadataCharset,
    pub key_size_used: u8,
    pub key: [u8; OMX_METADATA_FIELD_SIZE],
    pub value_charset: OmxMetadataCharset,
    pub language_country: String,
    pub value_max_size: u32,
    pub value_size_used: u32,
    pub value: Vec<u8>,
}

impl Default for OmxConfigMetadataItem {
    fn default() -> Self {
        Self {
            size: 0,
            version: OmxVersion::IL_1_1_2_0,
            scope_mode: OmxMetadataScope::AllLevels,
            scope_specifier: 0,
            metadata_item_index: 0,
            search_mode: OmxMetadataSearchMode::ValueSizeByIndex,
            key_charset: OmxMetadataCharset::Unknown,
            key_size_used: 0,
            key: [0u8; OMX_METADATA_FIELD_SIZE],
            value_charset: OmxMetadataCharset::Unknown,
            language_country: String::new(),
            value_max_size: 0,
            value_size_used: 0,
            value: Vec::new(),
        }
    }
}

impl OmxConfigMetadataItem {
    /// Populate the fixed 128-byte `nKey` buffer and `nKeySizeUsed`.
    pub fn set_key(&mut self, bytes: &[u8]) -> OmxResult<()> {
        if bytes.len() > OMX_METADATA_FIELD_SIZE {
            return Err(OmxError::BadParameter);
        }
        self.key.fill(0);
        self.key[..bytes.len()].copy_from_slice(bytes);
        self.key_size_used = bytes.len() as u8;
        Ok(())
    }

    /// Return the populated slice of `nKey`.
    pub fn key_bytes(&self) -> &[u8] {
        let len = (self.key_size_used as usize).min(OMX_METADATA_FIELD_SIZE);
        &self.key[..len]
    }

    /// Populate `nValue` and `nValueSizeUsed`, checking `nValueMaxSize` if non-zero.
    pub fn set_value(&mut self, bytes: &[u8]) -> OmxResult<()> {
        if self.value_max_size != 0 && bytes.len() > self.value_max_size as usize {
            return Err(OmxError::BadParameter);
        }
        self.value.clear();
        self.value.extend_from_slice(bytes);
        self.value_size_used = bytes.len() as u32;
        Ok(())
    }

    /// Return the populated slice of `nValue`.
    pub fn value_bytes(&self) -> &[u8] {
        let len = (self.value_size_used as usize).min(self.value.len());
        &self.value[..len]
    }
}

/// Container node count config (`OMX_CONFIG_CONTAINERNODECOUNTTYPE`, `OMX_Component.h:257`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct OmxConfigContainerNodeCount {
    pub size: u32,
    pub version: OmxVersion,
    pub all_keys: bool,
    pub parent_node_id: u32,
    pub num_nodes: u32,
}

/// Container node ID config (`OMX_CONFIG_CONTAINERNODEIDTYPE`, `OMX_Component.h:267`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OmxConfigContainerNodeId {
    pub size: u32,
    pub version: OmxVersion,
    pub all_keys: bool,
    pub parent_node_id: u32,
    pub node_index: u32,
    pub node_id: u32,
    pub node_name: String,
    pub is_leaf_type: bool,
}

/// Metadata filter parameter (`OMX_PARAM_METADATAFILTERTYPE`, `OMX_Component.h:280`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OmxParamMetadataFilter {
    pub size: u32,
    pub version: OmxVersion,
    pub all_keys: bool,
    pub key_charset: OmxMetadataCharset,
    pub key_size_used: u32,
    pub key: [u8; OMX_METADATA_FIELD_SIZE],
    pub language_country_size_used: u32,
    pub language_country: [u8; OMX_METADATA_FIELD_SIZE],
    pub enabled: bool,
}

impl Default for OmxParamMetadataFilter {
    fn default() -> Self {
        Self {
            size: 0,
            version: OmxVersion::IL_1_1_2_0,
            all_keys: false,
            key_charset: OmxMetadataCharset::Unknown,
            key_size_used: 0,
            key: [0u8; OMX_METADATA_FIELD_SIZE],
            language_country_size_used: 0,
            language_country: [0u8; OMX_METADATA_FIELD_SIZE],
            enabled: false,
        }
    }
}

impl OmxParamMetadataFilter {
    /// Return active key bytes (empty slice when `all_keys` is true).
    pub fn active_key_bytes(&self) -> &[u8] {
        if self.all_keys {
            return &[];
        }
        let len = (self.key_size_used as usize).min(OMX_METADATA_FIELD_SIZE);
        &self.key[..len]
    }

    /// Return active language/country bytes.
    pub fn language_country_bytes(&self) -> &[u8] {
        let len = (self.language_country_size_used as usize).min(OMX_METADATA_FIELD_SIZE);
        &self.language_country[..len]
    }
}

/// Version info returned by `OmxComponent::get_component_version` (`OMX_Component.h:337`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OmxComponentVersionInfo {
    pub component_name: String,
    pub component_version: OmxVersion,
    pub spec_version: OmxVersion,
    pub component_uuid: OmxUuid,
}

impl Default for OmxComponentVersionInfo {
    fn default() -> Self {
        Self {
            component_name: String::new(),
            component_version: OmxVersion::IL_1_1_2_0,
            spec_version: OmxVersion::IL_1_1_2_0,
            component_uuid: [0u8; 128],
        }
    }
}

/// Tagged parameter/config payload passed through `GetParameter`/`SetParameter`/`GetConfig`/`SetConfig`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum OmxParamData {
    PortDefinition(OmxParamPortDefinition),
    U32(OmxParamU32),
    SuspensionPolicy(OmxParamSuspensionPolicy),
    Suspension(OmxParamSuspension),
    Boolean(OmxConfigBoolean),
    ContentUri(OmxParamContentUri),
    ContentPipe(OmxParamContentPipe),
    ResourceConcealment(OmxResourceConcealment),
    MetadataItemCount(OmxConfigMetadataItemCount),
    MetadataItem(OmxConfigMetadataItem),
    ContainerNodeCount(OmxConfigContainerNodeCount),
    ContainerNodeId(OmxConfigContainerNodeId),
    MetadataFilter(OmxParamMetadataFilter),
    Raw(Vec<u8>),
}

/// Application callback interface (`OMX_CALLBACKTYPE`).
pub trait OmxCallbacks: Send {
    /// Component event notification (`EventHandler`).
    fn event_handler(
        &mut self,
        component: OmxHandle,
        app_data: u64,
        event: OmxEvent,
        data1: u32,
        data2: u32,
        event_data: Option<&[u8]>,
    ) -> OmxResult<()>;

    /// Input buffer emptied notification (`EmptyBufferDone`).
    fn empty_buffer_done(
        &mut self,
        component: OmxHandle,
        app_data: u64,
        buffer: OmxBufferHeader,
    ) -> OmxResult<()>;

    /// Output buffer filled notification (`FillBufferDone`).
    fn fill_buffer_done(
        &mut self,
        component: OmxHandle,
        app_data: u64,
        buffer: OmxBufferHeader,
    ) -> OmxResult<()>;
}

/// Safe metadata header fields from `OMX_COMPONENTTYPE` (`OMX_Component.h:307-333`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct OmxComponentHeader {
    pub size: u32,
    pub version: OmxVersion,
    pub component_private: u64,
    pub application_private: u64,
}

/// Public OpenMAX IL component interface (`OMX_COMPONENTTYPE`, `OMX_Component.h:307-572`).
///
/// Mirrors every method on `OMX_COMPONENTTYPE` in safe Rust.
pub trait OmxComponent {
    /// Return component header metadata (`nSize`, `nVersion`, private IDs).
    fn header(&self) -> &OmxComponentHeader;

    /// Query component name, component version, spec version, and runtime UUID (`GetComponentVersion`).
    fn get_component_version(&self, component: OmxHandle) -> OmxResult<OmxComponentVersionInfo>;

    /// Queue a state, flush, port-enable/disable, or buffer-mark command (`SendCommand`).
    fn send_command(
        &mut self,
        component: OmxHandle,
        cmd: OmxCommand,
        param1: u32,
        cmd_mark: Option<OmxMark>,
    ) -> OmxResult<()>;

    /// Read initialization parameter structure (`GetParameter`).
    fn get_parameter(
        &self,
        component: OmxHandle,
        param_index: OmxIndex,
        param: &mut OmxParamData,
    ) -> OmxResult<()>;

    /// Write initialization parameter structure (`SetParameter`).
    fn set_parameter(
        &mut self,
        component: OmxHandle,
        index: OmxIndex,
        param: &OmxParamData,
    ) -> OmxResult<()>;

    /// Read runtime configuration structure (`GetConfig`).
    fn get_config(
        &self,
        component: OmxHandle,
        index: OmxIndex,
        config: &mut OmxParamData,
    ) -> OmxResult<()>;

    /// Write runtime configuration structure (`SetConfig`).
    fn set_config(
        &mut self,
        component: OmxHandle,
        index: OmxIndex,
        config: &OmxParamData,
    ) -> OmxResult<()>;

    /// Map a vendor extension name string to an `OMX_INDEXTYPE` (`GetExtensionIndex`).
    fn get_extension_index(
        &self,
        component: OmxHandle,
        parameter_name: &str,
    ) -> OmxResult<OmxIndex>;

    /// Query current `OMX_STATETYPE` (`GetState`).
    fn get_state(&self, component: OmxHandle) -> OmxResult<OmxState>;

    /// Negotiate tunneling between two component ports (`ComponentTunnelRequest`).
    ///
    /// Base profile components return `Err(OmxError::NotImplemented)`.
    /// When `tunneled_comp` is `None`, the port resets to non-tunneled IL client mode.
    fn component_tunnel_request(
        &mut self,
        comp: OmxHandle,
        port: u32,
        tunneled_comp: Option<OmxHandle>,
        tunneled_port: u32,
        tunnel_setup: &mut OmxTunnelSetup,
    ) -> OmxResult<()>;

    /// Register an application-provided buffer for a port (`UseBuffer`).
    fn use_buffer(
        &mut self,
        component: OmxHandle,
        port_index: u32,
        app_private: u64,
        buffer: Vec<u8>,
    ) -> OmxResult<OmxBufferHeader>;

    /// Allocate a component-owned buffer for a port (`AllocateBuffer`).
    fn allocate_buffer(
        &mut self,
        component: OmxHandle,
        port_index: u32,
        app_private: u64,
        size_bytes: u32,
    ) -> OmxResult<OmxBufferHeader>;

    /// Release a previously registered or allocated buffer (`FreeBuffer`).
    fn free_buffer(
        &mut self,
        component: OmxHandle,
        port_index: u32,
        buffer: OmxBufferHeader,
    ) -> OmxResult<()>;

    /// Submit an input buffer to be consumed by the component (`EmptyThisBuffer`).
    fn empty_this_buffer(
        &mut self,
        component: OmxHandle,
        buffer: OmxBufferHeader,
    ) -> OmxResult<()>;

    /// Submit an output buffer to be filled by the component (`FillThisBuffer`).
    fn fill_this_buffer(
        &mut self,
        component: OmxHandle,
        buffer: OmxBufferHeader,
    ) -> OmxResult<()>;

    /// Register IL client callbacks and application context (`SetCallbacks`).
    fn set_callbacks(
        &mut self,
        component: OmxHandle,
        callbacks: Box<dyn OmxCallbacks>,
        app_data: u64,
    ) -> OmxResult<()>;

    /// Deinitialize the component and release all owned resources (`ComponentDeInit`).
    fn component_deinit(&mut self, component: OmxHandle) -> OmxResult<()>;

    /// Bind an EGLImage buffer on a port (`UseEGLImage`).
    fn use_egl_image(
        &mut self,
        component: OmxHandle,
        port_index: u32,
        app_private: u64,
        egl_image: OmxEglImageHandle,
    ) -> OmxResult<OmxBufferHeader>;

    /// Enumerate standard component role names by index (`ComponentRoleEnum`).
    fn component_role_enum(&self, component: OmxHandle, index: u32) -> OmxResult<String>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_enum_discriminants_and_version_packing() {
        assert_eq!(OmxPortDomain::Audio as u32, 0);
        assert_eq!(OmxPortDomain::Max as u32, 0x07FF_FFFF);
        assert_eq!(
            OmxPortDomain::KhronosExtensions as u32,
            OMX_KHRONOS_EXTENSIONS_START
        );
        assert_eq!(OmxPortDomain::Video.to_es_category(), EsCategory::Video);
        assert_eq!(OmxPortDomain::Audio.to_es_category(), EsCategory::Audio);
        assert_eq!(OmxMetadataCharset::Sms7Bit as u32, 33);
        assert_eq!(
            OmxMetadataCharset::from_u32(4),
            Some(OmxMetadataCharset::Utf8)
        );

        let v = OmxVersion::IL_1_1_2_0;
        let packed = v.to_u32();
        assert_eq!(OmxVersion::from_u32(packed), v);
    }

    #[test]
    fn test_port_definition_and_tunnel_compatibility() {
        let out_port = OmxParamPortDefinition {
            port_index: 1,
            dir: OmxDir::Output,
            buffer_count_actual: 4,
            buffer_count_min: 2,
            buffer_size: 4096,
            enabled: true,
            populated: false,
            domain: OmxPortDomain::Video,
            format: OmxPortFormat::Video(OmxVideoPortDefinition {
                frame_width: 1920,
                frame_height: 1080,
                ..OmxVideoPortDefinition::default()
            }),
            ..OmxParamPortDefinition::default()
        };
        assert_eq!(out_port.validate(), Ok(()));

        let mut in_port = out_port.clone();
        in_port.port_index = 0;
        in_port.dir = OmxDir::Input;
        assert!(out_port.is_tunnel_compatible_with(&in_port));

        in_port.populated = true;
        in_port.enabled = false;
        assert_eq!(in_port.validate(), Err(OmxError::BadParameter));
    }

    #[test]
    fn test_state_machine_and_metadata_item_helpers() {
        assert_eq!(
            OmxState::Loaded.validate_transition(OmxState::Idle),
            Ok(())
        );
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

        let mut item = OmxConfigMetadataItem {
            value_max_size: 16,
            ..OmxConfigMetadataItem::default()
        };
        item.set_key(b"title").unwrap();
        item.set_value(b"MediaStrike").unwrap();
        assert_eq!(item.key_bytes(), b"title");
        assert_eq!(item.value_bytes(), b"MediaStrike");
        assert_eq!(
            item.set_value(&[0u8; 32]),
            Err(OmxError::BadParameter)
        );

        let uri = OmxParamContentUri::from_uri("file:///media/clip.mkv\0ignored");
        assert_eq!(uri.uri_str(), Ok("file:///media/clip.mkv"));
    }

    #[test]
    fn test_error_mapping_and_buffer_header() {
        let vlc_err: VlcError = OmxError::Timeout.into();
        assert_eq!(vlc_err, VlcError::Timeout);
        assert_eq!(
            OmxError::from_u32(OmxError::TunnelingUnsupported.to_u32()),
            OmxError::TunnelingUnsupported
        );

        let mut hdr = OmxBufferHeader::with_capacity(8);
        hdr.offset = 2;
        hdr.filled_len = 4;
        hdr.buffer[2..6].copy_from_slice(b"OMX!");
        assert_eq!(hdr.payload(), b"OMX!");
        assert_eq!(hdr.timestamp, VLC_TICK_INVALID);
    }
}
