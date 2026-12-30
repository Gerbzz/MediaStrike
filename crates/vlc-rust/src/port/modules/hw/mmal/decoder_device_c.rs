//! Pure-Rust port of `videolan/vlc` `modules/hw/mmal/decoder_device.c`.
//!
//! Upstream provenance:
//! - File: `modules/hw/mmal/decoder_device.c`
//! - Copyright © 2020 Steve Lhomme <robux4@videolabs.io>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements the Raspberry Pi MMAL hardware decoder device plugin, including
//! VCSM (VideoCore Shared Memory) CMA vs. Legacy initialization probing, cached
//! initialization mode tracking, and decoder device open/close lifecycle.

use std::sync::atomic::{AtomicU8, Ordering};

use crate::prelude::*;

/// Upstream VLC module description string (`set_description(N_("MMAL"))`).
pub const MMAL_MODULE_DESCRIPTION: &str = "MMAL";

/// Upstream VLC module shortcut (`add_shortcut("mmal")`).
pub const MMAL_MODULE_SHORTCUT: &str = "mmal";

/// Upstream VLC decoder device capability priority (`set_callback_dec_device(OpenDecoderDevice, 100)`).
pub const MMAL_DECODER_DEVICE_PRIORITY: i32 = 100;

/// Argument passed to `vcsm_init_ex` when requesting CMA-backed VCSM.
pub const VCSM_INIT_EX_CMA: i32 = 1;

/// Argument passed to `vcsm_init_ex` when requesting Legacy VCSM.
pub const VCSM_INIT_EX_LEGACY: i32 = 0;

/// Default file descriptor argument passed to `vcsm_init_ex`.
pub const VCSM_DEFAULT_FD: i32 = -1;

/// VCSM initialization mode (`vcsm_init_type_t`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VcsmInitType {
    /// VCSM is not initialized (`VCSM_INIT_NONE`).
    #[default]
    None = 0,
    /// Legacy VideoCore Shared Memory mode (`VCSM_INIT_LEGACY`).
    Legacy = 1,
    /// Contiguous Memory Allocator (CMA) VCSM mode (`VCSM_INIT_CMA`).
    Cma = 2,
}

/// C-compatible type alias for [`VcsmInitType`].
pub type vcsm_init_type_t = VcsmInitType;

impl VcsmInitType {
    /// Decodes a raw `u8` discriminator into [`VcsmInitType`].
    pub const fn from_u8(raw: u8) -> Self {
        match raw {
            1 => Self::Legacy,
            2 => Self::Cma,
            _ => Self::None,
        }
    }

    /// Returns the human-readable mode label matching `cma_vcsm_init_str`.
    pub const fn as_str(self) -> Option<&'static str> {
        cma_vcsm_init_str(self)
    }
}

/// Returns the human-readable name for an initialized VCSM mode (`cma_vcsm_init_str`).
///
/// Matches upstream behavior: `"CMA"` for [`VcsmInitType::Cma`], `"Legacy"` for
/// [`VcsmInitType::Legacy`], and `None` if uninitialized (`VCSM_INIT_NONE`).
pub const fn cma_vcsm_init_str(init_mode: VcsmInitType) -> Option<&'static str> {
    match init_mode {
        VcsmInitType::Cma => Some("CMA"),
        VcsmInitType::Legacy => Some("Legacy"),
        VcsmInitType::None => None,
    }
}

/// Preferred mode cache (`static volatile vcsm_init_type_t last_vcsm_type = VCSM_INIT_NONE`).
///
/// Mode transition: `None -> Cma` on FKMS/Pi4, otherwise `Legacy`, preserving
/// the last successful mode for subsequent opens.
static LAST_VCSM_TYPE: AtomicU8 = AtomicU8::new(VcsmInitType::None as u8);

/// Decoder device kind (`enum vlc_decoder_device_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcDecoderDeviceType {
    /// No hardware decoder device (`VLC_DECODER_DEVICE_NONE`).
    #[default]
    None,
    /// Raspberry Pi MMAL decoder device (`VLC_DECODER_DEVICE_MMAL`).
    Mmal,
}

/// Opaque window handle placeholder (`vlc_window_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcWindow {
    pub title: String,
    pub width: u32,
    pub height: u32,
}

/// MMAL decoder device private state (`mmal_decoder_device_t` from `mmal_picture.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MmalDecoderDevice {
    /// `true` when initialized in CMA mode; `false` for legacy MMAL mode.
    pub is_cma: bool,
}

/// C-compatible type alias for [`MmalDecoderDevice`].
pub type mmal_decoder_device_t = MmalDecoderDevice;

/// Decoder device operations descriptor (`struct vlc_decoder_device_operations`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcDecoderDeviceOperations {
    /// Operation identifier for closing the device (`CloseDecoderDevice`).
    pub close_name: &'static str,
}

/// Static operations table matching `mmal_device_ops`.
pub const MMAL_DEVICE_OPS: VlcDecoderDeviceOperations = VlcDecoderDeviceOperations {
    close_name: "CloseDecoderDevice",
};

/// Decoder device instance (`vlc_decoder_device`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcDecoderDevice {
    pub device_type: VlcDecoderDeviceType,
    pub ops: Option<VlcDecoderDeviceOperations>,
    pub sys: Option<MmalDecoderDevice>,
    pub is_open: bool,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

impl VlcDecoderDevice {
    /// Creates a new uninitialized [`VlcDecoderDevice`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Equivalent to `GetMMALDeviceOpaque(vlc_decoder_device *dec_dev)` in `mmal_picture.h`.
    pub fn mmal_opaque(&self) -> Option<&MmalDecoderDevice> {
        if self.device_type != VlcDecoderDeviceType::Mmal {
            return None;
        }
        self.sys.as_ref()
    }

    /// Equivalent to `GetMMALDeviceOpaque` returning a mutable reference.
    pub fn mmal_opaque_mut(&mut self) -> Option<&mut MmalDecoderDevice> {
        if self.device_type != VlcDecoderDeviceType::Mmal {
            return None;
        }
        self.sys.as_mut()
    }
}

/// Helper matching `GetMMALDeviceOpaque` in `mmal_picture.h`.
pub fn get_mmal_device_opaque(device: Option<&VlcDecoderDevice>) -> Option<&MmalDecoderDevice> {
    device.and_then(VlcDecoderDevice::mmal_opaque)
}

/// Abstraction over `bcm_host` and `user-vcsm` platform calls (`bcm_host.h`, `user-vcsm.h`).
pub trait VcsmHostBackend {
    /// Returns `true` if FKMS display/driver mode is active (`bcm_host_is_fkms_active()`).
    fn bcm_host_is_fkms_active(&self) -> bool;

    /// Initializes VCSM (`vcsm_init_ex(want_cma, fd)`), returning `0` on success or negative on failure.
    fn vcsm_init_ex(&mut self, want_cma: i32, fd: i32) -> i32;

    /// Initializes Broadcom host library (`bcm_host_init()`).
    fn bcm_host_init(&mut self);

    /// Tears down VCSM (`vcsm_exit()`).
    fn vcsm_exit(&mut self);

    /// Deinitializes Broadcom host library (`bcm_host_deinit()`).
    fn bcm_host_deinit(&mut self);
}

/// Pure-Rust default host backend when no Raspberry Pi VideoCore kernel driver is attached.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct UnavailableVcsmBackend;

impl VcsmHostBackend for UnavailableVcsmBackend {
    fn bcm_host_is_fkms_active(&self) -> bool {
        false
    }

    fn vcsm_init_ex(&mut self, _want_cma: i32, _fd: i32) -> i32 {
        -1
    }

    fn bcm_host_init(&mut self) {}

    fn vcsm_exit(&mut self) {}

    fn bcm_host_deinit(&mut self) {}
}

/// Configurable pure-Rust VCSM/BCM host model for deterministic verification and host emulation.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SimulatedVcsmBackend {
    pub fkms_active: bool,
    pub cma_supported: bool,
    pub legacy_supported: bool,
    pub vcsm_initialized: bool,
    pub bcm_host_initialized: bool,
    pub init_attempts: Vec<(i32, i32)>,
    pub exit_count: usize,
    pub deinit_count: usize,
}

impl SimulatedVcsmBackend {
    /// Creates a simulated host backend with explicit FKMS, CMA, and Legacy capabilities.
    pub fn new(fkms_active: bool, cma_supported: bool, legacy_supported: bool) -> Self {
        Self {
            fkms_active,
            cma_supported,
            legacy_supported,
            ..Self::default()
        }
    }
}

impl VcsmHostBackend for SimulatedVcsmBackend {
    fn bcm_host_is_fkms_active(&self) -> bool {
        self.fkms_active
    }

    fn vcsm_init_ex(&mut self, want_cma: i32, fd: i32) -> i32 {
        self.init_attempts.push((want_cma, fd));
        let ok = if want_cma != 0 {
            self.cma_supported
        } else {
            self.legacy_supported
        };
        if ok {
            self.vcsm_initialized = true;
            0
        } else {
            -1
        }
    }

    fn bcm_host_init(&mut self) {
        self.bcm_host_initialized = true;
    }

    fn vcsm_exit(&mut self) {
        self.vcsm_initialized = false;
        self.exit_count += 1;
    }

    fn bcm_host_deinit(&mut self) {
        self.bcm_host_initialized = false;
        self.deinit_count += 1;
    }
}

/// Isolated VCSM initialization state holder (mirrors `last_vcsm_type` without global state).
#[derive(Debug, Default)]
pub struct VcsmStateCache {
    last_vcsm_type: AtomicU8,
}

impl VcsmStateCache {
    /// Creates a new cache initialized to [`VcsmInitType::None`].
    pub const fn new() -> Self {
        Self {
            last_vcsm_type: AtomicU8::new(VcsmInitType::None as u8),
        }
    }

    /// Returns the currently cached [`VcsmInitType`].
    pub fn last_type(&self) -> VcsmInitType {
        VcsmInitType::from_u8(self.last_vcsm_type.load(Ordering::Relaxed))
    }

    /// Resets the cached [`VcsmInitType`] to [`VcsmInitType::None`].
    pub fn reset(&self) {
        self.last_vcsm_type
            .store(VcsmInitType::None as u8, Ordering::Relaxed);
    }

    /// Runs `cma_vcsm_init()` against `backend`, updating this cache.
    pub fn cma_vcsm_init<B: VcsmHostBackend + ?Sized>(&self, backend: &mut B) -> VcsmInitType {
        cma_vcsm_init_with_cache(&self.last_vcsm_type, backend)
    }

    /// Opens an MMAL decoder device against `backend`, updating this cache.
    pub fn open_decoder_device<B: VcsmHostBackend + ?Sized>(
        &self,
        device: &mut VlcDecoderDevice,
        window: Option<&VlcWindow>,
        backend: &mut B,
    ) -> VlcResult<()> {
        open_decoder_device_with_cache(&self.last_vcsm_type, device, window, backend)
    }
}

fn cma_vcsm_init_with_cache<B: VcsmHostBackend + ?Sized>(
    cache: &AtomicU8,
    backend: &mut B,
) -> VcsmInitType {
    let mut rv = VcsmInitType::None;
    // We don't bother locking - taking a copy here should be good enough.
    let mut try_type = VcsmInitType::from_u8(cache.load(Ordering::Relaxed));

    if try_type == VcsmInitType::None {
        try_type = if backend.bcm_host_is_fkms_active() {
            VcsmInitType::Cma
        } else {
            VcsmInitType::Legacy
        };
    }

    if try_type == VcsmInitType::Cma {
        if backend.vcsm_init_ex(VCSM_INIT_EX_CMA, VCSM_DEFAULT_FD) == 0 {
            rv = VcsmInitType::Cma;
        } else if backend.vcsm_init_ex(VCSM_INIT_EX_LEGACY, VCSM_DEFAULT_FD) == 0 {
            rv = VcsmInitType::Legacy;
        }
    } else if backend.vcsm_init_ex(VCSM_INIT_EX_LEGACY, VCSM_DEFAULT_FD) == 0 {
        rv = VcsmInitType::Legacy;
    } else if backend.vcsm_init_ex(VCSM_INIT_EX_CMA, VCSM_DEFAULT_FD) == 0 {
        rv = VcsmInitType::Cma;
    }

    // Just in case this affects vcsm init, call bcm_host_init after vcsm_init_ex.
    if rv != VcsmInitType::None {
        backend.bcm_host_init();
    }

    cache.store(rv as u8, Ordering::Relaxed);
    rv
}

fn open_decoder_device_with_cache<B: VcsmHostBackend + ?Sized>(
    cache: &AtomicU8,
    device: &mut VlcDecoderDevice,
    _window: Option<&VlcWindow>,
    backend: &mut B,
) -> VlcResult<()> {
    let vcsm_init_type = cma_vcsm_init_with_cache(cache, backend);
    if vcsm_init_type == VcsmInitType::None {
        let err_msg = "VCSM init failed".to_string();
        device.errors.push(err_msg.clone());
        return Err(VlcError::Generic(err_msg));
    }

    let sys = MmalDecoderDevice {
        is_cma: vcsm_init_type == VcsmInitType::Cma,
    };

    device.ops = Some(MMAL_DEVICE_OPS);
    device.sys = Some(sys);
    device.device_type = VlcDecoderDeviceType::Mmal;
    device.is_open = true;

    if let Some(mode_str) = cma_vcsm_init_str(vcsm_init_type) {
        device
            .warnings
            .push(format!("VCSM init succeeded: {mode_str}"));
    }

    Ok(())
}

/// Initializes VCSM using the process-wide `last_vcsm_type` cache (`cma_vcsm_init`).
pub fn cma_vcsm_init<B: VcsmHostBackend + ?Sized>(backend: &mut B) -> VcsmInitType {
    cma_vcsm_init_with_cache(&LAST_VCSM_TYPE, backend)
}

/// Tears down VCSM and `bcm_host` (`cma_vcsm_exit`).
pub fn cma_vcsm_exit<B: VcsmHostBackend + ?Sized>(backend: &mut B) {
    backend.vcsm_exit();
    // Does nothing in older firmware, kept in case bcm_host_deinit gains cleanup.
    backend.bcm_host_deinit();
}

/// Closes an MMAL decoder device (`CloseDecoderDevice`).
pub fn close_decoder_device<B: VcsmHostBackend + ?Sized>(
    device: &mut VlcDecoderDevice,
    backend: &mut B,
) {
    cma_vcsm_exit(backend);
    device.is_open = false;
    device.ops = None;
    device.sys = None;
    device.device_type = VlcDecoderDeviceType::None;
}

/// Opens an MMAL decoder device using the process-wide `last_vcsm_type` cache (`OpenDecoderDevice`).
pub fn open_decoder_device<B: VcsmHostBackend + ?Sized>(
    device: &mut VlcDecoderDevice,
    window: Option<&VlcWindow>,
    backend: &mut B,
) -> VlcResult<()> {
    open_decoder_device_with_cache(&LAST_VCSM_TYPE, device, window, backend)
}

/// Returns the current value of the global `last_vcsm_type` cache.
pub fn last_vcsm_init_type() -> VcsmInitType {
    VcsmInitType::from_u8(LAST_VCSM_TYPE.load(Ordering::Relaxed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vcsm_init_str_and_module_constants() {
        assert_eq!(MMAL_MODULE_DESCRIPTION, "MMAL");
        assert_eq!(MMAL_MODULE_SHORTCUT, "mmal");
        assert_eq!(MMAL_DECODER_DEVICE_PRIORITY, 100);
        assert_eq!(cma_vcsm_init_str(VcsmInitType::Cma), Some("CMA"));
        assert_eq!(cma_vcsm_init_str(VcsmInitType::Legacy), Some("Legacy"));
        assert_eq!(cma_vcsm_init_str(VcsmInitType::None), None);
        assert_eq!(VcsmInitType::from_u8(2), VcsmInitType::Cma);
        assert_eq!(VcsmInitType::from_u8(99), VcsmInitType::None);
    }

    #[test]
    fn fkms_prefers_cma_and_falls_back_to_legacy() {
        let cache = VcsmStateCache::new();
        let mut backend = SimulatedVcsmBackend::new(true, false, true);
        let mut device = VlcDecoderDevice::new();

        cache
            .open_decoder_device(&mut device, None, &mut backend)
            .expect("legacy fallback should succeed");

        assert_eq!(
            backend.init_attempts,
            vec![
                (VCSM_INIT_EX_CMA, VCSM_DEFAULT_FD),
                (VCSM_INIT_EX_LEGACY, VCSM_DEFAULT_FD),
            ]
        );
        assert!(backend.vcsm_initialized);
        assert!(backend.bcm_host_initialized);
        assert_eq!(cache.last_type(), VcsmInitType::Legacy);
        assert!(device.is_open);
        assert_eq!(device.device_type, VlcDecoderDeviceType::Mmal);
        assert_eq!(device.ops, Some(MMAL_DEVICE_OPS));
        assert_eq!(
            get_mmal_device_opaque(Some(&device)),
            Some(&MmalDecoderDevice { is_cma: false })
        );
        assert_eq!(device.warnings, vec!["VCSM init succeeded: Legacy"]);

        close_decoder_device(&mut device, &mut backend);
        assert!(!device.is_open);
        assert!(!backend.vcsm_initialized);
        assert!(!backend.bcm_host_initialized);
        assert_eq!(backend.exit_count, 1);
        assert_eq!(backend.deinit_count, 1);
        assert_eq!(get_mmal_device_opaque(Some(&device)), None);
    }

    #[test]
    fn non_fkms_prefers_legacy_and_falls_back_to_cma_then_caches_cma() {
        let cache = VcsmStateCache::new();
        let mut backend = SimulatedVcsmBackend::new(false, true, false);
        let mut device = VlcDecoderDevice::new();

        cache
            .open_decoder_device(&mut device, Some(&VlcWindow::default()), &mut backend)
            .expect("CMA fallback should succeed");

        assert_eq!(
            backend.init_attempts,
            vec![
                (VCSM_INIT_EX_LEGACY, VCSM_DEFAULT_FD),
                (VCSM_INIT_EX_CMA, VCSM_DEFAULT_FD),
            ]
        );
        assert_eq!(cache.last_type(), VcsmInitType::Cma);
        assert_eq!(
            device.mmal_opaque(),
            Some(&MmalDecoderDevice { is_cma: true })
        );
        assert_eq!(device.warnings, vec!["VCSM init succeeded: CMA"]);

        close_decoder_device(&mut device, &mut backend);
        backend.init_attempts.clear();

        // Second open reuses cached Cma preference directly without retrying Legacy first.
        cache
            .open_decoder_device(&mut device, None, &mut backend)
            .expect("cached CMA should succeed on first try");
        assert_eq!(
            backend.init_attempts,
            vec![(VCSM_INIT_EX_CMA, VCSM_DEFAULT_FD)]
        );
    }

    #[test]
    fn open_fails_when_vcsm_unavailable() {
        let cache = VcsmStateCache::new();
        let mut backend = UnavailableVcsmBackend;
        let mut device = VlcDecoderDevice::new();

        let err = cache
            .open_decoder_device(&mut device, None, &mut backend)
            .expect_err("unavailable VCSM must fail");

        assert_eq!(err, VlcError::Generic("VCSM init failed".to_string()));
        assert!(!device.is_open);
        assert_eq!(device.device_type, VlcDecoderDeviceType::None);
        assert_eq!(device.errors, vec!["VCSM init failed"]);
        assert_eq!(cache.last_type(), VcsmInitType::None);
    }
}
