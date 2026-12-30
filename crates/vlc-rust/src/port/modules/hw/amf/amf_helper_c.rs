//! Pure-Rust port of `videolan/vlc` `modules/hw/amf/amf_helper.c`.
//!
//! Upstream provenance:
//! - File: `modules/hw/amf/amf_helper.c` (with interface types from `amf_helper.h`)
//! - License: SPDX-License-Identifier: LGPL-2.1-or-later
//! - Copyright © 2024 VideoLabs, VLC authors and VideoLAN
//! - Authors: Steve Lhomme <robux4@videolabs.io>
//!
//! Provides AMD Advanced Media Framework (AMF) context lifecycle helpers
//! (`vlc_AMFCreateContext`, `vlc_AMFReleaseContext`) and supporting AMF/DXGI
//! definitions in 100% safe pure Rust.

use std::fmt;

use crate::prelude::*;

/// AMF runtime DLL name on 32-bit Windows (`AMF_DLL_NAMEA`).
pub const AMF_DLL_NAMEA_32: &str = "amfrt32.dll";

/// AMF runtime DLL name on 64-bit Windows (`AMF_DLL_NAMEA`).
pub const AMF_DLL_NAMEA_64: &str = "amfrt64.dll";

/// Target-appropriate AMF runtime DLL name (`AMF_DLL_NAMEA`).
#[cfg(target_pointer_width = "64")]
pub const AMF_DLL_NAMEA: &str = AMF_DLL_NAMEA_64;

/// Target-appropriate AMF runtime DLL name (`AMF_DLL_NAMEA`).
#[cfg(not(target_pointer_width = "64"))]
pub const AMF_DLL_NAMEA: &str = AMF_DLL_NAMEA_32;

/// Exported AMF version query entry-point symbol (`AMF_QUERY_VERSION_FUNCTION_NAME`).
pub const AMF_QUERY_VERSION_FUNCTION_NAME: &str = "AMFQueryVersion";

/// Exported AMF factory initialization entry-point symbol (`AMF_INIT_FUNCTION_NAME`).
pub const AMF_INIT_FUNCTION_NAME: &str = "AMFInit";

/// Win32 `LoadLibraryExA` flag restricting DLL lookup to `System32`.
pub const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x0000_0800;

/// Packs a 4-part AMF version into `amf_uint64` (`AMF_MAKE_FULL_VERSION`).
pub const fn amf_make_full_version(major: u16, minor: u16, release: u16, build_num: u16) -> u64 {
    ((major as u64) << 48)
        | ((minor as u64) << 32)
        | ((release as u64) << 16)
        | (build_num as u64)
}

/// AMF SDK version components matching `AMF_VERSION_*` and `AMF_FULL_VERSION`.
pub const AMF_VERSION_MAJOR: u16 = 1;
pub const AMF_VERSION_MINOR: u16 = 4;
pub const AMF_VERSION_RELEASE: u16 = 33;
pub const AMF_VERSION_BUILD_NUM: u16 = 0;

/// Packed 64-bit AMF SDK version passed to `AMFInit` (`AMF_FULL_VERSION`).
pub const AMF_FULL_VERSION: u64 = amf_make_full_version(
    AMF_VERSION_MAJOR,
    AMF_VERSION_MINOR,
    AMF_VERSION_RELEASE,
    AMF_VERSION_BUILD_NUM,
);

/// AMF status codes (`AMF_RESULT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AmfResult {
    Ok,
    Fail,
    Unexpected,
    AccessDenied,
    InvalidArg,
    OutOfRange,
    OutOfMemory,
    InvalidPointer,
    NoInterface,
    NotImplemented,
    NotSupported,
    NotFound,
    AlreadyInitialized,
    NotInitialized,
    Unknown(i32),
}

impl AmfResult {
    /// Returns `true` when the AMF call succeeded (`AMF_OK`).
    pub const fn is_ok(self) -> bool {
        matches!(self, Self::Ok)
    }

    /// Converts to the raw numeric `AMF_RESULT` value.
    pub const fn as_i32(self) -> i32 {
        match self {
            Self::Ok => 0,
            Self::Fail => 1,
            Self::Unexpected => 2,
            Self::AccessDenied => 3,
            Self::InvalidArg => 4,
            Self::OutOfRange => 5,
            Self::OutOfMemory => 6,
            Self::InvalidPointer => 7,
            Self::NoInterface => 8,
            Self::NotImplemented => 9,
            Self::NotSupported => 10,
            Self::NotFound => 11,
            Self::AlreadyInitialized => 12,
            Self::NotInitialized => 13,
            Self::Unknown(code) => code,
        }
    }

    /// Constructs an `AmfResult` from a raw numeric `AMF_RESULT` value.
    pub const fn from_i32(code: i32) -> Self {
        match code {
            0 => Self::Ok,
            1 => Self::Fail,
            2 => Self::Unexpected,
            3 => Self::AccessDenied,
            4 => Self::InvalidArg,
            5 => Self::OutOfRange,
            6 => Self::OutOfMemory,
            7 => Self::InvalidPointer,
            8 => Self::NoInterface,
            9 => Self::NotImplemented,
            10 => Self::NotSupported,
            11 => Self::NotFound,
            12 => Self::AlreadyInitialized,
            13 => Self::NotInitialized,
            other => Self::Unknown(other),
        }
    }
}

impl fmt::Display for AmfResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "AMF_RESULT({})", self.as_i32())
    }
}

/// AMF surface pixel formats (`AMF_SURFACE_FORMAT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AmfSurfaceFormat {
    #[default]
    Unknown,
    Nv12,
    Yv12,
    Bgra,
    Argb,
    Rgba,
    Gray8,
    Yuv420p,
    U8V8,
    Yuy2,
    P010,
    RgbaF16,
    R10G10B10A2,
    Uyvy,
    P016,
}

/// Subset of DXGI pixel formats mapped by `DXGIToAMF` in `amf_helper.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DxgiFormat {
    Unknown,
    R10G10B10A2Unorm,
    R8G8B8A8Unorm,
    B8G8R8A8Unorm,
    Nv12,
    P010,
    P016,
    Other(u32),
}

/// Maps a DXGI format to the corresponding `AMF_SURFACE_FORMAT` (`DXGIToAMF`).
pub const fn dxgi_to_amf(fmt: DxgiFormat) -> AmfSurfaceFormat {
    match fmt {
        DxgiFormat::Nv12 => AmfSurfaceFormat::Nv12,
        DxgiFormat::P010 => AmfSurfaceFormat::P010,
        DxgiFormat::P016 => AmfSurfaceFormat::P016,
        DxgiFormat::B8G8R8A8Unorm => AmfSurfaceFormat::Bgra,
        DxgiFormat::R8G8B8A8Unorm => AmfSurfaceFormat::Rgba,
        DxgiFormat::R10G10B10A2Unorm => AmfSurfaceFormat::R10G10B10A2,
        DxgiFormat::Unknown | DxgiFormat::Other(_) => AmfSurfaceFormat::Unknown,
    }
}

/// Trait abstracting an `AMFContext` instance (`Context->pVtbl->Terminate` / `Release`).
pub trait AmfContext: Send {
    /// Terminates the AMF context (`AMFContext::Terminate`).
    fn terminate(&mut self) -> AmfResult;

    /// Releases a reference on the AMF context (`AMFContext::Release`).
    fn release(&mut self) -> u32;
}

/// Trait abstracting an `AMFFactory` instance (`pFactory->pVtbl->CreateContext`).
pub trait AmfFactory: Send {
    /// Creates a new `AmfContext` (`AMFFactory::CreateContext`).
    fn create_context(&mut self) -> Result<Box<dyn AmfContext>, AmfResult>;
}

/// Trait abstracting an opened AMF runtime library handle (`HMODULE` / `Private`).
pub trait AmfLibraryHandle: Send {
    /// Queries the runtime AMF version (`AMFQueryVersion`).
    fn query_version(&self) -> Result<u64, AmfResult>;

    /// Initializes the AMF factory for the requested SDK version (`AMFInit`).
    fn init(&self, version: u64) -> Result<Box<dyn AmfFactory>, AmfResult>;

    /// Releases the loaded library handle (`FreeLibrary`).
    fn free(self: Box<Self>);
}

/// Platform loader abstraction for opening the AMF runtime DLL.
pub trait AmfRuntimeLoader {
    /// Returns `true` when desktop dynamic AMF library loading is supported on this host/partition.
    fn is_supported_platform(&self) -> bool;

    /// Loads `dll_name` (equivalent to `LoadLibraryExA(dll_name, NULL, LOAD_LIBRARY_SEARCH_SYSTEM32)`).
    fn load_library(
        &self,
        dll_name: &str,
        search_system32: bool,
    ) -> Result<Box<dyn AmfLibraryHandle>, AmfResult>;
}

/// Default pure-Rust runtime loader without native FFI bindings.
#[derive(Debug, Default, Copy, Clone)]
pub struct SystemAmfLoader;

impl AmfRuntimeLoader for SystemAmfLoader {
    fn is_supported_platform(&self) -> bool {
        cfg!(target_os = "windows")
    }

    fn load_library(
        &self,
        _dll_name: &str,
        _search_system32: bool,
    ) -> Result<Box<dyn AmfLibraryHandle>, AmfResult> {
        // Pure-Rust mode has no unsafe DLL FFI loader; callers with native runtime
        // bindings supply a custom `AmfRuntimeLoader` via `vlc_amf_create_context_with`.
        Err(AmfResult::NotSupported)
    }
}

/// Mirrors `struct vlc_amf_context` from `amf_helper.h` / `amf_helper.c`.
#[derive(Default)]
pub struct VlcAmfContext {
    pub p_factory: Option<Box<dyn AmfFactory>>,
    pub context: Option<Box<dyn AmfContext>>,
    pub version: u64,
    pub private: Option<Box<dyn AmfLibraryHandle>>,
}

impl fmt::Debug for VlcAmfContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcAmfContext")
            .field("has_factory", &self.p_factory.is_some())
            .field("has_context", &self.context.is_some())
            .field("version", &format_args!("0x{:016x}", self.version))
            .field("has_private", &self.private.is_some())
            .finish()
    }
}

impl VlcAmfContext {
    /// Creates an uninitialized `VlcAmfContext`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` if a live `AmfContext`, `AmfFactory`, and library handle are held.
    pub fn is_initialized(&self) -> bool {
        self.p_factory.is_some() && self.context.is_some() && self.private.is_some()
    }
}

impl Drop for VlcAmfContext {
    fn drop(&mut self) {
        if self.context.is_some() || self.p_factory.is_some() || self.private.is_some() {
            vlc_amf_release_context(self);
        }
    }
}

/// Port of `vlc_AMFCreateContext` using the default `SystemAmfLoader`.
pub fn vlc_amf_create_context(c: &mut VlcAmfContext) -> VlcResult<()> {
    vlc_amf_create_context_with(&SystemAmfLoader, c)
}

/// Port of `vlc_AMFCreateContext(struct vlc_amf_context *c)` using an explicit runtime loader.
///
/// Mirrors the exact initialization sequence and cleanup path in `amf_helper.c`:
/// 1. Verify desktop Windows support (returns `VlcError::Unsupported` otherwise).
/// 2. Load `AMF_DLL_NAMEA` with `LOAD_LIBRARY_SEARCH_SYSTEM32`.
/// 3. Reset `c.version = 0` and invoke `AMFQueryVersion`.
/// 4. Reset `c.p_factory = None` / `c.context = None` and invoke `AMFInit(AMF_FULL_VERSION)`.
/// 5. Create the context via `pFactory->CreateContext`.
/// 6. Store `Private = hLib`; on any error after step 2, call `FreeLibrary(hLib)` and return
///    `VlcError::Unsupported` (`VLC_ENOTSUP`).
pub fn vlc_amf_create_context_with(
    loader: &dyn AmfRuntimeLoader,
    c: &mut VlcAmfContext,
) -> VlcResult<()> {
    if !loader.is_supported_platform() {
        return Err(VlcError::Unsupported(
            "AMF dynamic library loading is only supported on desktop Windows".to_string(),
        ));
    }

    let h_lib = loader
        .load_library(AMF_DLL_NAMEA, true)
        .map_err(|res| VlcError::Unsupported(format!("failed to load {AMF_DLL_NAMEA}: {res}")))?;

    c.version = 0;

    let version = match h_lib.query_version() {
        Ok(ver) => ver,
        Err(res) => {
            h_lib.free();
            return Err(VlcError::Unsupported(format!(
                "{AMF_QUERY_VERSION_FUNCTION_NAME} failed: {res}"
            )));
        }
    };
    c.version = version;

    c.p_factory = None;
    c.context = None;

    let mut factory = match h_lib.init(AMF_FULL_VERSION) {
        Ok(factory) => factory,
        Err(res) => {
            h_lib.free();
            return Err(VlcError::Unsupported(format!(
                "{AMF_INIT_FUNCTION_NAME} failed: {res}"
            )));
        }
    };

    let context = match factory.create_context() {
        Ok(ctx) => ctx,
        Err(res) => {
            drop(factory);
            h_lib.free();
            return Err(VlcError::Unsupported(format!(
                "AMFFactory::CreateContext failed: {res}"
            )));
        }
    };

    c.p_factory = Some(factory);
    c.context = Some(context);
    c.private = Some(h_lib);
    Ok(())
}

/// Port of `vlc_AMFReleaseContext(struct vlc_amf_context *c)`.
///
/// Calls `Context->Terminate()`, `Context->Release()`, and frees `Private` (`FreeLibrary`).
pub fn vlc_amf_release_context(c: &mut VlcAmfContext) {
    if let Some(mut ctx) = c.context.take() {
        let _ = ctx.terminate();
        let _ = ctx.release();
    }
    c.p_factory = None;
    if let Some(lib) = c.private.take() {
        lib.free();
    }
    c.version = 0;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Debug, Default)]
    struct Trace {
        events: Mutex<Vec<String>>,
    }

    impl Trace {
        fn push(&self, msg: impl Into<String>) {
            self.events.lock().unwrap().push(msg.into());
        }

        fn snapshot(&self) -> Vec<String> {
            self.events.lock().unwrap().clone()
        }
    }

    struct MockContext {
        trace: Arc<Trace>,
    }

    impl AmfContext for MockContext {
        fn terminate(&mut self) -> AmfResult {
            self.trace.push("context.terminate");
            AmfResult::Ok
        }

        fn release(&mut self) -> u32 {
            self.trace.push("context.release");
            0
        }
    }

    struct MockFactory {
        trace: Arc<Trace>,
        fail_create: bool,
    }

    impl AmfFactory for MockFactory {
        fn create_context(&mut self) -> Result<Box<dyn AmfContext>, AmfResult> {
            self.trace.push("factory.create_context");
            if self.fail_create {
                Err(AmfResult::Fail)
            } else {
                Ok(Box::new(MockContext {
                    trace: Arc::clone(&self.trace),
                }))
            }
        }
    }

    struct MockLibrary {
        trace: Arc<Trace>,
        version: Result<u64, AmfResult>,
        fail_init: bool,
        fail_create: bool,
    }

    impl AmfLibraryHandle for MockLibrary {
        fn query_version(&self) -> Result<u64, AmfResult> {
            self.trace.push("lib.query_version");
            self.version
        }

        fn init(&self, version: u64) -> Result<Box<dyn AmfFactory>, AmfResult> {
            self.trace.push(format!("lib.init(0x{version:016x})"));
            if self.fail_init {
                Err(AmfResult::NotSupported)
            } else {
                Ok(Box::new(MockFactory {
                    trace: Arc::clone(&self.trace),
                    fail_create: self.fail_create,
                }))
            }
        }

        fn free(self: Box<Self>) {
            self.trace.push("lib.free");
        }
    }

    struct MockLoader {
        trace: Arc<Trace>,
        supported: bool,
        load_ok: bool,
        query_res: Result<u64, AmfResult>,
        fail_init: bool,
        fail_create: bool,
    }

    impl AmfRuntimeLoader for MockLoader {
        fn is_supported_platform(&self) -> bool {
            self.supported
        }

        fn load_library(
            &self,
            dll_name: &str,
            search_system32: bool,
        ) -> Result<Box<dyn AmfLibraryHandle>, AmfResult> {
            self.trace
                .push(format!("load({dll_name},sys32={search_system32})"));
            if !self.load_ok {
                return Err(AmfResult::NotFound);
            }
            Ok(Box::new(MockLibrary {
                trace: Arc::clone(&self.trace),
                version: self.query_res,
                fail_init: self.fail_init,
                fail_create: self.fail_create,
            }))
        }
    }

    #[test]
    fn create_and_release_context_lifecycle() {
        let trace = Arc::new(Trace::default());
        let expected_ver = amf_make_full_version(1, 4, 33, 2);
        let loader = MockLoader {
            trace: Arc::clone(&trace),
            supported: true,
            load_ok: true,
            query_res: Ok(expected_ver),
            fail_init: false,
            fail_create: false,
        };

        let mut ctx = VlcAmfContext::new();
        vlc_amf_create_context_with(&loader, &mut ctx).expect("AMF context creation should succeed");
        assert!(ctx.is_initialized());
        assert_eq!(ctx.version, expected_ver);

        vlc_amf_release_context(&mut ctx);
        assert!(!ctx.is_initialized());
        assert_eq!(ctx.version, 0);

        let events = trace.snapshot();
        assert_eq!(
            events,
            vec![
                format!("load({AMF_DLL_NAMEA},sys32=true)"),
                "lib.query_version".to_string(),
                format!("lib.init(0x{AMF_FULL_VERSION:016x})"),
                "factory.create_context".to_string(),
                "context.terminate".to_string(),
                "context.release".to_string(),
                "lib.free".to_string(),
            ]
        );
    }

    #[test]
    fn cleanup_frees_library_on_init_or_create_error() {
        for (fail_init, fail_create) in [(true, false), (false, true)] {
            let trace = Arc::new(Trace::default());
            let loader = MockLoader {
                trace: Arc::clone(&trace),
                supported: true,
                load_ok: true,
                query_res: Ok(AMF_FULL_VERSION),
                fail_init,
                fail_create,
            };

            let mut ctx = VlcAmfContext::new();
            let err = vlc_amf_create_context_with(&loader, &mut ctx)
                .expect_err("error must map to VlcError::Unsupported");
            assert!(matches!(err, VlcError::Unsupported(_)));
            assert!(!ctx.is_initialized());
            assert_eq!(trace.snapshot().last().map(String::as_str), Some("lib.free"));
        }
    }

    #[test]
    fn unsupported_platform_skips_library_load() {
        let trace = Arc::new(Trace::default());
        let loader = MockLoader {
            trace: Arc::clone(&trace),
            supported: false,
            load_ok: true,
            query_res: Ok(AMF_FULL_VERSION),
            fail_init: false,
            fail_create: false,
        };

        let mut ctx = VlcAmfContext::new();
        let err = vlc_amf_create_context_with(&loader, &mut ctx).unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
        assert!(trace.snapshot().is_empty());
    }

    #[test]
    fn dxgi_to_amf_and_version_packing() {
        assert_eq!(dxgi_to_amf(DxgiFormat::Nv12), AmfSurfaceFormat::Nv12);
        assert_eq!(dxgi_to_amf(DxgiFormat::P010), AmfSurfaceFormat::P010);
        assert_eq!(dxgi_to_amf(DxgiFormat::P016), AmfSurfaceFormat::P016);
        assert_eq!(
            dxgi_to_amf(DxgiFormat::B8G8R8A8Unorm),
            AmfSurfaceFormat::Bgra
        );
        assert_eq!(
            dxgi_to_amf(DxgiFormat::R8G8B8A8Unorm),
            AmfSurfaceFormat::Rgba
        );
        assert_eq!(
            dxgi_to_amf(DxgiFormat::R10G10B10A2Unorm),
            AmfSurfaceFormat::R10G10B10A2
        );
        assert_eq!(
            dxgi_to_amf(DxgiFormat::Other(99)),
            AmfSurfaceFormat::Unknown
        );
        assert_eq!(AMF_FULL_VERSION, 0x0001_0004_0021_0000);
        assert!(AmfResult::Ok.is_ok());
        assert_eq!(AmfResult::from_i32(11), AmfResult::NotFound);
    }
}
