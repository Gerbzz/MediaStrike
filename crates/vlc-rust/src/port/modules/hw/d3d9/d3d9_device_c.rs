//! Pure-Rust port of `videolan/vlc` `modules/hw/d3d9/d3d9_device.c`.
//!
//! Upstream provenance:
//! - File: `modules/hw/d3d9/d3d9_device.c` ("D3D9 decoder device from external IDirect3DDevice9")
//! - Copyright © 2019 VLC authors, VideoLAN and VideoLabs
//! - Author: Steve Lhomme <robux4@ycbcr.xyz>
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`) /
//!   compatible with `GPL-2.0-or-later`
//!
//! Provides the D3D9 / DXVA2 `vlc_decoder_device` lifecycle entry points
//! (`D3D9OpenDecoderDevice`, `D3D9CloseDecoderDevice`, and `D3D9_DEV_OPS`).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::prelude::*;

/// Decoder hardware device type (`enum vlc_decoder_device_type` from `include/vlc_codec.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcDecoderDeviceType {
    #[default]
    Vaapi,
    Vdpau,
    Dxva2,
    D3d11va,
    VideoToolbox,
    AWindow,
    Nvdec,
    Mmal,
    GstDecode,
}

/// Alias matching upstream `enum vlc_decoder_device_type`.
pub type vlc_decoder_device_type = VlcDecoderDeviceType;

/// Upstream constant `VLC_DECODER_DEVICE_DXVA2`.
pub const VLC_DECODER_DEVICE_DXVA2: VlcDecoderDeviceType = VlcDecoderDeviceType::Dxva2;

/// Pure-Rust representation of `d3d9_handle_t` (`modules/video_chroma/d3d9_fmt.h`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3d9Handle {
    pub use_ex: bool,
    pub initialized: bool,
}

/// Pure-Rust representation of `d3d9_device_t` (`modules/video_chroma/d3d9_fmt.h`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3d9Device {
    pub adapter_id: u32,
    pub use_ex: bool,
    pub vendor_id: u32,
    pub device_id: u32,
}

/// Pure-Rust representation of `d3d9_decoder_device_t` (`modules/video_chroma/d3d9_fmt.h`).
#[derive(Debug, Clone)]
pub struct D3d9DecoderDevice {
    pub hd3d: D3d9Handle,
    pub d3ddev: D3d9Device,
    pub released: bool,
    release_counter: Option<Arc<AtomicUsize>>,
}

/// Alias matching upstream `d3d9_decoder_device_t`.
pub type d3d9_decoder_device_t = D3d9DecoderDevice;

impl D3d9DecoderDevice {
    /// Creates a new D3D9 decoder device descriptor for `adapter_id`.
    pub fn new(adapter_id: u32, use_ex: bool) -> Self {
        Self {
            hd3d: D3d9Handle {
                use_ex,
                initialized: true,
            },
            d3ddev: D3d9Device {
                adapter_id,
                use_ex,
                vendor_id: 0,
                device_id: 0,
            },
            released: false,
            release_counter: None,
        }
    }

    /// Attaches an atomic release counter for deterministic lifecycle observation.
    pub fn with_release_counter(mut self, counter: Arc<AtomicUsize>) -> Self {
        self.release_counter = Some(counter);
        self
    }
}

/// Minimal pure-Rust window handle placeholder (`vlc_window_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcWindow {
    pub width: u32,
    pub height: u32,
    pub title: String,
}

/// Alias matching upstream `vlc_window_t`.
pub type vlc_window_t = VlcWindow;

/// Operations table (`struct vlc_decoder_device_operations` from `include/vlc_codec.h`).
#[derive(Debug, Copy, Clone)]
pub struct VlcDecoderDeviceOperations {
    pub close: Option<fn(&mut VlcDecoderDevice)>,
}

/// Alias matching upstream `struct vlc_decoder_device_operations`.
pub type vlc_decoder_device_operations = VlcDecoderDeviceOperations;

/// Pure-Rust decoder hardware device context (`vlc_decoder_device` from `include/vlc_codec.h`).
#[derive(Debug, Clone)]
pub struct VlcDecoderDevice {
    pub ops: Option<&'static VlcDecoderDeviceOperations>,
    pub sys: Option<VlcValue>,
    pub device_type: VlcDecoderDeviceType,
    pub opaque: Option<D3d9DecoderDevice>,
    pub adapter_id: u32,
    pub use_ex: bool,
    pub d3d9_available: bool,
    release_counter: Option<Arc<AtomicUsize>>,
}

/// Alias matching upstream `vlc_decoder_device`.
pub type vlc_decoder_device = VlcDecoderDevice;

impl Default for VlcDecoderDevice {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcDecoderDevice {
    /// Creates an uninitialized `VlcDecoderDevice` ready for an open callback.
    pub fn new() -> Self {
        Self {
            ops: None,
            sys: None,
            device_type: VlcDecoderDeviceType::default(),
            opaque: None,
            adapter_id: 0,
            use_ex: true,
            d3d9_available: true,
            release_counter: None,
        }
    }

    /// Configures whether D3D9 device creation succeeds during `D3D9OpenDecoderDevice`.
    pub fn with_d3d9_available(mut self, available: bool) -> Self {
        self.d3d9_available = available;
        self
    }

    /// Configures an optional release counter propagated to created `D3d9DecoderDevice`s.
    pub fn with_release_counter(mut self, counter: Arc<AtomicUsize>) -> Self {
        self.release_counter = Some(counter);
        self
    }

    /// Invokes the configured `ops.close` callback if present.
    pub fn close(&mut self) {
        if let Some(close_fn) = self.ops.and_then(|ops| ops.close) {
            close_fn(self);
        }
    }
}

/// Creates a `D3d9DecoderDevice` for the given `VlcDecoderDevice` (`D3D9_CreateDevice`).
pub fn D3D9_CreateDevice(device: &VlcDecoderDevice) -> Option<D3d9DecoderDevice> {
    if !device.d3d9_available {
        return None;
    }
    let mut dec_device = D3d9DecoderDevice::new(device.adapter_id, device.use_ex);
    if let Some(counter) = &device.release_counter {
        dec_device = dec_device.with_release_counter(Arc::clone(counter));
    }
    Some(dec_device)
}

/// Releases a `D3d9DecoderDevice` (`D3D9_ReleaseDevice`).
pub fn D3D9_ReleaseDevice(mut dec_device: D3d9DecoderDevice) {
    dec_device.hd3d.initialized = false;
    dec_device.released = true;
    if let Some(counter) = &dec_device.release_counter {
        counter.fetch_add(1, Ordering::SeqCst);
    }
}

/// Closes a D3D9 decoder device (`D3D9CloseDecoderDevice` in `modules/hw/d3d9/d3d9_device.c`).
pub fn D3D9CloseDecoderDevice(device: &mut VlcDecoderDevice) {
    if let Some(dec_device) = device.opaque.take() {
        D3D9_ReleaseDevice(dec_device);
    }
    device.ops = None;
}

/// Static operations table (`d3d9_dev_ops` in `modules/hw/d3d9/d3d9_device.c`).
pub static D3D9_DEV_OPS: VlcDecoderDeviceOperations = VlcDecoderDeviceOperations {
    close: Some(D3D9CloseDecoderDevice),
};

/// Opens a D3D9 decoder device (`D3D9OpenDecoderDevice` in `modules/hw/d3d9/d3d9_device.c`).
pub fn D3D9OpenDecoderDevice(
    device: &mut VlcDecoderDevice,
    wnd: Option<&VlcWindow>,
) -> VlcResult<()> {
    let _ = wnd;

    let dec_device = D3D9_CreateDevice(device)
        .ok_or_else(|| VlcError::Generic("failed to create D3D9 decoder device".to_string()))?;

    device.ops = Some(&D3D9_DEV_OPS);
    device.opaque = Some(dec_device);
    device.device_type = VLC_DECODER_DEVICE_DXVA2;
    device.sys = None;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_and_close_d3d9_decoder_device() {
        let releases = Arc::new(AtomicUsize::new(0));
        let mut device = VlcDecoderDevice::new().with_release_counter(Arc::clone(&releases));
        device.sys = Some(VlcValue::Int(42));
        device.adapter_id = 1;

        let wnd = VlcWindow {
            width: 1280,
            height: 720,
            title: "VLC D3D9".to_string(),
        };

        D3D9OpenDecoderDevice(&mut device, Some(&wnd)).expect("D3D9 open should succeed");
        assert!(device.ops.is_some());
        assert_eq!(device.device_type, VLC_DECODER_DEVICE_DXVA2);
        assert!(device.sys.is_none());

        let dec = device.opaque.as_ref().expect("opaque D3D9 device must be set");
        assert_eq!(dec.d3ddev.adapter_id, 1);
        assert!(dec.hd3d.initialized);
        assert!(!dec.released);
        assert_eq!(releases.load(Ordering::SeqCst), 0);

        device.close();
        assert!(device.opaque.is_none());
        assert!(device.ops.is_none());
        assert_eq!(releases.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn open_fails_with_generic_error_when_device_creation_returns_none() {
        let mut device = VlcDecoderDevice::new().with_d3d9_available(false);
        device.sys = Some(VlcValue::Bool(true));

        let err = D3D9OpenDecoderDevice(&mut device, None).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert!(device.ops.is_none());
        assert!(device.opaque.is_none());
        assert_ne!(device.device_type, VLC_DECODER_DEVICE_DXVA2);
        assert_eq!(device.sys, Some(VlcValue::Bool(true)));
    }

    #[test]
    fn close_without_opaque_is_safe_noop() {
        let mut device = VlcDecoderDevice::new();
        D3D9CloseDecoderDevice(&mut device);
        assert!(device.opaque.is_none());
        assert!(device.ops.is_none());
    }
}
