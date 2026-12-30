//! Pure-Rust port of `videolan/vlc` `modules/hw/amf/amf_helper.h`.
//!
//! AMD Advanced Media Framework (AMF) context and surface-format helper
//! definitions for hardware video acceleration.
//!
//! Upstream provenance:
//! - File: `modules/hw/amf/amf_helper.h`
//! - License: `LGPL-2.1-or-later`
//! - Copyright © 2024 VideoLabs, VLC authors and VideoLAN
//! - Author: Steve Lhomme <robux4@videolabs.io>

use std::any::Any;
use std::fmt;

use crate::prelude::*;

/// Unsigned 64-bit integer type matching AMF's `amf_uint64`.
pub type AmfUint64 = u64;

/// AMF surface pixel formats mapped by [`dxgi_to_amf`] (`AMF_SURFACE_FORMAT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AmfSurfaceFormat {
    /// Unknown or unsupported AMF surface format (`AMF_SURFACE_UNKNOWN`).
    #[default]
    Unknown,
    /// 8-bit 4:2:0 semi-planar YUV (`AMF_SURFACE_NV12`).
    Nv12,
    /// 10-bit 4:2:0 semi-planar YUV (`AMF_SURFACE_P010`).
    P010,
    /// 16-bit 4:2:0 semi-planar YUV (`AMF_SURFACE_P016`).
    P016,
    /// 8-bit per channel BGRA (`AMF_SURFACE_BGRA`).
    Bgra,
    /// 8-bit per channel RGBA (`AMF_SURFACE_RGBA`).
    Rgba,
    /// 10-bit RGB + 2-bit alpha (`AMF_SURFACE_R10G10B10A2`).
    R10G10B10A2,
}

pub const AMF_SURFACE_UNKNOWN: AmfSurfaceFormat = AmfSurfaceFormat::Unknown;
pub const AMF_SURFACE_NV12: AmfSurfaceFormat = AmfSurfaceFormat::Nv12;
pub const AMF_SURFACE_P010: AmfSurfaceFormat = AmfSurfaceFormat::P010;
pub const AMF_SURFACE_P016: AmfSurfaceFormat = AmfSurfaceFormat::P016;
pub const AMF_SURFACE_BGRA: AmfSurfaceFormat = AmfSurfaceFormat::Bgra;
pub const AMF_SURFACE_RGBA: AmfSurfaceFormat = AmfSurfaceFormat::Rgba;
pub const AMF_SURFACE_R10G10B10A2: AmfSurfaceFormat = AmfSurfaceFormat::R10G10B10A2;

/// Direct3D / DXGI surface pixel formats (`DXGI_FORMAT`) accepted by [`dxgi_to_amf`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DxgiFormat {
    /// `DXGI_FORMAT_UNKNOWN` (0).
    #[default]
    Unknown,
    /// `DXGI_FORMAT_NV12` (103).
    Nv12,
    /// `DXGI_FORMAT_P010` (104).
    P010,
    /// `DXGI_FORMAT_P016` (105).
    P016,
    /// `DXGI_FORMAT_B8G8R8A8_UNORM` (87).
    B8G8R8A8Unorm,
    /// `DXGI_FORMAT_R8G8B8A8_UNORM` (28).
    R8G8B8A8Unorm,
    /// `DXGI_FORMAT_R10G10B10A2_UNORM` (24).
    R10G10B10A2Unorm,
    /// Any other raw `DXGI_FORMAT` value.
    Other(u32),
}

pub const DXGI_FORMAT_UNKNOWN: DxgiFormat = DxgiFormat::Unknown;
pub const DXGI_FORMAT_NV12: DxgiFormat = DxgiFormat::Nv12;
pub const DXGI_FORMAT_P010: DxgiFormat = DxgiFormat::P010;
pub const DXGI_FORMAT_P016: DxgiFormat = DxgiFormat::P016;
pub const DXGI_FORMAT_B8G8R8A8_UNORM: DxgiFormat = DxgiFormat::B8G8R8A8Unorm;
pub const DXGI_FORMAT_R8G8B8A8_UNORM: DxgiFormat = DxgiFormat::R8G8B8A8Unorm;
pub const DXGI_FORMAT_R10G10B10A2_UNORM: DxgiFormat = DxgiFormat::R10G10B10A2Unorm;

impl DxgiFormat {
    /// Converts a raw Win32 `DXGI_FORMAT` integer discriminant into [`DxgiFormat`].
    pub const fn from_raw(raw: u32) -> Self {
        match raw {
            0 => Self::Unknown,
            24 => Self::R10G10B10A2Unorm,
            28 => Self::R8G8B8A8Unorm,
            87 => Self::B8G8R8A8Unorm,
            103 => Self::Nv12,
            104 => Self::P010,
            105 => Self::P016,
            other => Self::Other(other),
        }
    }

    /// Returns the raw Win32 `DXGI_FORMAT` integer discriminant.
    pub const fn to_raw(self) -> u32 {
        match self {
            Self::Unknown => 0,
            Self::R10G10B10A2Unorm => 24,
            Self::R8G8B8A8Unorm => 28,
            Self::B8G8R8A8Unorm => 87,
            Self::Nv12 => 103,
            Self::P010 => 104,
            Self::P016 => 105,
            Self::Other(other) => other,
        }
    }
}

/// Maps a [`DxgiFormat`] to its corresponding [`AmfSurfaceFormat`] (`DXGIToAMF`).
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

/// C-name alias for [`dxgi_to_amf`] (`DXGIToAMF`).
#[allow(non_snake_case)]
pub const fn DXGIToAMF(fmt: DxgiFormat) -> AmfSurfaceFormat {
    dxgi_to_amf(fmt)
}

/// Safe abstraction over an AMF `AMFContext` instance.
pub trait AmfContextHandle: fmt::Debug {
    /// Terminates the underlying AMF context (`Context->Terminate()`).
    fn terminate(&mut self) -> VlcResult<()>;

    /// Reports whether [`AmfContextHandle::terminate`] has completed.
    fn is_terminated(&self) -> bool;
}

/// Safe abstraction over an AMF `AMFFactory` instance.
pub trait AmfFactoryHandle: fmt::Debug {
    /// Creates an [`AmfContextHandle`] (`pFactory->CreateContext()`).
    fn create_context(&mut self) -> VlcResult<Box<dyn AmfContextHandle>>;
}

/// Safe abstraction over the dynamically loaded AMF runtime library.
pub trait AmfRuntimeLoader {
    /// Queries the installed AMF runtime version (`AMFQueryVersion`).
    fn query_version(&self) -> VlcResult<AmfUint64>;

    /// Initializes the AMF factory for `requested_version` (`AMFInit`).
    fn init_factory(&mut self, requested_version: AmfUint64) -> VlcResult<Box<dyn AmfFactoryHandle>>;
}

/// Pure-Rust representation of `struct vlc_amf_context`.
#[derive(Debug, Default)]
pub struct VlcAmfContext {
    /// Active AMF factory handle (`pFactory`).
    pub p_factory: Option<Box<dyn AmfFactoryHandle>>,
    /// Active AMF context handle (`Context`).
    pub context: Option<Box<dyn AmfContextHandle>>,
    /// Queried AMF runtime version (`Version`).
    pub version: AmfUint64,
    /// Opaque runtime/library ownership state (`Private`).
    pub private: Option<Box<dyn Any>>,
}

impl VlcAmfContext {
    /// Creates an empty, uninitialized [`VlcAmfContext`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` when both `p_factory` and `context` are populated.
    pub fn is_initialized(&self) -> bool {
        self.p_factory.is_some() && self.context.is_some()
    }

    /// Initializes this context using a provided [`AmfRuntimeLoader`] implementation.
    pub fn create_with<L: AmfRuntimeLoader + 'static>(
        &mut self,
        loader: L,
        requested_version: AmfUint64,
    ) -> VlcResult<()> {
        vlc_amf_create_context_with(self, loader, requested_version)
    }

    /// Terminates and releases all AMF handles held by this context.
    pub fn release(&mut self) {
        vlc_amf_release_context(self);
    }
}

impl Drop for VlcAmfContext {
    fn drop(&mut self) {
        if self.context.is_some() || self.p_factory.is_some() || self.private.is_some() {
            vlc_amf_release_context(self);
        }
    }
}

/// Initializes a [`VlcAmfContext`] using an explicit [`AmfRuntimeLoader`].
///
/// Mirrors the initialization sequence of `vlc_AMFCreateContext`:
/// queries the runtime version, initializes the factory, creates the context,
/// and rolls back all state if any step fails.
pub fn vlc_amf_create_context_with<L: AmfRuntimeLoader + 'static>(
    ctx: &mut VlcAmfContext,
    mut loader: L,
    requested_version: AmfUint64,
) -> VlcResult<()> {
    vlc_amf_release_context(ctx);

    let version = match loader.query_version() {
        Ok(v) => v,
        Err(err) => {
            ctx.version = 0;
            return Err(err);
        }
    };
    ctx.version = version;

    let mut factory = match loader.init_factory(requested_version) {
        Ok(f) => f,
        Err(err) => {
            ctx.version = 0;
            return Err(err);
        }
    };

    let context = match factory.create_context() {
        Ok(c) => c,
        Err(err) => {
            ctx.version = 0;
            return Err(err);
        }
    };

    ctx.p_factory = Some(factory);
    ctx.context = Some(context);
    ctx.private = Some(Box::new(loader));
    Ok(())
}

/// Creates an AMF context (`vlc_AMFCreateContext`).
///
/// In pure-Rust mode without a native AMF DLL backend, this clears `ctx` and
/// returns [`VlcError::Unsupported`] (matching upstream `VLC_ENOTSUP`).
pub fn vlc_amf_create_context(ctx: &mut VlcAmfContext) -> VlcResult<()> {
    vlc_amf_release_context(ctx);
    Err(VlcError::Unsupported(
        "AMF runtime library loading requires a native backend or AmfRuntimeLoader".to_string(),
    ))
}

/// C-name alias for [`vlc_amf_create_context`] (`vlc_AMFCreateContext`).
#[allow(non_snake_case)]
pub fn vlc_AMFCreateContext(ctx: &mut VlcAmfContext) -> VlcResult<()> {
    vlc_amf_create_context(ctx)
}

/// Releases an AMF context (`vlc_AMFReleaseContext`).
///
/// Terminates and drops `context`, drops `p_factory` and `private`, and resets `version`.
pub fn vlc_amf_release_context(ctx: &mut VlcAmfContext) {
    if let Some(mut context) = ctx.context.take() {
        let _ = context.terminate();
    }
    ctx.p_factory = None;
    ctx.private = None;
    ctx.version = 0;
}

/// C-name alias for [`vlc_amf_release_context`] (`vlc_AMFReleaseContext`).
#[allow(non_snake_case)]
pub fn vlc_AMFReleaseContext(ctx: &mut VlcAmfContext) {
    vlc_amf_release_context(ctx);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    #[derive(Debug)]
    struct MockContext {
        terminated: Rc<Cell<bool>>,
    }

    impl AmfContextHandle for MockContext {
        fn terminate(&mut self) -> VlcResult<()> {
            self.terminated.set(true);
            Ok(())
        }

        fn is_terminated(&self) -> bool {
            self.terminated.get()
        }
    }

    #[derive(Debug)]
    struct MockFactory {
        fail_create_context: bool,
        terminated: Rc<Cell<bool>>,
    }

    impl AmfFactoryHandle for MockFactory {
        fn create_context(&mut self) -> VlcResult<Box<dyn AmfContextHandle>> {
            if self.fail_create_context {
                return Err(VlcError::Unsupported("CreateContext failed".to_string()));
            }
            Ok(Box::new(MockContext {
                terminated: Rc::clone(&self.terminated),
            }))
        }
    }

    struct MockLoader {
        version: VlcResult<AmfUint64>,
        fail_init: bool,
        fail_create_context: bool,
        terminated: Rc<Cell<bool>>,
    }

    impl AmfRuntimeLoader for MockLoader {
        fn query_version(&self) -> VlcResult<AmfUint64> {
            self.version.clone()
        }

        fn init_factory(
            &mut self,
            _requested_version: AmfUint64,
        ) -> VlcResult<Box<dyn AmfFactoryHandle>> {
            if self.fail_init {
                return Err(VlcError::Unsupported("AMFInit failed".to_string()));
            }
            Ok(Box::new(MockFactory {
                fail_create_context: self.fail_create_context,
                terminated: Rc::clone(&self.terminated),
            }))
        }
    }

    #[test]
    fn dxgi_to_amf_maps_supported_and_unknown_formats() {
        assert_eq!(dxgi_to_amf(DXGI_FORMAT_NV12), AMF_SURFACE_NV12);
        assert_eq!(dxgi_to_amf(DXGI_FORMAT_P010), AMF_SURFACE_P010);
        assert_eq!(dxgi_to_amf(DXGI_FORMAT_P016), AMF_SURFACE_P016);
        assert_eq!(dxgi_to_amf(DXGI_FORMAT_B8G8R8A8_UNORM), AMF_SURFACE_BGRA);
        assert_eq!(dxgi_to_amf(DXGI_FORMAT_R8G8B8A8_UNORM), AMF_SURFACE_RGBA);
        assert_eq!(
            DXGIToAMF(DXGI_FORMAT_R10G10B10A2_UNORM),
            AMF_SURFACE_R10G10B10A2
        );
        assert_eq!(dxgi_to_amf(DXGI_FORMAT_UNKNOWN), AMF_SURFACE_UNKNOWN);
        assert_eq!(dxgi_to_amf(DxgiFormat::Other(999)), AMF_SURFACE_UNKNOWN);

        assert_eq!(DxgiFormat::from_raw(103), DxgiFormat::Nv12);
        assert_eq!(DxgiFormat::Nv12.to_raw(), 103);
        assert_eq!(DxgiFormat::from_raw(999).to_raw(), 999);
    }

    #[test]
    fn create_context_without_loader_returns_unsupported() {
        let mut ctx = VlcAmfContext::new();
        let res = vlc_AMFCreateContext(&mut ctx);
        assert!(matches!(res, Err(VlcError::Unsupported(_))));
        assert!(!ctx.is_initialized());
        assert_eq!(ctx.version, 0);
    }

    #[test]
    fn create_and_release_context_lifecycle() {
        let terminated = Rc::new(Cell::new(false));
        let loader = MockLoader {
            version: Ok(0x0001_0004_0021_0000),
            fail_init: false,
            fail_create_context: false,
            terminated: Rc::clone(&terminated),
        };

        let mut ctx = VlcAmfContext::new();
        vlc_amf_create_context_with(&mut ctx, loader, 0x0001_0004_0021_0000)
            .expect("mock AMF context creation should succeed");

        assert!(ctx.is_initialized());
        assert_eq!(ctx.version, 0x0001_0004_0021_0000);
        assert!(ctx.private.is_some());
        assert!(!terminated.get());

        vlc_AMFReleaseContext(&mut ctx);
        assert!(terminated.get());
        assert!(!ctx.is_initialized());
        assert!(ctx.p_factory.is_none());
        assert!(ctx.context.is_none());
        assert!(ctx.private.is_none());
        assert_eq!(ctx.version, 0);
    }

    #[test]
    fn create_context_failure_leaves_clean_state() {
        let terminated = Rc::new(Cell::new(false));
        let loader = MockLoader {
            version: Ok(42),
            fail_init: false,
            fail_create_context: true,
            terminated,
        };

        let mut ctx = VlcAmfContext::new();
        let res = ctx.create_with(loader, 42);
        assert!(matches!(res, Err(VlcError::Unsupported(_))));
        assert!(!ctx.is_initialized());
        assert!(ctx.p_factory.is_none());
        assert!(ctx.context.is_none());
        assert!(ctx.private.is_none());
        assert_eq!(ctx.version, 0);
    }
}
