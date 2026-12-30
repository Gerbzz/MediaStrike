//! Pure-Rust port of `videolan/vlc` `modules/codec/mft_d3d.cpp`.
//!
//! Media Foundation Transform audio/video decoder D3D helpers (`vlc_mf_d3d`, `MFHW_d3d`).
//!
//! Upstream provenance:
//! - File: `modules/codec/mft_d3d.cpp` (paired with `modules/codec/mft_d3d.h`)
//! - License: `LGPL-2.1-or-later`
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Author: Steve Lhomme <slhomme@videolabs.io>

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Windows `HRESULT` status code (`i32`, non-negative indicates success).
pub type Hresult = i32;

/// `S_OK` (`0x00000000`).
pub const S_OK: Hresult = 0;

/// `E_NOTIMPL` (`0x80004001`).
pub const E_NOTIMPL: Hresult = 0x8000_4001_u32 as i32;

/// `E_FAIL` (`0x80004005`).
pub const E_FAIL: Hresult = 0x8000_4005_u32 as i32;

/// `E_HANDLE` (`0x80070006`).
pub const E_HANDLE: Hresult = 0x8007_0006_u32 as i32;

/// `E_INVALIDARG` (`0x80070057`).
pub const E_INVALIDARG: Hresult = 0x8007_0057_u32 as i32;

/// Equivalent to Win32 `SUCCEEDED(hr)`.
#[inline]
pub const fn succeeded(hr: Hresult) -> bool {
    hr >= 0
}

/// Equivalent to Win32 `FAILED(hr)`.
#[inline]
pub const fn failed(hr: Hresult) -> bool {
    hr < 0
}

/// Windows device/object `HANDLE` representation.
pub type Handle = isize;

/// `INVALID_HANDLE_VALUE` sentinel (`(HANDLE)(LONG_PTR)-1`).
pub const INVALID_HANDLE_VALUE: Handle = -1;

/// Media Foundation Transform message type (`MFT_MESSAGE_TYPE`).
pub type MftMessageType = u32;

/// `MFT_MESSAGE_SET_D3D_MANAGER` (`0x00000002` in `mftransform.h`).
pub const MFT_MESSAGE_SET_D3D_MANAGER: MftMessageType = 0x0000_0002;

/// Dynamic library name for Media Foundation platform (`mfplat.dll`).
pub const MFPLAT_DLL_NAME: &str = "mfplat.dll";

/// Exported procedure name resolved from `mfplat.dll` on pre-Windows 8 hosts.
pub const MF_CREATE_DXGI_DEVICE_MANAGER_PROC: &str = "MFCreateDXGIDeviceManager";

/// Converts a failed `Hresult` into a [`VlcError`].
pub fn hresult_to_vlc_error(hr: Hresult, context: &str) -> VlcError {
    match hr {
        E_NOTIMPL => VlcError::Unsupported(format!("{context}: E_NOTIMPL (0x{:08x})", hr as u32)),
        E_INVALIDARG => {
            VlcError::InvalidArg(format!("{context}: E_INVALIDARG (0x{:08x})", hr as u32))
        }
        E_HANDLE => VlcError::NoObj,
        _ => VlcError::Generic(format!("{context}: HRESULT 0x{:08x}", hr as u32)),
    }
}

/// Log severity levels matching VLC's `vlc_logger` helpers.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcLogLevel {
    Error,
    Warning,
    Notice,
    Debug,
}

/// Logger interface corresponding to `struct vlc_logger`.
pub trait VlcLogger: Send + Sync {
    fn log(&self, level: VlcLogLevel, message: &str);
}

/// Emits a warning through an optional `VlcLogger` (`vlc_warning`).
pub fn vlc_warning(logger: Option<&dyn VlcLogger>, message: &str) {
    if let Some(log) = logger {
        log.log(VlcLogLevel::Warning, message);
    }
}

/// Abstract graphics device interface corresponding to `IGraphicsUnknown` / `IUnknown`.
pub trait GraphicsUnknown: Send + Sync {
    fn device_id(&self) -> u64;

    fn device_removed_reason(&self) -> Hresult {
        S_OK
    }
}

/// Decoder hardware device descriptor (`vlc_decoder_device`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcDecoderDevice {
    pub id: u64,
    pub description: String,
}

impl VlcDecoderDevice {
    pub fn new(id: u64, description: impl Into<String>) -> Self {
        Self {
            id,
            description: description.into(),
        }
    }
}

/// Holds a strong reference to a `VlcDecoderDevice` (`vlc_decoder_device_Hold`).
pub fn vlc_decoder_device_hold(device: &Arc<VlcDecoderDevice>) -> Arc<VlcDecoderDevice> {
    Arc::clone(device)
}

/// Releases an optional `VlcDecoderDevice` reference (`vlc_decoder_device_Release`).
pub fn vlc_decoder_device_release(slot: &mut Option<Arc<VlcDecoderDevice>>) {
    slot.take();
}

/// Video context metadata (`vlc_video_context`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcVideoContext {
    pub codec: VlcFourcc,
    pub device: Option<Arc<VlcDecoderDevice>>,
}

impl VlcVideoContext {
    pub fn new(codec: VlcFourcc, device: Option<Arc<VlcDecoderDevice>>) -> Self {
        Self { codec, device }
    }
}

/// Holds a strong reference to a `VlcVideoContext` (`vlc_video_context_Hold`).
pub fn vlc_video_context_hold(vctx: &Arc<VlcVideoContext>) -> Arc<VlcVideoContext> {
    Arc::clone(vctx)
}

/// Releases an optional `VlcVideoContext` reference (`vlc_video_context_Release`).
pub fn vlc_video_context_release(slot: &mut Option<Arc<VlcVideoContext>>) {
    slot.take();
}

/// Elementary stream output format descriptor (`es_format_t` subset for MFT D3D setup).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub frame_rate: VlcRational,
}

/// Picture context contract (`picture_context_t`).
pub trait PictureContext: Send + Sync {
    fn video_context(&self) -> Option<&Arc<VlcVideoContext>>;
    fn clone_context(&self) -> Box<dyn PictureContext>;
}

/// Reference-counting callback contract (`vlc_mft_ref` in `mft_d3d.h`).
pub trait VlcMftRef: Send + Sync {
    fn add_ref(&self);
    /// Decrements the reference count and returns `true` if the object was deleted.
    fn release(&self) -> bool;
}

/// DXGI buffer abstraction (`IMFDXGIBuffer`).
pub trait ImfDxgiBuffer: Send + Sync {
    fn subresource_index(&self) -> u32;
    fn device_id(&self) -> u64;
}

/// Direct3D DXGI device manager abstraction (`IMFDXGIDeviceManager`).
pub trait ImfDxgiDeviceManager: Send + Sync {
    fn reset_device(&self, device: &dyn GraphicsUnknown, reset_token: u32) -> Hresult;
    fn open_device_handle(&self) -> Result<Handle, Hresult>;
    fn close_device_handle(&self, handle: Handle) -> Hresult;

    fn test_device(&self, handle: Handle) -> Hresult {
        if handle == INVALID_HANDLE_VALUE {
            E_HANDLE
        } else {
            S_OK
        }
    }
}

/// Media Foundation Transform interface (`IMFTransform` subset for D3D manager binding).
pub trait ImfTransform: Send + Sync {
    fn process_message(
        &self,
        message: MftMessageType,
        d3d_manager: Option<&Arc<dyn ImfDxgiDeviceManager>>,
    ) -> Hresult;
}

#[derive(Debug)]
struct DxgiManagerState {
    reset_token: u32,
    bound_device_id: Option<u64>,
    next_handle: Handle,
    open_handles: Vec<Handle>,
}

/// Pure-Rust stateful implementation of `IMFDXGIDeviceManager`.
#[derive(Debug)]
pub struct DefaultDxgiDeviceManager {
    state: Mutex<DxgiManagerState>,
}

impl DefaultDxgiDeviceManager {
    /// Creates a new manager initialized with the given reset token.
    pub fn new(reset_token: u32) -> Self {
        Self {
            state: Mutex::new(DxgiManagerState {
                reset_token,
                bound_device_id: None,
                next_handle: 1,
                open_handles: Vec::new(),
            }),
        }
    }

    /// Returns the currently bound device ID, if any.
    pub fn bound_device_id(&self) -> Option<u64> {
        self.state.lock().map(|g| g.bound_device_id).unwrap_or(None)
    }

    /// Returns the number of currently open device handles.
    pub fn open_handle_count(&self) -> usize {
        self.state
            .lock()
            .map(|g| g.open_handles.len())
            .unwrap_or(0)
    }
}

impl ImfDxgiDeviceManager for DefaultDxgiDeviceManager {
    fn reset_device(&self, device: &dyn GraphicsUnknown, reset_token: u32) -> Hresult {
        let Ok(mut state) = self.state.lock() else {
            return E_FAIL;
        };
        if reset_token != state.reset_token {
            return E_INVALIDARG;
        }
        if failed(device.device_removed_reason()) {
            return device.device_removed_reason();
        }
        state.bound_device_id = Some(device.device_id());
        S_OK
    }

    fn open_device_handle(&self) -> Result<Handle, Hresult> {
        let mut state = self.state.lock().map_err(|_| E_FAIL)?;
        if state.bound_device_id.is_none() {
            return Err(E_HANDLE);
        }
        let handle = state.next_handle;
        state.next_handle = state.next_handle.saturating_add(1).max(1);
        state.open_handles.push(handle);
        Ok(handle)
    }

    fn close_device_handle(&self, handle: Handle) -> Hresult {
        if handle == INVALID_HANDLE_VALUE {
            return E_HANDLE;
        }
        let Ok(mut state) = self.state.lock() else {
            return E_FAIL;
        };
        if let Some(pos) = state.open_handles.iter().position(|&h| h == handle) {
            state.open_handles.swap_remove(pos);
            S_OK
        } else {
            E_HANDLE
        }
    }

    fn test_device(&self, handle: Handle) -> Hresult {
        if handle == INVALID_HANDLE_VALUE {
            return E_HANDLE;
        }
        let Ok(state) = self.state.lock() else {
            return E_FAIL;
        };
        if state.bound_device_id.is_some() && state.open_handles.contains(&handle) {
            S_OK
        } else {
            E_HANDLE
        }
    }
}

/// Factory function signature matching `MFCreateDXGIDeviceManager`.
pub type CreateDxgiDeviceManagerFn =
    fn() -> Result<(u32, Arc<dyn ImfDxgiDeviceManager>), Hresult>;

/// Default `MFCreateDXGIDeviceManager` factory returning a reset token and manager instance.
pub fn mf_create_dxgi_device_manager() -> Result<(u32, Arc<dyn ImfDxgiDeviceManager>), Hresult> {
    const DEFAULT_RESET_TOKEN: u32 = 1;
    let manager: Arc<dyn ImfDxgiDeviceManager> =
        Arc::new(DefaultDxgiDeviceManager::new(DEFAULT_RESET_TOKEN));
    Ok((DEFAULT_RESET_TOKEN, manager))
}

/// Media Foundation Direct3D device manager helper (`vlc_mf_d3d` in `mft_d3d.h` / `mft_d3d.cpp`).
pub struct VlcMfD3d {
    dxgi_token: u32,
    dxgi_manager: Option<Arc<dyn ImfDxgiDeviceManager>>,
    d3d_handle: Handle,
    fptr_mf_create_dxgi_device_manager: Option<CreateDxgiDeviceManagerFn>,
}

impl Default for VlcMfD3d {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for VlcMfD3d {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            debug_assert!(
                self.dxgi_manager.is_none(),
                "vlc_mf_d3d dropped while dxgi_manager is still active; call release_d3d first"
            );
        }
    }
}

impl VlcMfD3d {
    /// Creates an uninitialized `VlcMfD3d` helper matching `mft_d3d.h` field defaults.
    pub fn new() -> Self {
        Self {
            dxgi_token: 0,
            dxgi_manager: None,
            d3d_handle: INVALID_HANDLE_VALUE,
            fptr_mf_create_dxgi_device_manager: None,
        }
    }

    /// Initializes the DXGI device manager factory (`vlc_mf_d3d::Init`).
    pub fn init(&mut self) {
        self.init_with_resolver(|dll, proc_name| {
            if dll.eq_ignore_ascii_case(MFPLAT_DLL_NAME)
                && proc_name == MF_CREATE_DXGI_DEVICE_MANAGER_PROC
            {
                Some(mf_create_dxgi_device_manager)
            } else {
                None
            }
        });
    }

    /// Initializes using a custom DLL/symbol resolver, mirroring `LoadLibraryExA` + `GetProcAddress`.
    pub fn init_with_resolver<F>(&mut self, resolver: F)
    where
        F: FnOnce(&str, &str) -> Option<CreateDxgiDeviceManagerFn>,
    {
        self.fptr_mf_create_dxgi_device_manager =
            resolver(MFPLAT_DLL_NAME, MF_CREATE_DXGI_DEVICE_MANAGER_PROC);
    }

    /// Returns whether D3D device manager creation is available (`vlc_mf_d3d::CanUseD3D`).
    pub fn can_use_d3d(&self) -> bool {
        self.fptr_mf_create_dxgi_device_manager.is_some()
    }

    /// Returns the active DXGI reset token.
    pub fn dxgi_token(&self) -> u32 {
        self.dxgi_token
    }

    /// Returns the active device handle, or `INVALID_HANDLE_VALUE` when inactive.
    pub fn d3d_handle(&self) -> Handle {
        self.d3d_handle
    }

    /// Returns a reference to the active `IMFDXGIDeviceManager`, if bound.
    pub fn dxgi_manager(&self) -> Option<&Arc<dyn ImfDxgiDeviceManager>> {
        self.dxgi_manager.as_ref()
    }

    /// Returns `true` when a DXGI device manager is currently held.
    pub fn is_d3d_active(&self) -> bool {
        self.dxgi_manager.is_some()
    }

    /// Creates and binds the DXGI device manager to the target `IMFTransform` (`vlc_mf_d3d::SetD3D`).
    pub fn set_d3d(
        &mut self,
        logger: Option<&dyn VlcLogger>,
        device: &dyn GraphicsUnknown,
        mft: &dyn ImfTransform,
    ) -> Hresult {
        let Some(create_manager) = self.fptr_mf_create_dxgi_device_manager else {
            vlc_warning(logger, "D3D not supported");
            return E_HANDLE;
        };

        let (token, manager) = match create_manager() {
            Ok(pair) => pair,
            Err(hr) => return hr,
        };
        self.dxgi_token = token;
        self.dxgi_manager = Some(manager);

        let hr = self.bind_device_and_mft(device, mft);
        if succeeded(hr) {
            return S_OK;
        }

        // Cleanup mirroring `error:` in `vlc_mf_d3d::SetD3D`.
        self.cleanup_manager_and_handle();
        hr
    }

    fn bind_device_and_mft(
        &mut self,
        device: &dyn GraphicsUnknown,
        mft: &dyn ImfTransform,
    ) -> Hresult {
        let Some(manager) = self.dxgi_manager.as_ref() else {
            return E_HANDLE;
        };

        let hr = manager.reset_device(device, self.dxgi_token);
        if failed(hr) {
            return hr;
        }

        match manager.open_device_handle() {
            Ok(handle) => {
                self.d3d_handle = handle;
            }
            Err(hr) => return hr,
        }

        mft.process_message(MFT_MESSAGE_SET_D3D_MANAGER, self.dxgi_manager.as_ref())
    }

    fn cleanup_manager_and_handle(&mut self) {
        if let Some(manager) = self.dxgi_manager.take() {
            if self.d3d_handle != INVALID_HANDLE_VALUE {
                let _ = manager.close_device_handle(self.d3d_handle);
                self.d3d_handle = INVALID_HANDLE_VALUE;
            }
        }
    }

    /// Detaches the DXGI device manager from the `IMFTransform` and releases handles (`vlc_mf_d3d::ReleaseD3D`).
    pub fn release_d3d(&mut self, mft: Option<&dyn ImfTransform>) {
        if self.dxgi_manager.is_some() {
            if let Some(transform) = mft {
                let _ = transform.process_message(MFT_MESSAGE_SET_D3D_MANAGER, None);
            }
            self.cleanup_manager_and_handle();
        }
    }
}

/// Base state for hardware-accelerated Media Foundation D3D decoders (`MFHW_d3d`).
pub struct MfHwD3dBase {
    pub vctx_out: Option<Arc<VlcVideoContext>>,
    pub dec_dev: Option<Arc<VlcDecoderDevice>>,
    d3d: VlcMfD3d,
}

impl Default for MfHwD3dBase {
    fn default() -> Self {
        Self::new()
    }
}

impl MfHwD3dBase {
    /// Constructs a new `MfHwD3dBase` and initializes its `VlcMfD3d` helper (`MFHW_d3d::MFHW_d3d`).
    pub fn new() -> Self {
        let mut d3d = VlcMfD3d::new();
        d3d.init();
        Self {
            vctx_out: None,
            dec_dev: None,
            d3d,
        }
    }

    /// Returns an immutable view of the underlying `VlcMfD3d` helper.
    pub fn d3d(&self) -> &VlcMfD3d {
        &self.d3d
    }

    /// Returns a mutable view of the underlying `VlcMfD3d` helper.
    pub fn d3d_mut(&mut self) -> &mut VlcMfD3d {
        &mut self.d3d
    }

    /// Protected `MFHW_d3d::SetD3D` implementation: binds the D3D device to the MFT and holds `dec_dev` on success.
    pub fn set_d3d_with_device(
        &mut self,
        logger: Option<&dyn VlcLogger>,
        dec_dev: Arc<VlcDecoderDevice>,
        device: &dyn GraphicsUnknown,
        mft: &dyn ImfTransform,
    ) -> Hresult {
        let hr = self.d3d.set_d3d(logger, device, mft);
        if succeeded(hr) {
            self.dec_dev = Some(vlc_decoder_device_hold(&dec_dev));
        }
        hr
    }

    /// Releases the D3D manager, output video context, and decoder device (`MFHW_d3d::Release`).
    pub fn release(&mut self, mft: Option<&dyn ImfTransform>) {
        self.d3d.release_d3d(mft);
        vlc_video_context_release(&mut self.vctx_out);
        vlc_decoder_device_release(&mut self.dec_dev);
    }
}

/// Abstract hardware D3D decoder interface corresponding to C++ class `MFHW_d3d`.
pub trait MfHwD3d: Send + Sync {
    fn base(&self) -> &MfHwD3dBase;
    fn base_mut(&mut self) -> &mut MfHwD3dBase;

    fn set_d3d(
        &mut self,
        logger: Option<&dyn VlcLogger>,
        dec_dev: Arc<VlcDecoderDevice>,
        mft: &dyn ImfTransform,
    ) -> Hresult;

    fn release(&mut self, mft: Option<&dyn ImfTransform>) {
        self.base_mut().release(mft);
    }

    fn create_pic_context(
        &mut self,
        logger: Option<&dyn VlcLogger>,
        dxgi_buffer: &dyn ImfDxgiBuffer,
        mft_ref: Arc<dyn VlcMftRef>,
    ) -> Option<Box<dyn PictureContext>>;

    fn setup_video_context(
        &mut self,
        logger: Option<&dyn VlcLogger>,
        dxgi_buffer: &dyn ImfDxgiBuffer,
        fmt_out: &mut EsFormat,
    ) -> Hresult;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct TestLogger {
        messages: Mutex<Vec<(VlcLogLevel, String)>>,
    }

    impl TestLogger {
        fn new() -> Self {
            Self {
                messages: Mutex::new(Vec::new()),
            }
        }

        fn entries(&self) -> Vec<(VlcLogLevel, String)> {
            self.messages.lock().unwrap().clone()
        }
    }

    impl VlcLogger for TestLogger {
        fn log(&self, level: VlcLogLevel, message: &str) {
            self.messages.lock().unwrap().push((level, message.to_owned()));
        }
    }

    struct TestDevice {
        id: u64,
        removed_reason: Hresult,
    }

    impl GraphicsUnknown for TestDevice {
        fn device_id(&self) -> u64 {
            self.id
        }

        fn device_removed_reason(&self) -> Hresult {
            self.removed_reason
        }
    }

    struct TestMft {
        result: Hresult,
        calls: AtomicUsize,
        last_has_manager: Mutex<Option<bool>>,
    }

    impl TestMft {
        fn new(result: Hresult) -> Self {
            Self {
                result,
                calls: AtomicUsize::new(0),
                last_has_manager: Mutex::new(None),
            }
        }
    }

    impl ImfTransform for TestMft {
        fn process_message(
            &self,
            message: MftMessageType,
            d3d_manager: Option<&Arc<dyn ImfDxgiDeviceManager>>,
        ) -> Hresult {
            assert_eq!(message, MFT_MESSAGE_SET_D3D_MANAGER);
            self.calls.fetch_add(1, Ordering::SeqCst);
            *self.last_has_manager.lock().unwrap() = Some(d3d_manager.is_some());
            self.result
        }
    }

    #[test]
    fn test_init_and_can_use_d3d_behavior() {
        let mut helper = VlcMfD3d::new();
        let logger = TestLogger::new();
        let device = TestDevice {
            id: 42,
            removed_reason: S_OK,
        };
        let mft = TestMft::new(S_OK);

        assert!(!helper.can_use_d3d());
        assert_eq!(helper.set_d3d(Some(&logger), &device, &mft), E_HANDLE);
        assert_eq!(
            logger.entries(),
            vec![(VlcLogLevel::Warning, "D3D not supported".to_owned())]
        );

        helper.init_with_resolver(|_, _| None);
        assert!(!helper.can_use_d3d());

        helper.init();
        assert!(helper.can_use_d3d());
    }

    #[test]
    fn test_set_d3d_and_release_d3d_lifecycle() {
        let mut helper = VlcMfD3d::new();
        helper.init();

        let device = TestDevice {
            id: 1001,
            removed_reason: S_OK,
        };
        let mft = TestMft::new(S_OK);

        assert_eq!(helper.set_d3d(None, &device, &mft), S_OK);
        assert!(helper.is_d3d_active());
        assert_ne!(helper.d3d_handle(), INVALID_HANDLE_VALUE);
        assert_eq!(mft.calls.load(Ordering::SeqCst), 1);
        assert_eq!(*mft.last_has_manager.lock().unwrap(), Some(true));

        let manager = Arc::clone(helper.dxgi_manager().expect("manager bound"));
        assert_eq!(manager.test_device(helper.d3d_handle()), S_OK);

        let old_handle = helper.d3d_handle();
        helper.release_d3d(Some(&mft));
        assert!(!helper.is_d3d_active());
        assert_eq!(helper.d3d_handle(), INVALID_HANDLE_VALUE);
        assert_eq!(mft.calls.load(Ordering::SeqCst), 2);
        assert_eq!(*mft.last_has_manager.lock().unwrap(), Some(false));
        assert_eq!(manager.test_device(old_handle), E_HANDLE);

        // Idempotent second release with None MFT
        helper.release_d3d(None);
        assert_eq!(mft.calls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn test_set_d3d_cleans_up_on_mft_or_device_error() {
        let mut helper = VlcMfD3d::new();
        helper.init();

        let device = TestDevice {
            id: 7,
            removed_reason: S_OK,
        };
        let failing_mft = TestMft::new(E_FAIL);
        assert_eq!(helper.set_d3d(None, &device, &failing_mft), E_FAIL);
        assert!(!helper.is_d3d_active());
        assert_eq!(helper.d3d_handle(), INVALID_HANDLE_VALUE);

        let removed_device = TestDevice {
            id: 8,
            removed_reason: E_INVALIDARG,
        };
        let ok_mft = TestMft::new(S_OK);
        assert_eq!(helper.set_d3d(None, &removed_device, &ok_mft), E_INVALIDARG);
        assert!(!helper.is_d3d_active());
        assert_eq!(helper.d3d_handle(), INVALID_HANDLE_VALUE);
        assert_eq!(ok_mft.calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn test_mfhw_d3d_holds_and_releases_device_and_video_context() {
        let mut hw = MfHwD3dBase::new();
        assert!(hw.d3d().can_use_d3d());

        let dec_dev = Arc::new(VlcDecoderDevice::new(55, "D3D11 Adapter"));
        let vctx = Arc::new(VlcVideoContext::new(
            VlcFourcc::from_bytes(*b"DX11"),
            Some(Arc::clone(&dec_dev)),
        ));
        // Strong count for dec_dev is 2 (local + vctx)
        assert_eq!(Arc::strong_count(&dec_dev), 2);

        let device = TestDevice {
            id: 55,
            removed_reason: S_OK,
        };
        let mft = TestMft::new(S_OK);

        assert_eq!(
            hw.set_d3d_with_device(None, Arc::clone(&dec_dev), &device, &mft),
            S_OK
        );
        assert_eq!(Arc::strong_count(&dec_dev), 3);

        hw.vctx_out = Some(vlc_video_context_hold(&vctx));
        assert_eq!(Arc::strong_count(&vctx), 2);

        hw.release(Some(&mft));
        assert!(hw.vctx_out.is_none());
        assert!(hw.dec_dev.is_none());
        assert!(!hw.d3d().is_d3d_active());
        assert_eq!(Arc::strong_count(&vctx), 1);
        assert_eq!(Arc::strong_count(&dec_dev), 2);
        assert_eq!(*mft.last_has_manager.lock().unwrap(), Some(false));
    }
}
