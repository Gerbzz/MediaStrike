//! Pure-Rust port of `videolan/vlc` `modules/codec/omxil/omxil_core.h`.
//!
//! Original C header:
//! - File: `modules/codec/omxil/omxil_core.h`
//! - Copyright (C) 2010 VLC authors and VideoLAN
//! - Authors: Gildas Bazin <gbazin@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides the OpenMAX IL core entry-point interface (`pf_init`, `pf_deinit`,
//! `pf_get_handle`, `pf_free_handle`, `pf_component_enum`,
//! `pf_get_roles_of_component`), core lifecycle management (`InitOmxCore`,
//! `DeinitOmxCore`), and component role enumeration (`CreateComponentsList`).

use std::fmt;
use std::sync::Mutex;

use crate::prelude::*;

/// Maximum number of matching OpenMAX IL components returned by
/// `create_components_list` (`MAX_COMPONENTS_LIST_SIZE` in `omxil_core.h`).
pub const MAX_COMPONENTS_LIST_SIZE: usize = 32;

/// Maximum length in bytes of an OpenMAX IL component or role string,
/// including the terminating NUL byte (`OMX_MAX_STRINGNAME_SIZE` in `OMX_Core.h`).
pub const OMX_MAX_STRINGNAME_SIZE: usize = 128;

/// OpenMAX IL 32-bit unsigned integer (`OMX_U32`).
pub type OmxU32 = u32;

/// OpenMAX IL 32-bit signed integer (`OMX_S32`).
pub type OmxS32 = i32;

/// Opaque OpenMAX IL component handle (`OMX_HANDLETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxHandle(pub usize);

/// OpenMAX IL core error codes (`OMX_ERRORTYPE` from `OMX_Core.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum OmxError {
    /// `OMX_ErrorNone` (`0x00000000`)
    None,
    /// `OMX_ErrorInsufficientResources` (`0x80001000`)
    InsufficientResources,
    /// `OMX_ErrorUndefined` (`0x80001001`)
    Undefined,
    /// `OMX_ErrorInvalidComponentName` (`0x80001002`)
    InvalidComponentName,
    /// `OMX_ErrorComponentNotFound` (`0x80001003`)
    ComponentNotFound,
    /// `OMX_ErrorInvalidComponent` (`0x80001004`)
    InvalidComponent,
    /// `OMX_ErrorBadParameter` (`0x80001005`)
    BadParameter,
    /// `OMX_ErrorNotImplemented` (`0x80001006`)
    NotImplemented,
    /// `OMX_ErrorUnderflow` (`0x80001007`)
    Underflow,
    /// `OMX_ErrorOverflow` (`0x80001008`)
    Overflow,
    /// `OMX_ErrorHardware` (`0x80001009`)
    Hardware,
    /// `OMX_ErrorInvalidState` (`0x8000100A`)
    InvalidState,
    /// `OMX_ErrorStreamCorrupt` (`0x8000100B`)
    StreamCorrupt,
    /// `OMX_ErrorPortsNotCompatible` (`0x8000100C`)
    PortsNotCompatible,
    /// `OMX_ErrorResourcesLost` (`0x8000100D`)
    ResourcesLost,
    /// `OMX_ErrorNoMore` (`0x8000100E`)
    NoMore,
    /// `OMX_ErrorVersionMismatch` (`0x8000100F`)
    VersionMismatch,
    /// `OMX_ErrorNotReady` (`0x80001010`)
    NotReady,
    /// `OMX_ErrorTimeout` (`0x80001011`)
    Timeout,
    /// `OMX_ErrorSameState` (`0x80001012`)
    SameState,
    /// `OMX_ErrorResourcesPreempted` (`0x80001013`)
    ResourcesPreempted,
    /// `OMX_ErrorPortUnresponsiveDuringAllocation` (`0x80001014`)
    PortUnresponsiveDuringAllocation,
    /// `OMX_ErrorPortUnresponsiveDuringDeallocation` (`0x80001015`)
    PortUnresponsiveDuringDeallocation,
    /// `OMX_ErrorPortUnresponsiveDuringStop` (`0x80001016`)
    PortUnresponsiveDuringStop,
    /// `OMX_ErrorIncorrectStateTransition` (`0x80001017`)
    IncorrectStateTransition,
    /// `OMX_ErrorIncorrectStateOperation` (`0x80001018`)
    IncorrectStateOperation,
    /// `OMX_ErrorUnsupportedSetting` (`0x80001019`)
    UnsupportedSetting,
    /// `OMX_ErrorUnsupportedIndex` (`0x8000101A`)
    UnsupportedIndex,
    /// `OMX_ErrorBadPortIndex` (`0x8000101B`)
    BadPortIndex,
    /// `OMX_ErrorPortUnpopulated` (`0x8000101C`)
    PortUnpopulated,
    /// `OMX_ErrorComponentSuspended` (`0x8000101D`)
    ComponentSuspended,
    /// `OMX_ErrorDynamicResourcesUnavailable` (`0x8000101E`)
    DynamicResourcesUnavailable,
    /// `OMX_ErrorMbErrorsInFrame` (`0x8000101F`)
    MbErrorsInFrame,
    /// `OMX_ErrorFormatNotDetected` (`0x80001020`)
    FormatNotDetected,
    /// `OMX_ErrorContentPipeOpenFailed` (`0x80001021`)
    ContentPipeOpenFailed,
    /// `OMX_ErrorContentPipeCreationFailed` (`0x80001022`)
    ContentPipeCreationFailed,
    /// `OMX_ErrorSeperateTablesUsed` (`0x80001023`)
    SeparateTablesUsed,
    /// `OMX_ErrorTunnelingUnsupported` (`0x80001024`)
    TunnelingUnsupported,
    /// Khronos extension or vendor-specific error code (`0x8F000000..` / `0x90000000..`).
    VendorOrExtension(u32),
}

impl OmxError {
    /// Converts a raw 32-bit `OMX_ERRORTYPE` value into [`OmxError`].
    pub const fn from_raw(code: u32) -> Self {
        match code {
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
            0x8000_1023 => Self::SeparateTablesUsed,
            0x8000_1024 => Self::TunnelingUnsupported,
            other => Self::VendorOrExtension(other),
        }
    }

    /// Returns the raw 32-bit `OMX_ERRORTYPE` value.
    pub const fn to_raw(self) -> u32 {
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
            Self::SeparateTablesUsed => 0x8000_1023,
            Self::TunnelingUnsupported => 0x8000_1024,
            Self::VendorOrExtension(code) => code,
        }
    }

    /// Maps this OpenMAX IL error to a [`VlcError`].
    pub fn to_vlc_error(self) -> VlcError {
        match self {
            Self::InsufficientResources => VlcError::NoMem,
            Self::Timeout => VlcError::Timeout,
            Self::ComponentNotFound => VlcError::NotFound(self.to_string()),
            Self::InvalidComponentName | Self::BadParameter | Self::BadPortIndex => {
                VlcError::InvalidArg(self.to_string())
            }
            Self::NotImplemented | Self::UnsupportedSetting | Self::UnsupportedIndex | Self::TunnelingUnsupported => {
                VlcError::Unsupported(self.to_string())
            }
            other => VlcError::Generic(other.to_string()),
        }
    }

    /// Converts an `OMX_ERRORTYPE`-like status into `VlcResult<()>`.
    pub fn into_vlc_result(self) -> VlcResult<()> {
        if self == Self::None {
            Ok(())
        } else {
            Err(self.to_vlc_error())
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
            Self::PortUnresponsiveDuringStop => write!(f, "OMX_ErrorPortUnresponsiveDuringStop"),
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
            Self::SeparateTablesUsed => write!(f, "OMX_ErrorSeperateTablesUsed"),
            Self::TunnelingUnsupported => write!(f, "OMX_ErrorTunnelingUnsupported"),
            Self::VendorOrExtension(code) => write!(f, "OMX_Error(0x{code:08x})"),
        }
    }
}

impl std::error::Error for OmxError {}

/// OpenMAX IL event kinds delivered via `OMX_CALLBACKTYPE::EventHandler`.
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
    VendorOrExtension(u32),
}

/// Safe callback interface corresponding to `OMX_CALLBACKTYPE`.
pub trait OmxCallbackHandler: Send + Sync {
    /// Corresponds to `OMX_CALLBACKTYPE::EventHandler`.
    fn event_handler(
        &self,
        component: OmxHandle,
        app_data: usize,
        event: OmxEventType,
        data1: u32,
        data2: u32,
    ) -> OmxError;

    /// Corresponds to `OMX_CALLBACKTYPE::EmptyBufferDone`.
    fn empty_buffer_done(
        &self,
        component: OmxHandle,
        app_data: usize,
        buffer_id: usize,
    ) -> OmxError;

    /// Corresponds to `OMX_CALLBACKTYPE::FillBufferDone`.
    fn fill_buffer_done(
        &self,
        component: OmxHandle,
        app_data: usize,
        buffer_id: usize,
    ) -> OmxError;
}

/// OpenMAX IL core entry points declared as `extern (*pf_*)` function pointers
/// in `modules/codec/omxil/omxil_core.h`.
///
/// Each method maps 1-to-1 to one of:
/// - `pf_init` (`OMX_Init`)
/// - `pf_deinit` (`OMX_Deinit`)
/// - `pf_get_handle` (`OMX_GetHandle`)
/// - `pf_free_handle` (`OMX_FreeHandle`)
/// - `pf_component_enum` (`OMX_ComponentNameEnum`)
/// - `pf_get_roles_of_component` (`OMX_GetRolesOfComponent`)
pub trait OmxCoreBackend: Send + Sync {
    /// Corresponds to `pf_init`: initializes the OpenMAX IL core.
    fn pf_init(&self) -> OmxError;

    /// Corresponds to `pf_deinit`: deinitializes the OpenMAX IL core.
    fn pf_deinit(&self) -> OmxError;

    /// Corresponds to `pf_get_handle`: instantiates a named component.
    fn pf_get_handle(
        &self,
        component_name: &str,
        app_data: usize,
        callbacks: Option<&dyn OmxCallbackHandler>,
    ) -> Result<OmxHandle, OmxError>;

    /// Corresponds to `pf_free_handle`: destroys a component handle.
    fn pf_free_handle(&self, handle: OmxHandle) -> OmxError;

    /// Corresponds to `pf_component_enum`: returns the component name at `index`,
    /// or `Err(OmxError::NoMore)` when `index` is out of range.
    fn pf_component_enum(&self, index: OmxU32) -> Result<String, OmxError>;

    /// Corresponds to `pf_get_roles_of_component`: returns all roles supported
    /// by the named component.
    fn pf_get_roles_of_component(&self, component_name: &str) -> Result<Vec<String>, OmxError>;
}

/// Static fallback role-to-component mapping entry (used when a vendor core
/// omits role metadata on `OMX_GetRolesOfComponent`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxRoleMapping<'a> {
    pub role: &'a str,
    pub component_name: &'a str,
}

/// Reference-counted OpenMAX IL core lifecycle controller mirroring
/// `InitOmxCore` / `DeinitOmxCore` and the `omx_refcount` state in `omxil_core.c`.
pub struct OmxCore<B: OmxCoreBackend> {
    backend: B,
    refcount: Mutex<usize>,
}

impl<B: OmxCoreBackend> OmxCore<B> {
    /// Creates a new uninitialized OpenMAX IL core wrapper around `backend`.
    pub fn new(backend: B) -> Self {
        Self {
            backend,
            refcount: Mutex::new(0),
        }
    }

    /// Returns a reference to the underlying [`OmxCoreBackend`].
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Returns the active initialization reference count.
    pub fn refcount(&self) -> usize {
        *self.refcount.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Mirrors `InitOmxCore(vlc_object_t *)`.
    ///
    /// Increments the reference count if already initialized; otherwise invokes
    /// `pf_init` and increments the count only on `OMX_ErrorNone`.
    pub fn init_omx_core(&self) -> VlcResult<()> {
        let mut count = self.refcount.lock().unwrap_or_else(|e| e.into_inner());
        if *count > 0 {
            *count += 1;
            return Ok(());
        }

        let err = self.backend.pf_init();
        err.into_vlc_result()?;
        *count += 1;
        Ok(())
    }

    /// Mirrors `DeinitOmxCore(void)`.
    ///
    /// Decrements the reference count when non-zero and calls `pf_deinit` when
    /// the final reference is released.
    pub fn deinit_omx_core(&self) -> VlcResult<()> {
        let mut count = self.refcount.lock().unwrap_or_else(|e| e.into_inner());
        if *count == 0 {
            return Ok(());
        }
        *count -= 1;
        if *count == 0 {
            return self.backend.pf_deinit().into_vlc_result();
        }
        Ok(())
    }

    /// Mirrors `CreateComponentsList` for the active backend, returning up to
    /// [`MAX_COMPONENTS_LIST_SIZE`] matching component names.
    pub fn create_components_list(&self, role: Option<&str>) -> Vec<String> {
        create_components_list(&self.backend, role)
    }
}

/// Enumerates OpenMAX IL components via `pf_component_enum` and
/// `pf_get_roles_of_component` matching `role`, capped at
/// [`MAX_COMPONENTS_LIST_SIZE`].
///
/// Mirrors `CreateComponentsList` in `modules/codec/omxil/omxil_core.h`.
pub fn create_components_list(
    backend: &dyn OmxCoreBackend,
    role: Option<&str>,
) -> Vec<String> {
    create_components_list_with_mappings(backend, role, &[])
}

/// Enumerates OpenMAX IL components matching `role`, consulting `role_mappings`
/// before querying `pf_get_roles_of_component`, capped at
/// [`MAX_COMPONENTS_LIST_SIZE`].
pub fn create_components_list_with_mappings(
    backend: &dyn OmxCoreBackend,
    role: Option<&str>,
    role_mappings: &[OmxRoleMapping<'_>],
) -> Vec<String> {
    let Some(target_role) = role else {
        return Vec::new();
    };

    let mut components = Vec::new();
    for index in 0..u32::MAX {
        let Ok(name) = backend.pf_component_enum(index) else {
            break;
        };

        let mapped_match = role_mappings
            .iter()
            .any(|m| m.role == target_role && m.component_name == name);

        let matches = if mapped_match {
            true
        } else {
            match backend.pf_get_roles_of_component(&name) {
                Ok(roles) => roles.iter().any(|r| r == target_role),
                Err(_) => false,
            }
        };

        if !matches {
            continue;
        }

        if components.len() >= MAX_COMPONENTS_LIST_SIZE {
            continue;
        }

        components.push(name);
    }

    components
}

/// Fixed-size buffer variant of [`create_components_list`] matching the exact C
/// array layout `char ppsz_components[MAX_COMPONENTS_LIST_SIZE][OMX_MAX_STRINGNAME_SIZE]`.
///
/// Each matched component name is copied into its `OMX_MAX_STRINGNAME_SIZE`
/// slot, truncated to at most `OMX_MAX_STRINGNAME_SIZE - 1` bytes on a UTF-8
/// character boundary, and NUL-terminated. Returns the number of populated
/// entries (`<= MAX_COMPONENTS_LIST_SIZE`).
pub fn create_components_list_fixed(
    backend: &dyn OmxCoreBackend,
    role: Option<&str>,
    out_components: &mut [[u8; OMX_MAX_STRINGNAME_SIZE]; MAX_COMPONENTS_LIST_SIZE],
) -> usize {
    for slot in out_components.iter_mut() {
        slot.fill(0);
    }

    let matched = create_components_list(backend, role);
    let count = matched.len().min(MAX_COMPONENTS_LIST_SIZE);

    for (dst, src) in out_components[..count].iter_mut().zip(matched.iter()) {
        let max_len = OMX_MAX_STRINGNAME_SIZE - 1;
        let bytes = src.as_bytes();
        let copy_len = if bytes.len() <= max_len {
            bytes.len()
        } else {
            let mut end = max_len;
            while end > 0 && !src.is_char_boundary(end) {
                end -= 1;
            }
            end
        };
        dst[..copy_len].copy_from_slice(&bytes[..copy_len]);
        dst[copy_len] = 0;
    }

    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct MockOmxBackend {
        init_calls: AtomicUsize,
        deinit_calls: AtomicUsize,
        fail_init: bool,
        components: Vec<(String, Vec<String>)>,
    }

    impl MockOmxBackend {
        fn new(components: Vec<(String, Vec<String>)>) -> Self {
            Self {
                init_calls: AtomicUsize::new(0),
                deinit_calls: AtomicUsize::new(0),
                fail_init: false,
                components,
            }
        }
    }

    impl OmxCoreBackend for MockOmxBackend {
        fn pf_init(&self) -> OmxError {
            self.init_calls.fetch_add(1, Ordering::SeqCst);
            if self.fail_init {
                OmxError::InsufficientResources
            } else {
                OmxError::None
            }
        }

        fn pf_deinit(&self) -> OmxError {
            self.deinit_calls.fetch_add(1, Ordering::SeqCst);
            OmxError::None
        }

        fn pf_get_handle(
            &self,
            component_name: &str,
            _app_data: usize,
            _callbacks: Option<&dyn OmxCallbackHandler>,
        ) -> Result<OmxHandle, OmxError> {
            self.components
                .iter()
                .position(|(name, _)| name == component_name)
                .map(|idx| OmxHandle(idx + 1))
                .ok_or(OmxError::ComponentNotFound)
        }

        fn pf_free_handle(&self, handle: OmxHandle) -> OmxError {
            if handle.0 >= 1 && handle.0 <= self.components.len() {
                OmxError::None
            } else {
                OmxError::BadParameter
            }
        }

        fn pf_component_enum(&self, index: OmxU32) -> Result<String, OmxError> {
            self.components
                .get(index as usize)
                .map(|(name, _)| name.clone())
                .ok_or(OmxError::NoMore)
        }

        fn pf_get_roles_of_component(&self, component_name: &str) -> Result<Vec<String>, OmxError> {
            self.components
                .iter()
                .find(|(name, _)| name == component_name)
                .map(|(_, roles)| roles.clone())
                .ok_or(OmxError::ComponentNotFound)
        }
    }

    #[test]
    fn constants_and_error_roundtrip() {
        assert_eq!(MAX_COMPONENTS_LIST_SIZE, 32);
        assert_eq!(OMX_MAX_STRINGNAME_SIZE, 128);

        assert_eq!(OmxError::from_raw(0), OmxError::None);
        assert!(OmxError::None.into_vlc_result().is_ok());

        let err = OmxError::from_raw(0x8000_1003);
        assert_eq!(err, OmxError::ComponentNotFound);
        assert_eq!(err.to_raw(), 0x8000_1003);
        assert!(matches!(err.to_vlc_error(), VlcError::NotFound(_)));
    }

    #[test]
    fn core_refcounting_init_and_deinit() {
        let core = OmxCore::new(MockOmxBackend::new(Vec::new()));
        assert_eq!(core.refcount(), 0);

        core.init_omx_core().unwrap();
        core.init_omx_core().unwrap();
        assert_eq!(core.refcount(), 2);
        assert_eq!(core.backend().init_calls.load(Ordering::SeqCst), 1);

        core.deinit_omx_core().unwrap();
        assert_eq!(core.refcount(), 1);
        assert_eq!(core.backend().deinit_calls.load(Ordering::SeqCst), 0);

        core.deinit_omx_core().unwrap();
        assert_eq!(core.refcount(), 0);
        assert_eq!(core.backend().deinit_calls.load(Ordering::SeqCst), 1);

        let mut failing_backend = MockOmxBackend::new(Vec::new());
        failing_backend.fail_init = true;
        let failing_core = OmxCore::new(failing_backend);
        assert_eq!(failing_core.init_omx_core(), Err(VlcError::NoMem));
        assert_eq!(failing_core.refcount(), 0);
    }

    #[test]
    fn create_components_list_filters_caps_and_truncates_fixed_buffer() {
        let mut items = Vec::new();
        for i in 0..40 {
            let name = if i == 0 {
                "x".repeat(200)
            } else {
                format!("OMX.test.avc.{i}")
            };
            items.push((name, vec!["video_decoder.avc".to_string()]));
        }
        items.push((
            "OMX.test.aac.0".to_string(),
            vec!["audio_decoder.aac".to_string()],
        ));

        let backend = MockOmxBackend::new(items);
        assert!(create_components_list(&backend, None).is_empty());

        let avc = create_components_list(&backend, Some("video_decoder.avc"));
        assert_eq!(avc.len(), MAX_COMPONENTS_LIST_SIZE);

        let mut fixed = [[0u8; OMX_MAX_STRINGNAME_SIZE]; MAX_COMPONENTS_LIST_SIZE];
        let count = create_components_list_fixed(&backend, Some("video_decoder.avc"), &mut fixed);
        assert_eq!(count, MAX_COMPONENTS_LIST_SIZE);
        assert_eq!(fixed[0][OMX_MAX_STRINGNAME_SIZE - 1], 0);
        assert!(fixed[0][..OMX_MAX_STRINGNAME_SIZE - 1].iter().all(|&b| b == b'x'));
    }

    #[test]
    fn role_mappings_and_handles_work() {
        let backend = MockOmxBackend::new(vec![(
            "OMX.broadcom.video_decode".to_string(),
            Vec::new(),
        )]);
        let mappings = [OmxRoleMapping {
            role: "video_decoder.avc",
            component_name: "OMX.broadcom.video_decode",
        }];

        let found =
            create_components_list_with_mappings(&backend, Some("video_decoder.avc"), &mappings);
        assert_eq!(found, vec!["OMX.broadcom.video_decode"]);

        let handle = backend
            .pf_get_handle("OMX.broadcom.video_decode", 0, None)
            .unwrap();
        assert_eq!(backend.pf_free_handle(handle), OmxError::None);
        assert_eq!(
            backend.pf_get_handle("OMX.missing", 0, None),
            Err(OmxError::ComponentNotFound)
        );
    }
}
