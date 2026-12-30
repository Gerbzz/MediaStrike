//! Pure-Rust port of `videolan/vlc` `modules/codec/omxil/omxil_core.c` (and `omxil_core.h`).
//!
//! Upstream provenance:
//! - Source: `modules/codec/omxil/omxil_core.c` (~272 LOC)
//! - Copyright (C) 2010 VLC authors and VideoLAN (Gildas Bazin <gbazin@videolan.org>)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module manages the shared OpenMAX IL core lifecycle (reference-counted
//! initialization and teardown), candidate core library resolution, optional
//! Raspberry Pi Broadcom host library initialization, and role-based component
//! discovery (`CreateComponentsList`).

use std::fmt;
use std::sync::{Arc, Mutex, OnceLock};

use crate::prelude::*;

/// Maximum OpenMAX IL component/role string buffer size including NUL terminator
/// (`OMX_MAX_STRINGNAME_SIZE` in `OMX_Core.h`).
pub const OMX_MAX_STRINGNAME_SIZE: usize = 128;

/// Maximum number of matching components returned by `create_components_list`
/// (`MAX_COMPONENTS_LIST_SIZE` in `omxil_core.h`).
pub const MAX_COMPONENTS_LIST_SIZE: usize = 32;

/// Standard OpenMAX IL core libraries tried in order on generic Linux/Android targets.
pub const OMX_DLL_LIST_STANDARD: &[&str] = &[
    "libOMX_Core.so", // TI OMAP IL core
    "libOmxCore.so",  // Qualcomm IL core
    "libnvomx.so",    // Tegra3 IL core
];

/// OpenMAX IL core library tried on Raspberry Pi (`RPI_OMX`).
pub const OMX_DLL_LIST_RPI: &[&str] = &[
    "/opt/vc/lib/libopenmaxil.so", // Broadcom IL core
];

/// Reference Bellagio OpenMAX IL core library.
pub const OMX_DLL_LIST_BELLAGIO: &[&str] = &[
    "libomxil-bellagio.so", // Bellagio IL core reference implementation
];

/// Extra Broadcom host library tried before the IL core on Raspberry Pi (`RPI_OMX`).
pub const OMX_EXTRA_DLL_LIST_RPI: &[&str] = &[
    "/opt/vc/lib/libbcm_host.so", // Broadcom host library
];

/// Static role-to-component overrides for Raspberry Pi (`RPI_OMX`).
pub const RPI_ROLE_MAPPINGS: &[RoleMapping] = &[
    RoleMapping {
        role: "video_decoder.avc",
        component_name: "OMX.broadcom.video_decode",
    },
    RoleMapping {
        role: "video_decoder.mpeg2",
        component_name: "OMX.broadcom.video_decode",
    },
    RoleMapping {
        role: "iv_renderer",
        component_name: "OMX.broadcom.video_render",
    },
];

/// Mapping between an OpenMAX IL role string and a known component name.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct RoleMapping {
    pub role: &'static str,
    pub component_name: &'static str,
}

/// Target profile controlling candidate core libraries and static role mappings.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxCoreProfile {
    /// Generic TI OMAP / Qualcomm / Tegra3 search order (`#elif 1` in `omxil_core.c`).
    #[default]
    Standard,
    /// Raspberry Pi Broadcom VideoCore (`RPI_OMX`).
    RaspberryPi,
    /// Bellagio reference implementation (`#else` branch).
    Bellagio,
}

/// Configuration for [`OmxCoreManager`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OmxCoreConfig {
    pub dll_list: Vec<String>,
    pub extra_dll_list: Vec<String>,
    pub role_mappings: Vec<(String, String)>,
}

impl Default for OmxCoreConfig {
    fn default() -> Self {
        Self::for_profile(OmxCoreProfile::Standard)
    }
}

impl OmxCoreConfig {
    /// Builds a configuration matching one of the compile-time profiles in `omxil_core.c`.
    pub fn for_profile(profile: OmxCoreProfile) -> Self {
        match profile {
            OmxCoreProfile::Standard => Self {
                dll_list: OMX_DLL_LIST_STANDARD.iter().map(|&s| s.to_string()).collect(),
                extra_dll_list: Vec::new(),
                role_mappings: Vec::new(),
            },
            OmxCoreProfile::RaspberryPi => Self {
                dll_list: OMX_DLL_LIST_RPI.iter().map(|&s| s.to_string()).collect(),
                extra_dll_list: OMX_EXTRA_DLL_LIST_RPI
                    .iter()
                    .map(|&s| s.to_string())
                    .collect(),
                role_mappings: RPI_ROLE_MAPPINGS
                    .iter()
                    .map(|m| (m.role.to_string(), m.component_name.to_string()))
                    .collect(),
            },
            OmxCoreProfile::Bellagio => Self {
                dll_list: OMX_DLL_LIST_BELLAGIO.iter().map(|&s| s.to_string()).collect(),
                extra_dll_list: Vec::new(),
                role_mappings: Vec::new(),
            },
        }
    }
}

/// OpenMAX IL status/error codes (`OMX_ERRORTYPE` in `OMX_Core.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum OmxError {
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
    SeparateTablesUsed,
    TunnelingUnsupported,
    VendorOrExtension(i32),
}

impl OmxError {
    /// Returns the raw signed 32-bit OpenMAX IL error code (`OMX_S32`).
    pub const fn code(self) -> i32 {
        match self {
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
            Self::SeparateTablesUsed => 0x8000_1023u32 as i32,
            Self::TunnelingUnsupported => 0x8000_1024u32 as i32,
            Self::VendorOrExtension(code) => code,
        }
    }

    /// Converts a raw OpenMAX IL `OMX_ERRORTYPE` integer code into `Ok(())` for
    /// `OMX_ErrorNone` (`0`) or `Err(OmxError)`.
    pub const fn from_raw(code: i32) -> Result<(), Self> {
        const E_INSUFFICIENT_RESOURCES: i32 = 0x8000_1000u32 as i32;
        const E_UNDEFINED: i32 = 0x8000_1001u32 as i32;
        const E_INVALID_COMPONENT_NAME: i32 = 0x8000_1002u32 as i32;
        const E_COMPONENT_NOT_FOUND: i32 = 0x8000_1003u32 as i32;
        const E_INVALID_COMPONENT: i32 = 0x8000_1004u32 as i32;
        const E_BAD_PARAMETER: i32 = 0x8000_1005u32 as i32;
        const E_NOT_IMPLEMENTED: i32 = 0x8000_1006u32 as i32;
        const E_UNDERFLOW: i32 = 0x8000_1007u32 as i32;
        const E_OVERFLOW: i32 = 0x8000_1008u32 as i32;
        const E_HARDWARE: i32 = 0x8000_1009u32 as i32;
        const E_INVALID_STATE: i32 = 0x8000_100Au32 as i32;
        const E_STREAM_CORRUPT: i32 = 0x8000_100Bu32 as i32;
        const E_PORTS_NOT_COMPATIBLE: i32 = 0x8000_100Cu32 as i32;
        const E_RESOURCES_LOST: i32 = 0x8000_100Du32 as i32;
        const E_NO_MORE: i32 = 0x8000_100Eu32 as i32;
        const E_VERSION_MISMATCH: i32 = 0x8000_100Fu32 as i32;
        const E_NOT_READY: i32 = 0x8000_1010u32 as i32;
        const E_TIMEOUT: i32 = 0x8000_1011u32 as i32;
        const E_SAME_STATE: i32 = 0x8000_1012u32 as i32;
        const E_RESOURCES_PREEMPTED: i32 = 0x8000_1013u32 as i32;
        const E_PORT_UNRESPONSIVE_DURING_ALLOCATION: i32 = 0x8000_1014u32 as i32;
        const E_PORT_UNRESPONSIVE_DURING_DEALLOCATION: i32 = 0x8000_1015u32 as i32;
        const E_PORT_UNRESPONSIVE_DURING_STOP: i32 = 0x8000_1016u32 as i32;
        const E_INCORRECT_STATE_TRANSITION: i32 = 0x8000_1017u32 as i32;
        const E_INCORRECT_STATE_OPERATION: i32 = 0x8000_1018u32 as i32;
        const E_UNSUPPORTED_SETTING: i32 = 0x8000_1019u32 as i32;
        const E_UNSUPPORTED_INDEX: i32 = 0x8000_101Au32 as i32;
        const E_BAD_PORT_INDEX: i32 = 0x8000_101Bu32 as i32;
        const E_PORT_UNPOPULATED: i32 = 0x8000_101Cu32 as i32;
        const E_COMPONENT_SUSPENDED: i32 = 0x8000_101Du32 as i32;
        const E_DYNAMIC_RESOURCES_UNAVAILABLE: i32 = 0x8000_101Eu32 as i32;
        const E_MB_ERRORS_IN_FRAME: i32 = 0x8000_101Fu32 as i32;
        const E_FORMAT_NOT_DETECTED: i32 = 0x8000_1020u32 as i32;
        const E_CONTENT_PIPE_OPEN_FAILED: i32 = 0x8000_1021u32 as i32;
        const E_CONTENT_PIPE_CREATION_FAILED: i32 = 0x8000_1022u32 as i32;
        const E_SEPARATE_TABLES_USED: i32 = 0x8000_1023u32 as i32;
        const E_TUNNELING_UNSUPPORTED: i32 = 0x8000_1024u32 as i32;

        match code {
            0 => Ok(()),
            E_INSUFFICIENT_RESOURCES => Err(Self::InsufficientResources),
            E_UNDEFINED => Err(Self::Undefined),
            E_INVALID_COMPONENT_NAME => Err(Self::InvalidComponentName),
            E_COMPONENT_NOT_FOUND => Err(Self::ComponentNotFound),
            E_INVALID_COMPONENT => Err(Self::InvalidComponent),
            E_BAD_PARAMETER => Err(Self::BadParameter),
            E_NOT_IMPLEMENTED => Err(Self::NotImplemented),
            E_UNDERFLOW => Err(Self::Underflow),
            E_OVERFLOW => Err(Self::Overflow),
            E_HARDWARE => Err(Self::Hardware),
            E_INVALID_STATE => Err(Self::InvalidState),
            E_STREAM_CORRUPT => Err(Self::StreamCorrupt),
            E_PORTS_NOT_COMPATIBLE => Err(Self::PortsNotCompatible),
            E_RESOURCES_LOST => Err(Self::ResourcesLost),
            E_NO_MORE => Err(Self::NoMore),
            E_VERSION_MISMATCH => Err(Self::VersionMismatch),
            E_NOT_READY => Err(Self::NotReady),
            E_TIMEOUT => Err(Self::Timeout),
            E_SAME_STATE => Err(Self::SameState),
            E_RESOURCES_PREEMPTED => Err(Self::ResourcesPreempted),
            E_PORT_UNRESPONSIVE_DURING_ALLOCATION => Err(Self::PortUnresponsiveDuringAllocation),
            E_PORT_UNRESPONSIVE_DURING_DEALLOCATION => {
                Err(Self::PortUnresponsiveDuringDeallocation)
            }
            E_PORT_UNRESPONSIVE_DURING_STOP => Err(Self::PortUnresponsiveDuringStop),
            E_INCORRECT_STATE_TRANSITION => Err(Self::IncorrectStateTransition),
            E_INCORRECT_STATE_OPERATION => Err(Self::IncorrectStateOperation),
            E_UNSUPPORTED_SETTING => Err(Self::UnsupportedSetting),
            E_UNSUPPORTED_INDEX => Err(Self::UnsupportedIndex),
            E_BAD_PORT_INDEX => Err(Self::BadPortIndex),
            E_PORT_UNPOPULATED => Err(Self::PortUnpopulated),
            E_COMPONENT_SUSPENDED => Err(Self::ComponentSuspended),
            E_DYNAMIC_RESOURCES_UNAVAILABLE => Err(Self::DynamicResourcesUnavailable),
            E_MB_ERRORS_IN_FRAME => Err(Self::MbErrorsInFrame),
            E_FORMAT_NOT_DETECTED => Err(Self::FormatNotDetected),
            E_CONTENT_PIPE_OPEN_FAILED => Err(Self::ContentPipeOpenFailed),
            E_CONTENT_PIPE_CREATION_FAILED => Err(Self::ContentPipeCreationFailed),
            E_SEPARATE_TABLES_USED => Err(Self::SeparateTablesUsed),
            E_TUNNELING_UNSUPPORTED => Err(Self::TunnelingUnsupported),
            other => Err(Self::VendorOrExtension(other)),
        }
    }

    /// Returns the human-readable `OMX_Error*` name matching VLC's `ErrorToString`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InsufficientResources => "OMX_ErrorInsufficientResources",
            Self::Undefined => "OMX_ErrorUndefined",
            Self::InvalidComponentName => "OMX_ErrorInvalidComponentName",
            Self::ComponentNotFound => "OMX_ErrorComponentNotFound",
            Self::InvalidComponent => "OMX_ErrorInvalidComponent",
            Self::BadParameter => "OMX_ErrorBadParameter",
            Self::NotImplemented => "OMX_ErrorNotImplemented",
            Self::Underflow => "OMX_ErrorUnderflow",
            Self::Overflow => "OMX_ErrorOverflow",
            Self::Hardware => "OMX_ErrorHardware",
            Self::InvalidState => "OMX_ErrorInvalidState",
            Self::StreamCorrupt => "OMX_ErrorStreamCorrupt",
            Self::PortsNotCompatible => "OMX_ErrorPortsNotCompatible",
            Self::ResourcesLost => "OMX_ErrorResourcesLost",
            Self::NoMore => "OMX_ErrorNoMore",
            Self::VersionMismatch => "OMX_ErrorVersionMismatch",
            Self::NotReady => "OMX_ErrorNotReady",
            Self::Timeout => "OMX_ErrorTimeout",
            Self::SameState => "OMX_ErrorSameState",
            Self::ResourcesPreempted => "OMX_ErrorResourcesPreempted",
            Self::PortUnresponsiveDuringAllocation => "OMX_ErrorPortUnresponsiveDuringAllocation",
            Self::PortUnresponsiveDuringDeallocation => {
                "OMX_ErrorPortUnresponsiveDuringDeallocation"
            }
            Self::PortUnresponsiveDuringStop => "OMX_ErrorPortUnresponsiveDuringStop",
            Self::IncorrectStateTransition => "OMX_ErrorIncorrectStateTransition",
            Self::IncorrectStateOperation => "OMX_ErrorIncorrectStateOperation",
            Self::UnsupportedSetting => "OMX_ErrorUnsupportedSetting",
            Self::UnsupportedIndex => "OMX_ErrorUnsupportedIndex",
            Self::BadPortIndex => "OMX_ErrorBadPortIndex",
            Self::PortUnpopulated => "OMX_ErrorPortUnpopulated",
            Self::ComponentSuspended => "OMX_ErrorComponentSuspended",
            Self::DynamicResourcesUnavailable => "OMX_ErrorDynamicResourcesUnavailable",
            Self::MbErrorsInFrame => "OMX_ErrorMbErrorsInFrame",
            Self::FormatNotDetected => "OMX_ErrorFormatNotDetected",
            Self::ContentPipeOpenFailed => "OMX_ErrorContentPipeOpenFailed",
            Self::ContentPipeCreationFailed => "OMX_ErrorContentPipeCreationFailed",
            Self::SeparateTablesUsed => "OMX_ErrorSeperateTablesUsed",
            Self::TunnelingUnsupported => "OMX_ErrorTunnelingUnsupported",
            Self::VendorOrExtension(_) => "OMX_ErrorVendorOrExtension",
        }
    }
}

impl fmt::Display for OmxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::VendorOrExtension(code) => {
                write!(f, "OMX_ErrorVendorOrExtension (0x{:08x})", *code as u32)
            }
            other => write!(f, "{} (0x{:08x})", other.as_str(), other.code() as u32),
        }
    }
}

impl std::error::Error for OmxError {}

impl From<OmxError> for VlcError {
    fn from(err: OmxError) -> Self {
        match err {
            OmxError::InsufficientResources => Self::NoMem,
            OmxError::Timeout => Self::Timeout,
            OmxError::ComponentNotFound | OmxError::NoMore => Self::NotFound(err.to_string()),
            OmxError::BadParameter | OmxError::InvalidComponentName | OmxError::BadPortIndex => {
                Self::InvalidArg(err.to_string())
            }
            OmxError::NotImplemented
            | OmxError::UnsupportedSetting
            | OmxError::UnsupportedIndex
            | OmxError::TunnelingUnsupported => Self::Unsupported(err.to_string()),
            other => Self::Generic(other.to_string()),
        }
    }
}

pub type OmxResult<T> = Result<T, OmxError>;

/// Opaque OpenMAX IL component handle (`OMX_HANDLETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OmxHandle(pub u64);

/// Event callbacks passed to `OMX_GetHandle` (`OMX_CALLBACKTYPE`).
pub trait OmxCallbackHandler: Send + Sync {
    fn event_handler(&self, handle: OmxHandle, app_data: u64, event: u32, data1: u32, data2: u32);
    fn empty_buffer_done(&self, handle: OmxHandle, app_data: u64, buffer_id: u64);
    fn fill_buffer_done(&self, handle: OmxHandle, app_data: u64, buffer_id: u64);
}

/// Resolved OpenMAX IL core entrypoints (`pf_init`, `pf_deinit`, `pf_get_handle`,
/// `pf_free_handle`, `pf_component_enum`, `pf_get_roles_of_component`).
pub trait OmxCoreApi: Send + Sync {
    /// `OMX_Init`
    fn omx_init(&self) -> OmxResult<()>;

    /// `OMX_Deinit`
    fn omx_deinit(&self) -> OmxResult<()>;

    /// `OMX_GetHandle`
    fn omx_get_handle(
        &self,
        component_name: &str,
        app_data: u64,
        callbacks: Option<Arc<dyn OmxCallbackHandler>>,
    ) -> OmxResult<OmxHandle>;

    /// `OMX_FreeHandle`
    fn omx_free_handle(&self, handle: OmxHandle) -> OmxResult<()>;

    /// `OMX_ComponentNameEnum`
    fn omx_component_name_enum(&self, index: u32) -> OmxResult<String>;

    /// `OMX_GetRolesOfComponent`
    fn omx_get_roles_of_component(&self, component_name: &str) -> OmxResult<Vec<String>>;
}

/// Optional host initialization hooks loaded from `extra_dll_list`
/// (`bcm_host_init` / `bcm_host_deinit` on Raspberry Pi).
pub trait OmxHostApi: Send + Sync {
    fn host_init(&self);
    fn host_deinit(&self);
}

/// Safe abstraction over dynamic library loading (`dll_open`, `dlsym`, `dll_close`).
pub trait OmxCoreLibraryLoader: Send + Sync {
    /// Attempts to open an OpenMAX IL core library and resolve all 6 required `OMX_*` symbols.
    fn open_core(&self, path: &str) -> Result<Arc<dyn OmxCoreApi>, String>;

    /// Attempts to open an optional extra host library (e.g. `libbcm_host.so`).
    fn open_extra(&self, path: &str) -> Result<Arc<dyn OmxHostApi>, String>;
}

/// Truncates a component or role name to fit in `OMX_MAX_STRINGNAME_SIZE` bytes
/// including the C NUL terminator (at most `OMX_MAX_STRINGNAME_SIZE - 1` UTF-8 bytes,
/// stopping at any embedded NUL byte).
pub fn truncate_omx_name(name: &str) -> String {
    let before_nul = name.split('\0').next().unwrap_or("");
    let max_bytes = OMX_MAX_STRINGNAME_SIZE.saturating_sub(1);
    if before_nul.len() <= max_bytes {
        return before_nul.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !before_nul.is_char_boundary(end) {
        end -= 1;
    }
    before_nul[..end].to_string()
}

#[derive(Default)]
struct OmxCoreInner {
    refcount: u32,
    core_dll_name: Option<String>,
    core_api: Option<Arc<dyn OmxCoreApi>>,
    extra_dll_name: Option<String>,
    extra_api: Option<Arc<dyn OmxHostApi>>,
    diagnostics: Vec<String>,
}

impl OmxCoreInner {
    const fn new() -> Self {
        Self {
            refcount: 0,
            core_dll_name: None,
            core_api: None,
            extra_dll_name: None,
            extra_api: None,
            diagnostics: Vec::new(),
        }
    }

    /// Mirrors `CloseExtraDll` in `omxil_core.c`: calls `pf_host_deinit()` if present
    /// and intentionally retains the host library handle because `libbcm_host.so` cannot
    /// be unloaded cleanly once initialized.
    fn close_extra_dll(&mut self) {
        if let Some(extra) = self.extra_api.as_ref() {
            extra.host_deinit();
        }
    }
}

/// Thread-safe OpenMAX IL core manager mirroring the global state protected by
/// `omx_core_mutex` in `modules/codec/omxil/omxil_core.c`.
pub struct OmxCoreManager {
    config: OmxCoreConfig,
    inner: Mutex<OmxCoreInner>,
}

impl OmxCoreManager {
    /// Creates a new `OmxCoreManager` with the given library search configuration.
    pub fn new(config: OmxCoreConfig) -> Self {
        Self {
            config,
            inner: Mutex::new(OmxCoreInner::new()),
        }
    }

    /// Initializes the OpenMAX IL core (`InitOmxCore`), incrementing the reference count
    /// if already initialized.
    pub fn init_omx_core(&self, loader: &dyn OmxCoreLibraryLoader) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("omx_core_mutex poisoned".to_string()))?;

        if guard.refcount > 0 {
            guard.refcount = guard
                .refcount
                .checked_add(1)
                .ok_or_else(|| VlcError::Generic("omx_refcount overflow".to_string()))?;
            return Ok(());
        }

        // Load an extra host library first, if configured and not yet retained.
        if guard.extra_api.is_none() {
            for extra_path in &self.config.extra_dll_list {
                if let Ok(extra) = loader.open_extra(extra_path) {
                    extra.host_init();
                    guard.extra_dll_name = Some(extra_path.clone());
                    guard.extra_api = Some(extra);
                    break;
                }
            }
        } else if let Some(extra) = guard.extra_api.as_ref() {
            extra.host_init();
        }

        // Load the OMX core and resolve the 6 required OMX_* symbols.
        let mut loaded_core: Option<(String, Arc<dyn OmxCoreApi>)> = None;
        for dll_path in &self.config.dll_list {
            match loader.open_core(dll_path) {
                Ok(api) => {
                    loaded_core = Some((dll_path.clone(), api));
                    break;
                }
                Err(reason) => {
                    guard.diagnostics.push(format!(
                        "cannot load/resolve OMX_* symbols in `{dll_path}' ({reason})"
                    ));
                }
            }
        }

        let (dll_name, core_api) = match loaded_core {
            Some(pair) => pair,
            None => {
                guard.close_extra_dll();
                return Err(VlcError::Generic(
                    "failed to load any OpenMAX IL core library".to_string(),
                ));
            }
        };

        // Initialize the OMX core via `pf_init()`.
        if let Err(omx_err) = core_api.omx_init() {
            guard.diagnostics.push(format!(
                "OMX_Init failed ({:x}: {})",
                omx_err.code() as u32,
                omx_err.as_str()
            ));
            drop(core_api);
            guard.close_extra_dll();
            return Err(VlcError::from(omx_err));
        }

        guard.core_dll_name = Some(dll_name);
        guard.core_api = Some(core_api);
        guard.refcount = 1;
        Ok(())
    }

    /// Decrements the reference count and deinitializes the OpenMAX IL core when it
    /// reaches zero (`DeinitOmxCore`).
    pub fn deinit_omx_core(&self) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("omx_core_mutex poisoned".to_string()))?;

        if guard.refcount == 0 {
            return Err(VlcError::Generic(
                "DeinitOmxCore called when omx_refcount is 0".to_string(),
            ));
        }

        guard.refcount -= 1;
        if guard.refcount == 0 {
            let deinit_result = if let Some(core_api) = guard.core_api.take() {
                core_api.omx_deinit()
            } else {
                Ok(())
            };
            guard.core_dll_name = None;
            guard.close_extra_dll();
            if let Err(omx_err) = deinit_result {
                return Err(VlcError::from(omx_err));
            }
        }
        Ok(())
    }

    /// Enumerates components registered with the initialized OpenMAX IL core and returns
    /// those matching `role` (`CreateComponentsList`), capped at [`MAX_COMPONENTS_LIST_SIZE`].
    pub fn create_components_list(&self, role: Option<&str>) -> VlcResult<Vec<String>> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("omx_core_mutex poisoned".to_string()))?;

        let mut components = Vec::new();
        let Some(target_role) = role else {
            guard
                .diagnostics
                .push("found 0 matching components for role (null)".to_string());
            return Ok(components);
        };

        let core_api = guard
            .core_api
            .clone()
            .ok_or_else(|| VlcError::Generic("OpenMAX IL core is not initialized".to_string()))?;

        let mut index: u32 = 0;
        loop {
            let raw_name = match core_api.omx_component_name_enum(index) {
                Ok(name) => name,
                Err(_) => break,
            };
            let comp_name = truncate_omx_name(&raw_name);
            guard.diagnostics.push(format!("component {comp_name}"));

            let mapped_match = self
                .config
                .role_mappings
                .iter()
                .any(|(r, c)| r == target_role && c == &comp_name);

            let mut found = mapped_match;
            if !found {
                if let Ok(roles) = core_api.omx_get_roles_of_component(&comp_name) {
                    for r in &roles {
                        let role_name = truncate_omx_name(r);
                        guard.diagnostics.push(format!("  - role: {role_name}"));
                        if role_name == target_role {
                            found = true;
                        }
                    }
                }
            }

            if found {
                if components.len() >= MAX_COMPONENTS_LIST_SIZE {
                    guard
                        .diagnostics
                        .push("too many matching components".to_string());
                } else {
                    components.push(comp_name);
                }
            }

            match index.checked_add(1) {
                Some(next) => index = next,
                None => break,
            }
        }

        guard.diagnostics.push(format!(
            "found {} matching components for role {target_role}",
            components.len()
        ));
        for c in &components {
            guard.diagnostics.push(format!("- {c}"));
        }

        Ok(components)
    }

    /// Acquires an OpenMAX IL component handle (`pf_get_handle`).
    pub fn get_handle(
        &self,
        component_name: &str,
        app_data: u64,
        callbacks: Option<Arc<dyn OmxCallbackHandler>>,
    ) -> VlcResult<OmxHandle> {
        let core_api = {
            let guard = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("omx_core_mutex poisoned".to_string()))?;
            guard.core_api.clone().ok_or_else(|| {
                VlcError::Generic("OpenMAX IL core is not initialized".to_string())
            })?
        };
        core_api
            .omx_get_handle(component_name, app_data, callbacks)
            .map_err(VlcError::from)
    }

    /// Releases an OpenMAX IL component handle (`pf_free_handle`).
    pub fn free_handle(&self, handle: OmxHandle) -> VlcResult<()> {
        let core_api = {
            let guard = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("omx_core_mutex poisoned".to_string()))?;
            guard.core_api.clone().ok_or_else(|| {
                VlcError::Generic("OpenMAX IL core is not initialized".to_string())
            })?
        };
        core_api.omx_free_handle(handle).map_err(VlcError::from)
    }

    /// Returns the active reference count (`omx_refcount`).
    pub fn refcount(&self) -> u32 {
        self.inner.lock().map(|g| g.refcount).unwrap_or(0)
    }

    /// Returns whether the OpenMAX IL core is currently initialized.
    pub fn is_initialized(&self) -> bool {
        self.inner
            .lock()
            .map(|g| g.refcount > 0 && g.core_api.is_some())
            .unwrap_or(false)
    }

    /// Returns the name/path of the currently loaded core library, if initialized.
    pub fn loaded_dll(&self) -> Option<String> {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.core_dll_name.clone())
    }

    /// Returns the name/path of the retained extra host library, if loaded.
    pub fn loaded_extra_dll(&self) -> Option<String> {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.extra_dll_name.clone())
    }

    /// Returns a snapshot of accumulated diagnostic log lines.
    pub fn diagnostics(&self) -> Vec<String> {
        self.inner
            .lock()
            .map(|g| g.diagnostics.clone())
            .unwrap_or_default()
    }
}

static GLOBAL_OMX_CORE: OnceLock<OmxCoreManager> = OnceLock::new();

/// Returns the process-wide OpenMAX IL core manager (`omx_core_mutex` / `omx_refcount`).
pub fn global_omx_core() -> &'static OmxCoreManager {
    GLOBAL_OMX_CORE.get_or_init(|| OmxCoreManager::new(OmxCoreConfig::default()))
}

/// Initializes the process-wide OpenMAX IL core using the supplied library loader.
pub fn init_omx_core(loader: &dyn OmxCoreLibraryLoader) -> VlcResult<()> {
    global_omx_core().init_omx_core(loader)
}

/// Deinitializes the process-wide OpenMAX IL core when its reference count drops to zero.
pub fn deinit_omx_core() -> VlcResult<()> {
    global_omx_core().deinit_omx_core()
}

/// Lists matching components from the process-wide OpenMAX IL core for `role`.
pub fn create_components_list(role: Option<&str>) -> VlcResult<Vec<String>> {
    global_omx_core().create_components_list(role)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicU32, Ordering};

    struct MockHost {
        inits: AtomicU32,
        deinits: AtomicU32,
    }

    impl MockHost {
        fn new() -> Self {
            Self {
                inits: AtomicU32::new(0),
                deinits: AtomicU32::new(0),
            }
        }
    }

    impl OmxHostApi for MockHost {
        fn host_init(&self) {
            self.inits.fetch_add(1, Ordering::SeqCst);
        }

        fn host_deinit(&self) {
            self.deinits.fetch_add(1, Ordering::SeqCst);
        }
    }

    struct MockCore {
        fail_init: Option<OmxError>,
        init_calls: AtomicU32,
        deinit_calls: AtomicU32,
        components: Vec<(String, Vec<String>)>,
        next_handle: AtomicU32,
        freed_handles: Mutex<Vec<OmxHandle>>,
    }

    impl MockCore {
        fn new(components: Vec<(String, Vec<String>)>) -> Self {
            Self {
                fail_init: None,
                init_calls: AtomicU32::new(0),
                deinit_calls: AtomicU32::new(0),
                components,
                next_handle: AtomicU32::new(1),
                freed_handles: Mutex::new(Vec::new()),
            }
        }
    }

    impl OmxCoreApi for MockCore {
        fn omx_init(&self) -> OmxResult<()> {
            self.init_calls.fetch_add(1, Ordering::SeqCst);
            if let Some(err) = self.fail_init {
                return Err(err);
            }
            Ok(())
        }

        fn omx_deinit(&self) -> OmxResult<()> {
            self.deinit_calls.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }

        fn omx_get_handle(
            &self,
            component_name: &str,
            _app_data: u64,
            _callbacks: Option<Arc<dyn OmxCallbackHandler>>,
        ) -> OmxResult<OmxHandle> {
            if self.components.iter().any(|(name, _)| name == component_name) {
                let id = self.next_handle.fetch_add(1, Ordering::SeqCst) as u64;
                Ok(OmxHandle(id))
            } else {
                Err(OmxError::ComponentNotFound)
            }
        }

        fn omx_free_handle(&self, handle: OmxHandle) -> OmxResult<()> {
            if let Ok(mut freed) = self.freed_handles.lock() {
                freed.push(handle);
            }
            Ok(())
        }

        fn omx_component_name_enum(&self, index: u32) -> OmxResult<String> {
            self.components
                .get(index as usize)
                .map(|(name, _)| name.clone())
                .ok_or(OmxError::NoMore)
        }

        fn omx_get_roles_of_component(&self, component_name: &str) -> OmxResult<Vec<String>> {
            self.components
                .iter()
                .find(|(name, _)| name == component_name)
                .map(|(_, roles)| roles.clone())
                .ok_or(OmxError::ComponentNotFound)
        }
    }

    struct MockLoader {
        cores: HashMap<String, Result<Arc<MockCore>, String>>,
        extras: HashMap<String, Arc<MockHost>>,
    }

    impl OmxCoreLibraryLoader for MockLoader {
        fn open_core(&self, path: &str) -> Result<Arc<dyn OmxCoreApi>, String> {
            match self.cores.get(path) {
                Some(Ok(core)) => Ok(core.clone()),
                Some(Err(err)) => Err(err.clone()),
                None => Err(format!("library not found: {path}")),
            }
        }

        fn open_extra(&self, path: &str) -> Result<Arc<dyn OmxHostApi>, String> {
            self.extras
                .get(path)
                .map(|h| h.clone() as Arc<dyn OmxHostApi>)
                .ok_or_else(|| format!("extra library not found: {path}"))
        }
    }

    #[test]
    fn init_and_deinit_refcounting_and_fallback() {
        let core = Arc::new(MockCore::new(vec![(
            "OMX.qcom.video.decoder.avc".to_string(),
            vec!["video_decoder.avc".to_string()],
        )]));

        let mut cores = HashMap::new();
        cores.insert(
            "libOMX_Core.so".to_string(),
            Err("missing OMX_Init".to_string()),
        );
        cores.insert("libOmxCore.so".to_string(), Ok(core.clone()));

        let loader = MockLoader {
            cores,
            extras: HashMap::new(),
        };

        let mgr = OmxCoreManager::new(OmxCoreConfig::for_profile(OmxCoreProfile::Standard));
        assert!(!mgr.is_initialized());

        mgr.init_omx_core(&loader).expect("first init succeeds");
        mgr.init_omx_core(&loader).expect("second init increments refcount");
        assert_eq!(mgr.refcount(), 2);
        assert_eq!(mgr.loaded_dll().as_deref(), Some("libOmxCore.so"));
        assert_eq!(core.init_calls.load(Ordering::SeqCst), 1);

        let handle = mgr
            .get_handle("OMX.qcom.video.decoder.avc", 0, None)
            .expect("get_handle succeeds");
        mgr.free_handle(handle).expect("free_handle succeeds");
        assert_eq!(
            core.freed_handles.lock().expect("lock").as_slice(),
            &[handle]
        );

        mgr.deinit_omx_core().expect("first deinit decrements refcount");
        assert_eq!(mgr.refcount(), 1);
        assert_eq!(core.deinit_calls.load(Ordering::SeqCst), 0);

        mgr.deinit_omx_core().expect("second deinit tears down core");
        assert_eq!(mgr.refcount(), 0);
        assert!(!mgr.is_initialized());
        assert_eq!(core.deinit_calls.load(Ordering::SeqCst), 1);
        assert!(mgr.deinit_omx_core().is_err());
    }

    #[test]
    fn rpi_extra_dll_and_init_failure_rollback() {
        let host = Arc::new(MockHost::new());
        let failing_core = Arc::new(MockCore {
            fail_init: Some(OmxError::Hardware),
            ..MockCore::new(Vec::new())
        });

        let mut cores = HashMap::new();
        cores.insert(
            "/opt/vc/lib/libopenmaxil.so".to_string(),
            Ok(failing_core.clone()),
        );
        let mut extras = HashMap::new();
        extras.insert("/opt/vc/lib/libbcm_host.so".to_string(), host.clone());

        let loader = MockLoader { cores, extras };
        let mgr = OmxCoreManager::new(OmxCoreConfig::for_profile(OmxCoreProfile::RaspberryPi));

        let err = mgr.init_omx_core(&loader).expect_err("OMX_Init failure must error");
        assert!(matches!(err, VlcError::Generic(_)));
        assert!(!mgr.is_initialized());
        assert_eq!(mgr.refcount(), 0);
        assert_eq!(host.inits.load(Ordering::SeqCst), 1);
        assert_eq!(host.deinits.load(Ordering::SeqCst), 1);
        assert_eq!(
            mgr.loaded_extra_dll().as_deref(),
            Some("/opt/vc/lib/libbcm_host.so")
        );
    }

    #[test]
    fn create_components_list_respects_role_mappings_and_limit() {
        // Build 40 components: 1 via RPI role mapping without advertised roles, plus 39 via roles.
        let mut list = vec![("OMX.broadcom.video_decode".to_string(), Vec::new())];
        for i in 0..39 {
            list.push((
                format!("OMX.vendor.avc.{i:02}"),
                vec!["video_decoder.avc".to_string()],
            ));
        }
        list.push((
            "OMX.vendor.aac".to_string(),
            vec!["audio_decoder.aac".to_string()],
        ));

        let core = Arc::new(MockCore::new(list));
        let mut cores = HashMap::new();
        cores.insert("/opt/vc/lib/libopenmaxil.so".to_string(), Ok(core));

        let loader = MockLoader {
            cores,
            extras: HashMap::new(),
        };

        let mgr = OmxCoreManager::new(OmxCoreConfig::for_profile(OmxCoreProfile::RaspberryPi));
        mgr.init_omx_core(&loader).expect("init succeeds");

        let avc = mgr
            .create_components_list(Some("video_decoder.avc"))
            .expect("list succeeds");
        assert_eq!(avc.len(), MAX_COMPONENTS_LIST_SIZE);
        assert_eq!(avc[0], "OMX.broadcom.video_decode");
        assert_eq!(avc[31], "OMX.vendor.avc.30");

        let empty = mgr.create_components_list(None).expect("null role returns empty");
        assert!(empty.is_empty());

        let aac = mgr
            .create_components_list(Some("audio_decoder.aac"))
            .expect("aac list succeeds");
        assert_eq!(aac, vec!["OMX.vendor.aac".to_string()]);
    }

    #[test]
    fn omx_error_roundtrip_and_name_truncation() {
        assert!(OmxError::from_raw(0).is_ok());
        assert_eq!(
            OmxError::from_raw(OmxError::NoMore.code()),
            Err(OmxError::NoMore)
        );
        assert_eq!(OmxError::NoMore.as_str(), "OMX_ErrorNoMore");

        let long_name = "A".repeat(200);
        let truncated = truncate_omx_name(&long_name);
        assert_eq!(truncated.len(), OMX_MAX_STRINGNAME_SIZE - 1);

        assert_eq!(truncate_omx_name("OMX.test\0ignored"), "OMX.test");
    }
}
