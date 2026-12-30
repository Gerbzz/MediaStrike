//! Pure-Rust port of `videolan/vlc` `modules/codec/mft_d3d.h`
//! (with D3D device-manager lifecycle semantics matching `modules/codec/mft_d3d.cpp`).
//!
//! Media Foundation Transform audio/video decoder D3D helpers.
//!
//! Upstream provenance:
//! - File: `modules/codec/mft_d3d.h`
//! - License: `LGPL-2.1-or-later` (compatible with `GPL-2.0-or-later`)
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Author: Steve Lhomme <slhomme@videolabs.io>

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

use crate::prelude::*;

/// Upstream C++ header guard constant (`VLC_MFT_D3D_H`).
pub const VLC_MFT_D3D_H: bool = true;

/// Sentinel for an invalid Win32 `HANDLE` (`INVALID_HANDLE_VALUE`).
pub const INVALID_HANDLE_VALUE: isize = -1;

/// `MFT_MESSAGE_TYPE::MFT_MESSAGE_SET_D3D_MANAGER` value from `mftransform.h`.
pub const MFT_MESSAGE_SET_D3D_MANAGER: u32 = 0x0000_0002;

/// Returns `true` when `IGraphicsUnknown` differs from `IUnknown` (Xbox Gaming targets).
pub const fn uses_gaming_xbox_graphics_unknown() -> bool {
    false
}

/// Windows `HRESULT` status code wrapper (`SUCCEEDED(hr)` when `>= 0`, `FAILED(hr)` when `< 0`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct HResult(pub i32);

impl HResult {
    /// Operation completed successfully (`S_OK`).
    pub const S_OK: Self = Self(0);
    /// Operation succeeded with non-default status (`S_FALSE`).
    pub const S_FALSE: Self = Self(1);
    /// Unspecified failure (`E_FAIL`).
    pub const E_FAIL: Self = Self(-2147467259); // 0x80004005
    /// Invalid handle (`E_HANDLE`).
    pub const E_HANDLE: Self = Self(-2147024890); // 0x80070006
    /// Invalid argument (`E_INVALIDARG`).
    pub const E_INVALIDARG: Self = Self(-2147024809); // 0x80070057
    /// Null pointer (`E_POINTER`).
    pub const E_POINTER: Self = Self(-2147467261); // 0x80004003
    /// Not implemented (`E_NOTIMPL`).
    pub const E_NOTIMPL: Self = Self(-2147467263); // 0x80004001
    /// Out of memory (`E_OUTOFMEMORY`).
    pub const E_OUTOFMEMORY: Self = Self(-2147024882); // 0x8007000E
    /// DXGI device removed (`DXGI_ERROR_DEVICE_REMOVED`).
    pub const DXGI_ERROR_DEVICE_REMOVED: Self = Self(-2005270523); // 0x887A0005

    /// Returns `true` when `SUCCEEDED(hr)` (`raw >= 0`).
    pub const fn succeeded(self) -> bool {
        self.0 >= 0
    }

    /// Returns `true` when `FAILED(hr)` (`raw < 0`).
    pub const fn failed(self) -> bool {
        self.0 < 0
    }

    /// Converts this `HRESULT` into a `VlcResult<()>`.
    pub fn to_vlc_result(self) -> VlcResult<()> {
        if self.succeeded() {
            Ok(())
        } else if self == Self::E_OUTOFMEMORY {
            Err(VlcError::NoMem)
        } else if self == Self::E_INVALIDARG || self == Self::E_POINTER {
            Err(VlcError::InvalidArg(format!("HRESULT 0x{:08X}", self.0 as u32)))
        } else if self == Self::E_NOTIMPL {
            Err(VlcError::Unsupported(format!("HRESULT 0x{:08X}", self.0 as u32)))
        } else {
            Err(VlcError::Generic(format!("HRESULT 0x{:08X}", self.0 as u32)))
        }
    }
}

impl Default for HResult {
    fn default() -> Self {
        Self::S_OK
    }
}

impl fmt::Display for HResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "0x{:08X}", self.0 as u32)
    }
}

/// Safe Win32 `HANDLE` representation for an open DXGI device handle.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct D3dHandle(pub isize);

impl D3dHandle {
    /// `INVALID_HANDLE_VALUE`.
    pub const INVALID: Self = Self(INVALID_HANDLE_VALUE);

    /// Returns `true` if this handle is valid (`!= INVALID_HANDLE_VALUE` and `!= 0`).
    pub const fn is_valid(self) -> bool {
        self.0 != INVALID_HANDLE_VALUE && self.0 != 0
    }
}

impl Default for D3dHandle {
    fn default() -> Self {
        Self::INVALID
    }
}

/// Severity levels for `vlc_logger` diagnostics.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcLogLevel {
    Debug,
    Info,
    Warning,
    Error,
}

/// Structured log entry emitted by `VlcLogger`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLogEntry {
    pub level: VlcLogLevel,
    pub message: String,
}

/// Pure-Rust representation of `vlc_logger` for MFT/D3D helpers.
#[derive(Debug, Clone, Default)]
pub struct VlcLogger {
    entries: Vec<VlcLogEntry>,
}

impl VlcLogger {
    /// Creates an empty `VlcLogger`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Logs a message at the specified severity level.
    pub fn log(&mut self, level: VlcLogLevel, message: impl Into<String>) {
        self.entries.push(VlcLogEntry {
            level,
            message: message.into(),
        });
    }

    /// Logs a warning diagnostic (`vlc_warning`).
    pub fn warning(&mut self, message: impl Into<String>) {
        self.log(VlcLogLevel::Warning, message);
    }

    /// Logs an error diagnostic (`vlc_err`).
    pub fn error(&mut self, message: impl Into<String>) {
        self.log(VlcLogLevel::Error, message);
    }

    /// Returns all recorded log entries.
    pub fn entries(&self) -> &[VlcLogEntry] {
        &self.entries
    }
}

/// Subset of `DXGI_FORMAT` values referenced by D3D MFT decoding (`dxgi_fmt.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DxgiFormat {
    #[default]
    Unknown,
    Nv12,
    P010,
    B8G8R8A8Unorm,
    R8G8B8A8Unorm,
    Custom(u32),
}

impl DxgiFormat {
    /// Numeric `DXGI_FORMAT` value.
    pub const fn as_raw(self) -> u32 {
        match self {
            Self::Unknown => 0,
            Self::R8G8B8A8Unorm => 28,
            Self::B8G8R8A8Unorm => 87,
            Self::Nv12 => 103,
            Self::P010 => 104,
            Self::Custom(v) => v,
        }
    }

    /// Constructs a `DxgiFormat` from a raw `DXGI_FORMAT` integer.
    pub const fn from_raw(raw: u32) -> Self {
        match raw {
            0 => Self::Unknown,
            28 => Self::R8G8B8A8Unorm,
            87 => Self::B8G8R8A8Unorm,
            103 => Self::Nv12,
            104 => Self::P010,
            other => Self::Custom(other),
        }
    }
}

/// D3D device API flavor behind `IGraphicsUnknown`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum D3dBackendKind {
    #[default]
    D3d11,
    D3d12,
    Dxgi,
}

/// Safe descriptor for `IGraphicsUnknown` (`IUnknown` on desktop Windows, `IGraphicsUnknown` on Xbox).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GraphicsUnknown {
    pub device_id: u64,
    pub backend: D3dBackendKind,
    pub valid: bool,
    pub device_removed_reason: HResult,
}

impl GraphicsUnknown {
    /// Creates a valid D3D device interface descriptor.
    pub const fn new(device_id: u64, backend: D3dBackendKind) -> Self {
        Self {
            device_id,
            backend,
            valid: true,
            device_removed_reason: HResult::S_OK,
        }
    }

    /// Queries the device-removed status (`GetDeviceRemovedReason`).
    pub const fn device_removed_reason(&self) -> HResult {
        self.device_removed_reason
    }
}

/// Upstream type alias `#define IGraphicsUnknown IUnknown` on non-Xbox targets.
pub type IGraphicsUnknown = GraphicsUnknown;

/// Media Foundation Transform message identifiers (`MFT_MESSAGE_TYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MftMessageType {
    /// `MFT_MESSAGE_SET_D3D_MANAGER` (`0x0000_0002`).
    SetD3dManager,
    /// `MFT_MESSAGE_COMMAND_FLUSH` (`0x0000_0000`).
    CommandFlush,
    /// `MFT_MESSAGE_COMMAND_DRAIN` (`0x0000_0001`).
    CommandDrain,
    /// `MFT_MESSAGE_NOTIFY_BEGIN_STREAMING` (`0x1000_0000`).
    NotifyBeginStreaming,
    /// `MFT_MESSAGE_NOTIFY_END_STREAMING` (`0x1000_0001`).
    NotifyEndStreaming,
    /// Any other `MFT_MESSAGE_TYPE` code.
    Custom(u32),
}

impl MftMessageType {
    /// Converts to the Win32 `MFT_MESSAGE_TYPE` numeric constant.
    pub const fn as_raw(self) -> u32 {
        match self {
            Self::CommandFlush => 0x0000_0000,
            Self::CommandDrain => 0x0000_0001,
            Self::SetD3dManager => MFT_MESSAGE_SET_D3D_MANAGER,
            Self::NotifyBeginStreaming => 0x1000_0000,
            Self::NotifyEndStreaming => 0x1000_0001,
            Self::Custom(v) => v,
        }
    }
}

/// Safe model of `IMFDXGIDeviceManager` managing device reset tokens and device handles.
#[derive(Debug, Clone)]
pub struct ImfDxgiDeviceManager {
    manager_id: u64,
    reset_token: u32,
    bound_device_id: Option<u64>,
    next_handle: isize,
    open_handles: Vec<D3dHandle>,
    fail_reset_device: Option<HResult>,
    fail_open_handle: Option<HResult>,
}

impl ImfDxgiDeviceManager {
    /// Creates a new DXGI device manager (`MFCreateDXGIDeviceManager`), returning `(token, manager)`.
    pub fn create() -> (u32, Self) {
        static NEXT_MANAGER_ID: AtomicU64 = AtomicU64::new(1);
        let id = NEXT_MANAGER_ID.fetch_add(1, Ordering::Relaxed);
        let token = (id as u32).wrapping_mul(0x9E37_79B9) | 1;
        let mgr = Self {
            manager_id: id,
            reset_token: token,
            bound_device_id: None,
            next_handle: 1,
            open_handles: Vec::new(),
            fail_reset_device: None,
            fail_open_handle: None,
        };
        (token, mgr)
    }

    /// Unique identifier of this manager instance.
    pub const fn manager_id(&self) -> u64 {
        self.manager_id
    }

    /// Reset token assigned when the manager was created.
    pub const fn reset_token(&self) -> u32 {
        self.reset_token
    }

    /// Currently bound D3D device identifier, if `reset_device` succeeded.
    pub const fn bound_device_id(&self) -> Option<u64> {
        self.bound_device_id
    }

    /// Returns the number of currently open DXGI device handles.
    pub fn open_handle_count(&self) -> usize {
        self.open_handles.len()
    }

    /// Configures simulated error injection on `reset_device` / `open_device_handle` for diagnostics.
    pub fn set_simulated_failures(
        &mut self,
        fail_reset_device: Option<HResult>,
        fail_open_handle: Option<HResult>,
    ) {
        self.fail_reset_device = fail_reset_device;
        self.fail_open_handle = fail_open_handle;
    }

    /// Binds a D3D device (`IMFDXGIDeviceManager::ResetDevice` / `MFResetDXGIDeviceManagerX`).
    pub fn reset_device(&mut self, device: &IGraphicsUnknown, reset_token: u32) -> HResult {
        if let Some(err) = self.fail_reset_device {
            return err;
        }
        if !device.valid {
            return HResult::E_POINTER;
        }
        if reset_token != self.reset_token {
            return HResult::E_INVALIDARG;
        }
        self.bound_device_id = Some(device.device_id);
        HResult::S_OK
    }

    /// Opens a DXGI device handle (`IMFDXGIDeviceManager::OpenDeviceHandle`).
    pub fn open_device_handle(&mut self) -> Result<D3dHandle, HResult> {
        if let Some(err) = self.fail_open_handle {
            return Err(err);
        }
        if self.bound_device_id.is_none() {
            return Err(HResult::E_HANDLE);
        }
        let handle = D3dHandle(self.next_handle);
        self.next_handle = self.next_handle.saturating_add(1);
        self.open_handles.push(handle);
        Ok(handle)
    }

    /// Closes an open DXGI device handle (`IMFDXGIDeviceManager::CloseDeviceHandle`).
    pub fn close_device_handle(&mut self, handle: D3dHandle) -> HResult {
        if !handle.is_valid() {
            return HResult::E_HANDLE;
        }
        if let Some(pos) = self.open_handles.iter().position(|&h| h == handle) {
            self.open_handles.swap_remove(pos);
            HResult::S_OK
        } else {
            HResult::E_HANDLE
        }
    }

    /// Tests whether the device associated with `handle` is still valid (`TestDevice`).
    pub fn test_device(&self, handle: D3dHandle) -> HResult {
        if self.open_handles.contains(&handle) {
            HResult::S_OK
        } else {
            HResult::DXGI_ERROR_DEVICE_REMOVED
        }
    }
}

/// Safe model of `IMFTransform` receiving `MFT_MESSAGE_SET_D3D_MANAGER` messages.
#[derive(Debug, Clone, Default)]
pub struct ImfTransform {
    bound_d3d_manager_id: Option<u64>,
    message_history: Vec<(u32, Option<u64>)>,
    reject_set_d3d_manager: Option<HResult>,
}

impl ImfTransform {
    /// Creates a new `ImfTransform` instance.
    pub fn new() -> Self {
        Self::default()
    }

    /// Configures an optional `HRESULT` failure when `MFT_MESSAGE_SET_D3D_MANAGER` is received.
    pub fn set_reject_d3d_manager(&mut self, err: Option<HResult>) {
        self.reject_set_d3d_manager = err;
    }

    /// Currently bound DXGI device manager ID on this MFT, if any.
    pub const fn bound_d3d_manager_id(&self) -> Option<u64> {
        self.bound_d3d_manager_id
    }

    /// History of `(MFT_MESSAGE_TYPE, ulParam)` messages processed by this transform.
    pub fn message_history(&self) -> &[(u32, Option<u64>)] {
        &self.message_history
    }

    /// Processes a Media Foundation Transform control message (`IMFTransform::ProcessMessage`).
    pub fn process_message(&mut self, msg: MftMessageType, param: Option<u64>) -> HResult {
        self.message_history.push((msg.as_raw(), param));
        if msg == MftMessageType::SetD3dManager {
            if param.is_some() {
                if let Some(err) = self.reject_set_d3d_manager {
                    return err;
                }
            }
            self.bound_d3d_manager_id = param;
        }
        HResult::S_OK
    }
}

/// Safe representation of `IMFDXGIBuffer` passed to `MFHW_d3d` context helpers.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ImfDxgiBuffer {
    pub resource_id: u64,
    pub subresource_index: u32,
    pub format: DxgiFormat,
    pub width: u32,
    pub height: u32,
}

impl ImfDxgiBuffer {
    /// Creates a new DXGI buffer descriptor.
    pub const fn new(
        resource_id: u64,
        subresource_index: u32,
        format: DxgiFormat,
        width: u32,
        height: u32,
    ) -> Self {
        Self {
            resource_id,
            subresource_index,
            format,
            width,
            height,
        }
    }
}

/// Decoder device backend type (`vlc_decoder_device_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcDecoderDeviceType {
    #[default]
    None,
    D3d11va,
    Dxva2,
    Other(u32),
}

/// Reference-counted VLC decoder device (`vlc_decoder_device`).
#[derive(Debug)]
pub struct VlcDecoderDevice {
    pub device_type: VlcDecoderDeviceType,
    pub device_id: u64,
    refs: AtomicUsize,
}

impl VlcDecoderDevice {
    /// Creates a new `VlcDecoderDevice` with an initial reference count of `1`.
    pub fn new(device_type: VlcDecoderDeviceType, device_id: u64) -> Self {
        Self {
            device_type,
            device_id,
            refs: AtomicUsize::new(1),
        }
    }

    /// Increments the internal hold count (`vlc_decoder_device_Hold`).
    pub fn hold(&self) -> usize {
        self.refs.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// Decrements the internal hold count (`vlc_decoder_device_Release`), returning the new count.
    pub fn release(&self) -> usize {
        let prev = self.refs.fetch_update(Ordering::Release, Ordering::Relaxed, |c| {
            Some(c.saturating_sub(1))
        });
        match prev {
            Ok(p) => p.saturating_sub(1),
            Err(p) => p,
        }
    }

    /// Returns the current reference count.
    pub fn ref_count(&self) -> usize {
        self.refs.load(Ordering::Acquire)
    }
}

/// Reference-counted VLC video context (`vlc_video_context`).
#[derive(Debug)]
pub struct VlcVideoContext {
    pub decoder_device: Option<Arc<VlcDecoderDevice>>,
    pub format: DxgiFormat,
    refs: AtomicUsize,
}

impl VlcVideoContext {
    /// Creates a new `VlcVideoContext` with an initial reference count of `1`.
    pub fn new(decoder_device: Option<Arc<VlcDecoderDevice>>, format: DxgiFormat) -> Self {
        Self {
            decoder_device,
            format,
            refs: AtomicUsize::new(1),
        }
    }

    /// Increments the reference count (`vlc_video_context_Hold`).
    pub fn hold(&self) -> usize {
        self.refs.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// Decrements the reference count (`vlc_video_context_Release`).
    pub fn release(&self) -> usize {
        let prev = self.refs.fetch_update(Ordering::Release, Ordering::Relaxed, |c| {
            Some(c.saturating_sub(1))
        });
        match prev {
            Ok(p) => p.saturating_sub(1),
            Err(p) => p,
        }
    }

    /// Returns the current reference count.
    pub fn ref_count(&self) -> usize {
        self.refs.load(Ordering::Acquire)
    }
}

/// Output stream format descriptor (`es_format_t` subset needed by `SetupVideoContext`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub sar: VlcRational,
    pub frame_rate: VlcRational,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VlcFourcc::default(),
            width: 0,
            height: 0,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::default(),
        }
    }
}

/// Picture surface context returned by `MFHW_d3d::CreatePicContext` (`picture_context_t`).
#[derive(Clone)]
pub struct PictureContext {
    pub vctx: Option<Arc<VlcVideoContext>>,
    pub resource_id: u64,
    pub subresource_index: u32,
    pub format: DxgiFormat,
    pub mft_ref: Option<Arc<dyn VlcMftRef>>,
}

impl fmt::Debug for PictureContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PictureContext")
            .field("vctx", &self.vctx)
            .field("resource_id", &self.resource_id)
            .field("subresource_index", &self.subresource_index)
            .field("format", &self.format)
            .field("has_mft_ref", &self.mft_ref.is_some())
            .finish()
    }
}

/// Pure-Rust equivalent of upstream `class vlc_mft_ref`.
///
/// Tracks reference counts on an MFT instance whose DXGI surfaces are still
/// referenced by downstream `picture_context_t` objects.
pub trait VlcMftRef: Send + Sync {
    /// Increments the reference count (`virtual void AddRef() = 0`).
    fn add_ref(&self);

    /// Decrements the reference count (`virtual bool Release() = 0`).
    ///
    /// Returns `true` if the referenced object reached zero references and was deleted.
    fn release(&self) -> bool;
}

/// Thread-safe concrete `VlcMftRef` implementation using an atomic counter.
#[derive(Debug)]
pub struct MftRefCounter {
    count: AtomicUsize,
    deleted: AtomicBool,
}

impl MftRefCounter {
    /// Creates a new `MftRefCounter` initialized with reference count `1`.
    pub const fn new() -> Self {
        Self {
            count: AtomicUsize::new(1),
            deleted: AtomicBool::new(false),
        }
    }

    /// Returns the current reference count.
    pub fn count(&self) -> usize {
        self.count.load(Ordering::Acquire)
    }

    /// Returns `true` if `release()` has dropped the reference count to zero.
    pub fn is_deleted(&self) -> bool {
        self.deleted.load(Ordering::Acquire)
    }
}

impl Default for MftRefCounter {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcMftRef for MftRefCounter {
    fn add_ref(&self) {
        self.count.fetch_add(1, Ordering::Relaxed);
    }

    fn release(&self) -> bool {
        let prev = self.count.fetch_update(Ordering::AcqRel, Ordering::Acquire, |c| {
            c.checked_sub(1)
        });
        match prev {
            Ok(1) => {
                self.deleted.store(true, Ordering::Release);
                true
            }
            _ => false,
        }
    }
}

/// Pure-Rust equivalent of upstream `class vlc_mf_d3d`.
///
/// Manages `IMFDXGIDeviceManager`, its reset token, and the open device handle
/// bound to an `IMFTransform` via `MFT_MESSAGE_SET_D3D_MANAGER`.
#[derive(Debug)]
pub struct VlcMfD3d {
    dxgi_token: u32,
    dxgi_manager: Option<ImfDxgiDeviceManager>,
    d3d_handle: D3dHandle,
    dxgi_manager_factory_available: bool,
    simulated_manager_failures: Option<(Option<HResult>, Option<HResult>)>,
}

impl VlcMfD3d {
    /// Creates an uninitialized `VlcMfD3d` instance.
    pub const fn new() -> Self {
        Self {
            dxgi_token: 0,
            dxgi_manager: None,
            d3d_handle: D3dHandle::INVALID,
            dxgi_manager_factory_available: false,
            simulated_manager_failures: None,
        }
    }

    /// Initializes D3D support (`vlc_mf_d3d::Init`).
    ///
    /// On Windows < 8 this resolves `MFCreateDXGIDeviceManager` from `mfplat.dll`;
    /// on Windows 8+ support is directly available.
    pub fn init(&mut self) {
        self.dxgi_manager_factory_available = true;
    }

    /// Initializes D3D support with an explicit capability flag (useful for testing
    /// pre-Windows-8 missing-`mfplat.dll` paths).
    pub fn init_with_support(&mut self, supported: bool) {
        self.dxgi_manager_factory_available = supported;
    }

    /// Returns `true` if D3D DXGI device manager creation is supported (`vlc_mf_d3d::CanUseD3D`).
    pub const fn can_use_d3d(&self) -> bool {
        self.dxgi_manager_factory_available
    }

    /// Returns the active DXGI reset token (`0` if unbound).
    pub const fn dxgi_token(&self) -> u32 {
        self.dxgi_token
    }

    /// Returns the open DXGI device handle (`D3dHandle::INVALID` if unbound).
    pub const fn d3d_handle(&self) -> D3dHandle {
        self.d3d_handle
    }

    /// Returns `true` if a `dxgi_manager` is currently held.
    pub const fn has_dxgi_manager(&self) -> bool {
        self.dxgi_manager.is_some()
    }

    /// Returns an immutable reference to the active `ImfDxgiDeviceManager`, if bound.
    pub const fn dxgi_manager(&self) -> Option<&ImfDxgiDeviceManager> {
        self.dxgi_manager.as_ref()
    }

    /// Injects simulated failures for the next `ImfDxgiDeviceManager` created in `set_d3d`.
    pub fn set_simulated_manager_failures(
        &mut self,
        fail_reset_device: Option<HResult>,
        fail_open_handle: Option<HResult>,
    ) {
        self.simulated_manager_failures = Some((fail_reset_device, fail_open_handle));
    }

    /// Binds a D3D device to `mft` (`vlc_mf_d3d::SetD3D`).
    pub fn set_d3d(
        &mut self,
        logger: &mut VlcLogger,
        d3d_device: &IGraphicsUnknown,
        mft: &mut ImfTransform,
    ) -> HResult {
        if !self.can_use_d3d() {
            logger.warning("D3D not supported");
            return HResult::E_HANDLE;
        }

        // Release any prior binding cleanly before creating a fresh manager.
        if self.dxgi_manager.is_some() {
            self.release_d3d(Some(mft));
        }

        let (token, mut manager) = ImfDxgiDeviceManager::create();
        if let Some((fail_reset, fail_open)) = self.simulated_manager_failures {
            manager.set_simulated_failures(fail_reset, fail_open);
        }
        self.dxgi_token = token;

        let hr = manager.reset_device(d3d_device, self.dxgi_token);
        if hr.failed() {
            self.dxgi_token = 0;
            return hr;
        }

        let handle = match manager.open_device_handle() {
            Ok(h) => h,
            Err(hr) => {
                self.dxgi_token = 0;
                return hr;
            }
        };

        self.d3d_handle = handle;
        let manager_id = manager.manager_id();
        self.dxgi_manager = Some(manager);

        let hr = mft.process_message(MftMessageType::SetD3dManager, Some(manager_id));
        if hr.succeeded() {
            return HResult::S_OK;
        }

        // Rollback on MFT rejection, mirroring `goto error;` in mft_d3d.cpp.
        if self.d3d_handle.is_valid() {
            if let Some(mgr) = self.dxgi_manager.as_mut() {
                mgr.close_device_handle(self.d3d_handle);
                self.d3d_handle = D3dHandle::INVALID;
            }
        }
        self.dxgi_manager = None;
        self.dxgi_token = 0;
        hr
    }

    /// Unbinds the DXGI device manager from `mft` and closes the device handle (`vlc_mf_d3d::ReleaseD3D`).
    pub fn release_d3d(&mut self, mft: Option<&mut ImfTransform>) {
        if let Some(mut mgr) = self.dxgi_manager.take() {
            if let Some(transform) = mft {
                transform.process_message(MftMessageType::SetD3dManager, None);
            }

            if self.d3d_handle.is_valid() {
                mgr.close_device_handle(self.d3d_handle);
                self.d3d_handle = D3dHandle::INVALID;
            }
            self.dxgi_token = 0;
        }
    }
}

impl Default for VlcMfD3d {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for VlcMfD3d {
    fn drop(&mut self) {
        // Upstream destructor asserts `dxgi_manager == nullptr`. In safe Rust we avoid
        // panicking inside `Drop` and instead perform defensive cleanup if still bound.
        if self.dxgi_manager.is_some() {
            self.release_d3d(None);
        }
    }
}

/// Shared state and non-virtual / protected helper implementation for `class MFHW_d3d`.
#[derive(Debug)]
pub struct MfhwD3dBase {
    /// Output video context (`MFHW_d3d::vctx_out`).
    pub vctx_out: Option<Arc<VlcVideoContext>>,
    /// Held decoder device (`MFHW_d3d::dec_dev`).
    pub dec_dev: Option<Arc<VlcDecoderDevice>>,
    d3d: VlcMfD3d,
}

impl MfhwD3dBase {
    /// Constructs a new `MfhwD3dBase` (`MFHW_d3d::MFHW_d3d()`), calling `d3d.init()`.
    pub fn new() -> Self {
        let mut d3d = VlcMfD3d::new();
        d3d.init();
        Self {
            vctx_out: None,
            dec_dev: None,
            d3d,
        }
    }

    /// Returns a reference to the internal `VlcMfD3d` helper.
    pub const fn d3d(&self) -> &VlcMfD3d {
        &self.d3d
    }

    /// Returns a mutable reference to the internal `VlcMfD3d` helper.
    pub fn d3d_mut(&mut self) -> &mut VlcMfD3d {
        &mut self.d3d
    }

    /// Protected `MFHW_d3d::SetD3D(logger, dec_dev, device, mft)` helper.
    ///
    /// Binds `device` to `mft` via `VlcMfD3d::set_d3d` and holds `dec_dev` on success.
    pub fn set_d3d_with_device(
        &mut self,
        logger: &mut VlcLogger,
        dec_dev: Arc<VlcDecoderDevice>,
        device: &IGraphicsUnknown,
        mft: &mut ImfTransform,
    ) -> HResult {
        let hr = self.d3d.set_d3d(logger, device, mft);
        if hr.succeeded() {
            if let Some(prev) = self.dec_dev.take() {
                prev.release();
            }
            dec_dev.hold();
            self.dec_dev = Some(dec_dev);
        }
        hr
    }

    /// Releases the D3D manager on `mft`, `vctx_out`, and `dec_dev` (`MFHW_d3d::Release`).
    pub fn release(&mut self, mft: Option<&mut ImfTransform>) {
        self.d3d.release_d3d(mft);
        if let Some(vctx) = self.vctx_out.take() {
            vctx.release();
        }
        if let Some(dev) = self.dec_dev.take() {
            dev.release();
        }
    }
}

impl Default for MfhwD3dBase {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for MfhwD3dBase {
    fn drop(&mut self) {
        self.release(None);
    }
}

/// Pure-Rust trait equivalent of upstream abstract `class MFHW_d3d`.
///
/// Concrete D3D9/D3D11 Media Foundation hardware decoder helpers implement this trait
/// and embed `MfhwD3dBase` for shared device-manager and reference-lifetime management.
pub trait MfhwD3d {
    /// Returns the shared `MfhwD3dBase` state.
    fn base(&self) -> &MfhwD3dBase;

    /// Returns mutable access to the shared `MfhwD3dBase` state.
    fn base_mut(&mut self) -> &mut MfhwD3dBase;

    /// Binds a decoder device to the Media Foundation Transform (`MFHW_d3d::SetD3D`).
    fn set_d3d(
        &mut self,
        logger: &mut VlcLogger,
        dec_dev: Arc<VlcDecoderDevice>,
        mft: &mut ImfTransform,
    ) -> HResult;

    /// Releases D3D bindings and VLC video/decoder contexts (`MFHW_d3d::Release`).
    fn release(&mut self, mft: Option<&mut ImfTransform>) {
        self.base_mut().release(mft);
    }

    /// Creates a `picture_context_t` wrapping a decoded DXGI buffer (`MFHW_d3d::CreatePicContext`).
    fn create_pic_context(
        &mut self,
        logger: &mut VlcLogger,
        buffer: &ImfDxgiBuffer,
        mft_ref: Option<Arc<dyn VlcMftRef>>,
    ) -> Option<PictureContext>;

    /// Configures `vctx_out` and `fmt_out` from a DXGI output buffer (`MFHW_d3d::SetupVideoContext`).
    fn setup_video_context(
        &mut self,
        logger: &mut VlcLogger,
        buffer: &ImfDxgiBuffer,
        fmt_out: &mut EsFormat,
    ) -> HResult;
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestMftHwD3d {
        base: MfhwD3dBase,
        device: IGraphicsUnknown,
    }

    impl TestMftHwD3d {
        fn new(device_id: u64) -> Self {
            Self {
                base: MfhwD3dBase::new(),
                device: IGraphicsUnknown::new(device_id, D3dBackendKind::D3d11),
            }
        }
    }

    impl MfhwD3d for TestMftHwD3d {
        fn base(&self) -> &MfhwD3dBase {
            &self.base
        }

        fn base_mut(&mut self) -> &mut MfhwD3dBase {
            &mut self.base
        }

        fn set_d3d(
            &mut self,
            logger: &mut VlcLogger,
            dec_dev: Arc<VlcDecoderDevice>,
            mft: &mut ImfTransform,
        ) -> HResult {
            let dev = self.device.clone();
            self.base.set_d3d_with_device(logger, dec_dev, &dev, mft)
        }

        fn create_pic_context(
            &mut self,
            _logger: &mut VlcLogger,
            buffer: &ImfDxgiBuffer,
            mft_ref: Option<Arc<dyn VlcMftRef>>,
        ) -> Option<PictureContext> {
            let vctx = self.base.vctx_out.as_ref().map(|v| {
                v.hold();
                Arc::clone(v)
            });
            if let Some(ref r) = mft_ref {
                r.add_ref();
            }
            Some(PictureContext {
                vctx,
                resource_id: buffer.resource_id,
                subresource_index: buffer.subresource_index,
                format: buffer.format,
                mft_ref,
            })
        }

        fn setup_video_context(
            &mut self,
            _logger: &mut VlcLogger,
            buffer: &ImfDxgiBuffer,
            fmt_out: &mut EsFormat,
        ) -> HResult {
            let vctx = Arc::new(VlcVideoContext::new(
                self.base.dec_dev.clone(),
                buffer.format,
            ));
            self.base.vctx_out = Some(vctx);
            fmt_out.width = buffer.width;
            fmt_out.height = buffer.height;
            HResult::S_OK
        }
    }

    #[test]
    fn vlc_mft_ref_counter_lifecycle() {
        let counter = MftRefCounter::new();
        assert_eq!(counter.count(), 1);
        assert!(!counter.is_deleted());

        counter.add_ref();
        assert_eq!(counter.count(), 2);
        assert!(!counter.release());
        assert_eq!(counter.count(), 1);
        assert!(!counter.is_deleted());

        assert!(counter.release());
        assert_eq!(counter.count(), 0);
        assert!(counter.is_deleted());
        // Extra release stays safely at 0 without returning true again.
        assert!(!counter.release());
    }

    #[test]
    fn vlc_mf_d3d_requires_init_and_handles_set_release() {
        let mut d3d = VlcMfD3d::new();
        let mut logger = VlcLogger::new();
        let dev = IGraphicsUnknown::new(42, D3dBackendKind::D3d11);
        let mut mft = ImfTransform::new();

        // Uninitialized -> CanUseD3D() == false -> E_HANDLE and warning logged.
        assert!(!d3d.can_use_d3d());
        assert_eq!(d3d.set_d3d(&mut logger, &dev, &mut mft), HResult::E_HANDLE);
        assert_eq!(logger.entries().len(), 1);
        assert_eq!(logger.entries()[0].level, VlcLogLevel::Warning);
        assert_eq!(logger.entries()[0].message, "D3D not supported");

        // After Init() -> succeeds and binds manager to MFT.
        d3d.init();
        assert!(d3d.can_use_d3d());
        assert_eq!(d3d.set_d3d(&mut logger, &dev, &mut mft), HResult::S_OK);
        assert!(d3d.has_dxgi_manager());
        assert!(d3d.d3d_handle().is_valid());
        assert_ne!(d3d.dxgi_token(), 0);
        assert!(mft.bound_d3d_manager_id().is_some());

        // ReleaseD3D sends MFT_MESSAGE_SET_D3D_MANAGER(0) and resets handle/manager.
        d3d.release_d3d(Some(&mut mft));
        assert!(!d3d.has_dxgi_manager());
        assert!(!d3d.d3d_handle().is_valid());
        assert_eq!(d3d.dxgi_token(), 0);
        assert_eq!(mft.bound_d3d_manager_id(), None);
        assert_eq!(
            mft.message_history().last().copied(),
            Some((MFT_MESSAGE_SET_D3D_MANAGER, None))
        );
    }

    #[test]
    fn vlc_mf_d3d_rolls_back_when_mft_rejects_manager() {
        let mut d3d = VlcMfD3d::new();
        d3d.init();
        let mut logger = VlcLogger::new();
        let dev = IGraphicsUnknown::new(7, D3dBackendKind::D3d11);
        let mut mft = ImfTransform::new();
        mft.set_reject_d3d_manager(Some(HResult::E_FAIL));

        let hr = d3d.set_d3d(&mut logger, &dev, &mut mft);
        assert_eq!(hr, HResult::E_FAIL);
        assert!(!d3d.has_dxgi_manager());
        assert!(!d3d.d3d_handle().is_valid());
        assert_eq!(d3d.dxgi_token(), 0);
        assert_eq!(mft.bound_d3d_manager_id(), None);
    }

    #[test]
    fn mfhw_d3d_holds_and_releases_contexts_and_device() {
        let mut hw = TestMftHwD3d::new(100);
        let mut logger = VlcLogger::new();
        let dec_dev = Arc::new(VlcDecoderDevice::new(VlcDecoderDeviceType::D3d11va, 100));
        let mut mft = ImfTransform::new();
        assert_eq!(dec_dev.ref_count(), 1);

        assert_eq!(
            hw.set_d3d(&mut logger, Arc::clone(&dec_dev), &mut mft),
            HResult::S_OK
        );
        assert_eq!(dec_dev.ref_count(), 2);

        let buf = ImfDxgiBuffer::new(55, 0, DxgiFormat::Nv12, 1920, 1080);
        let mut fmt = EsFormat::default();
        assert_eq!(hw.setup_video_context(&mut logger, &buf, &mut fmt), HResult::S_OK);
        assert_eq!(fmt.width, 1920);
        assert_eq!(fmt.height, 1080);
        assert!(hw.base().vctx_out.is_some());

        let mft_ref: Arc<MftRefCounter> = Arc::new(MftRefCounter::new());
        let pic_ctx = hw
            .create_pic_context(&mut logger, &buf, Some(Arc::clone(&mft_ref) as Arc<dyn VlcMftRef>))
            .expect("picture context created");
        assert_eq!(mft_ref.count(), 2);
        assert_eq!(pic_ctx.resource_id, 55);
        assert_eq!(pic_ctx.format, DxgiFormat::Nv12);
        assert_eq!(hw.base().vctx_out.as_ref().unwrap().ref_count(), 2);

        hw.release(Some(&mut mft));
        assert!(hw.base().vctx_out.is_none());
        assert!(hw.base().dec_dev.is_none());
        assert_eq!(dec_dev.ref_count(), 1);
        assert_eq!(mft.bound_d3d_manager_id(), None);
        assert!(!pic_ctx.mft_ref.as_ref().unwrap().release());
        assert!(mft_ref.release());
    }
}
