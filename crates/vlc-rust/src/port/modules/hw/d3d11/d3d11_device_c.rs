//! Pure-Rust port of `videolan/vlc` `modules/hw/d3d11/d3d11_device.c`.
//!
//! Upstream provenance:
//! - File: `modules/hw/d3d11/d3d11_device.c` (D3D11 decoder device from external `ID3D11DeviceContext`)
//! - Copyright (C) 2019 VLC authors, VideoLAN and VideoLabs
//! - Author: Steve Lhomme <robux4@ycbcr.xyz>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::any::Any;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::prelude::*;

/// D3D feature level 11.0 (`D3D_FEATURE_LEVEL_11_0` = `0xb000`).
pub const D3D_FEATURE_LEVEL_11_0: u32 = 0xb000;

/// Decoder hardware device type (`enum vlc_decoder_device_type` from `include/vlc_codec.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcDecoderDeviceType {
    Vaapi,
    Vdpau,
    Dxva2,
    D3d11Va,
    VideoToolbox,
    AWindow,
    Nvdec,
    Mmal,
    GstDecode,
}

/// WDDM driver version tuple (`struct wddm_version` from `d3d11_fmt.h`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct WddmVersion {
    pub wddm: i32,
    pub d3d_features: i32,
    pub revision: i32,
    pub build: i32,
}

/// Minimal safe representation of a VLC window (`vlc_window_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcWindow {
    pub id: u64,
    pub title: String,
}

/// Safe pure-Rust representation of `d3d11_device_t` (`modules/video_chroma/d3d11_fmt.h`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct D3d11Device {
    pub d3d_device_id: u64,
    pub d3d_context_id: u64,
    pub mutex_owner: bool,
    pub context_mutex_id: Option<u64>,
    pub wddm: WddmVersion,
    pub feature_level: u32,
    pub vendor_id: u32,
    pub device_id: u32,
    pub adapter_description: String,
}

/// Safe pure-Rust representation of `d3d11_decoder_device_t` (`modules/video_chroma/d3d11_fmt.h`).
#[derive(Debug, Clone)]
pub struct D3d11DecoderDevice {
    pub d3d_dev: D3d11Device,
    pub hw_decoding: bool,
    pub forced: bool,
    release_counter: Option<Arc<AtomicUsize>>,
}

impl D3d11DecoderDevice {
    /// Creates a new `D3d11DecoderDevice` wrapping the underlying `D3d11Device`.
    pub fn new(d3d_dev: D3d11Device, hw_decoding: bool, forced: bool) -> Self {
        Self {
            d3d_dev,
            hw_decoding,
            forced,
            release_counter: None,
        }
    }

    /// Attaches an optional release counter used to observe `D3D11_ReleaseDevice` invocations.
    pub fn with_release_counter(mut self, counter: Arc<AtomicUsize>) -> Self {
        self.release_counter = Some(counter);
        self
    }

    /// Releases resources held by this decoder device (`D3D11_ReleaseDevice`).
    pub fn release(self) {
        if let Some(counter) = self.release_counter {
            counter.fetch_add(1, Ordering::SeqCst);
        }
    }
}

/// Operations table for a decoder device (`struct vlc_decoder_device_operations`).
#[derive(Copy, Clone)]
pub struct VlcDecoderDeviceOperations {
    pub close: fn(&mut VlcDecoderDevice),
}

/// Safe pure-Rust representation of `vlc_decoder_device` (`include/vlc_codec.h`).
pub struct VlcDecoderDevice {
    pub ops: Option<&'static VlcDecoderDeviceOperations>,
    pub sys: Option<Box<dyn Any + Send + Sync>>,
    pub device_type: Option<VlcDecoderDeviceType>,
    pub opaque: Option<D3d11DecoderDevice>,
}

impl Default for VlcDecoderDevice {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcDecoderDevice {
    /// Allocates an uninitialized decoder device context.
    pub fn new() -> Self {
        Self {
            ops: None,
            sys: None,
            device_type: None,
            opaque: None,
        }
    }

    /// Invokes the registered `close` operation if present and resets `ops`.
    pub fn close(&mut self) {
        if let Some(ops) = self.ops.take() {
            (ops.close)(self);
        }
    }
}

/// Abstraction for `D3D11_CreateDevice` / `D3D11_ReleaseDevice` (`d3d11_fmt.h`).
pub trait D3d11DeviceCreator {
    fn create_device(
        &mut self,
        device: &VlcDecoderDevice,
        hw_decoding: bool,
        forced: bool,
    ) -> Option<D3d11DecoderDevice>;

    fn release_device(&mut self, dec_device: D3d11DecoderDevice) {
        dec_device.release();
    }
}

/// Default pure-Rust `D3D11_CreateDevice` implementation.
#[derive(Debug, Clone)]
pub struct DefaultD3d11DeviceCreator {
    pub allow_unforced: bool,
    pub allow_forced: bool,
    pub feature_level: u32,
    pub release_counter: Option<Arc<AtomicUsize>>,
}

impl Default for DefaultD3d11DeviceCreator {
    fn default() -> Self {
        Self {
            allow_unforced: true,
            allow_forced: true,
            feature_level: D3D_FEATURE_LEVEL_11_0,
            release_counter: None,
        }
    }
}

impl D3d11DeviceCreator for DefaultD3d11DeviceCreator {
    fn create_device(
        &mut self,
        _device: &VlcDecoderDevice,
        hw_decoding: bool,
        forced: bool,
    ) -> Option<D3d11DecoderDevice> {
        let allowed = if forced {
            self.allow_forced
        } else {
            self.allow_unforced
        };
        if !allowed {
            return None;
        }

        let dev = D3d11Device {
            d3d_device_id: 1,
            d3d_context_id: 1,
            mutex_owner: true,
            context_mutex_id: Some(1),
            wddm: WddmVersion::default(),
            feature_level: self.feature_level,
            vendor_id: 0,
            device_id: 0,
            adapter_description: "Pure-Rust D3D11 Virtual Device".to_string(),
        };
        let mut dec_device = D3d11DecoderDevice::new(dev, hw_decoding, forced);
        if let Some(counter) = &self.release_counter {
            dec_device = dec_device.with_release_counter(Arc::clone(counter));
        }
        Some(dec_device)
    }
}

/// Mirrors `D3D11CloseDecoderDevice(vlc_decoder_device *device)`.
pub fn d3d11_close_decoder_device(device: &mut VlcDecoderDevice) {
    if let Some(dec_device) = device.opaque.take() {
        d3d11_release_device(dec_device);
    }
}

/// Mirrors `D3D11_ReleaseDevice(d3d11_decoder_device_t *)`.
pub fn d3d11_release_device(dec_device: D3d11DecoderDevice) {
    dec_device.release();
}

/// Mirrors `static const struct vlc_decoder_device_operations d3d11_dev_ops`.
pub static D3D11_DEV_OPS: VlcDecoderDeviceOperations = VlcDecoderDeviceOperations {
    close: d3d11_close_decoder_device,
};

/// Mirrors `D3D11OpenDecoderDevice(vlc_decoder_device *device, bool forced, vlc_window_t *wnd)`
/// using an explicit [`D3d11DeviceCreator`] backend.
pub fn d3d11_open_decoder_device_with<C: D3d11DeviceCreator>(
    device: &mut VlcDecoderDevice,
    forced: bool,
    wnd: Option<&VlcWindow>,
    creator: &mut C,
) -> VlcResult<()> {
    let _ = wnd;

    let dec_device = creator
        .create_device(device, true /* is_d3d11_opaque(chroma) */, forced)
        .ok_or_else(|| VlcError::Generic("D3D11_CreateDevice failed".to_string()))?;

    device.ops = Some(&D3D11_DEV_OPS);
    device.opaque = Some(dec_device);
    device.device_type = Some(VlcDecoderDeviceType::D3d11Va);
    device.sys = None;

    Ok(())
}

/// Mirrors `D3D11OpenDecoderDeviceW8(vlc_decoder_device *device, vlc_window_t *wnd)`
/// with a custom [`D3d11DeviceCreator`].
pub fn d3d11_open_decoder_device_w8_with<C: D3d11DeviceCreator>(
    device: &mut VlcDecoderDevice,
    wnd: Option<&VlcWindow>,
    creator: &mut C,
) -> VlcResult<()> {
    d3d11_open_decoder_device_with(device, false, wnd, creator)
}

/// Mirrors `D3D11OpenDecoderDeviceAny(vlc_decoder_device *device, vlc_window_t *wnd)`
/// with a custom [`D3d11DeviceCreator`].
pub fn d3d11_open_decoder_device_any_with<C: D3d11DeviceCreator>(
    device: &mut VlcDecoderDevice,
    wnd: Option<&VlcWindow>,
    creator: &mut C,
) -> VlcResult<()> {
    d3d11_open_decoder_device_with(device, true, wnd, creator)
}

/// Mirrors `D3D11OpenDecoderDeviceW8(vlc_decoder_device *device, vlc_window_t *wnd)`.
pub fn d3d11_open_decoder_device_w8(
    device: &mut VlcDecoderDevice,
    wnd: Option<&VlcWindow>,
) -> VlcResult<()> {
    let mut creator = DefaultD3d11DeviceCreator::default();
    d3d11_open_decoder_device_w8_with(device, wnd, &mut creator)
}

/// Mirrors `D3D11OpenDecoderDeviceAny(vlc_decoder_device *device, vlc_window_t *wnd)`.
pub fn d3d11_open_decoder_device_any(
    device: &mut VlcDecoderDevice,
    wnd: Option<&VlcWindow>,
) -> VlcResult<()> {
    let mut creator = DefaultD3d11DeviceCreator::default();
    d3d11_open_decoder_device_any_with(device, wnd, &mut creator)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_w8_sets_unforced_d3d11va_and_closes_cleanly() {
        let releases = Arc::new(AtomicUsize::new(0));
        let mut creator = DefaultD3d11DeviceCreator {
            release_counter: Some(Arc::clone(&releases)),
            ..Default::default()
        };
        let mut device = VlcDecoderDevice::new();
        device.sys = Some(Box::new(42_u32));

        let res = d3d11_open_decoder_device_w8_with(&mut device, None, &mut creator);
        assert!(res.is_ok());
        assert_eq!(device.device_type, Some(VlcDecoderDeviceType::D3d11Va));
        assert!(device.ops.is_some());
        assert!(device.sys.is_none());

        let opaque = device.opaque.as_ref().expect("opaque device must be populated");
        assert!(opaque.hw_decoding);
        assert!(!opaque.forced);

        device.close();
        assert!(device.ops.is_none());
        assert!(device.opaque.is_none());
        assert_eq!(releases.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn open_any_passes_forced_true_and_ignores_window() {
        let mut creator = DefaultD3d11DeviceCreator {
            allow_unforced: false,
            allow_forced: true,
            ..Default::default()
        };
        let wnd = VlcWindow {
            id: 99,
            title: "TestWindow".to_string(),
        };

        let mut w8_dev = VlcDecoderDevice::new();
        let w8_err = d3d11_open_decoder_device_w8_with(&mut w8_dev, Some(&wnd), &mut creator)
            .expect_err("unforced open should fail when allow_unforced is false");
        assert!(matches!(w8_err, VlcError::Generic(_)));
        assert!(w8_dev.ops.is_none());
        assert!(w8_dev.opaque.is_none());
        assert!(w8_dev.device_type.is_none());

        let mut any_dev = VlcDecoderDevice::new();
        d3d11_open_decoder_device_any_with(&mut any_dev, Some(&wnd), &mut creator)
            .expect("forced open should succeed when allow_forced is true");
        assert_eq!(any_dev.device_type, Some(VlcDecoderDeviceType::D3d11Va));
        assert!(any_dev.opaque.as_ref().is_some_and(|d| d.forced && d.hw_decoding));
    }

    #[test]
    fn default_entry_points_succeed_and_release() {
        let mut dev_w8 = VlcDecoderDevice::new();
        assert!(d3d11_open_decoder_device_w8(&mut dev_w8, None).is_ok());
        assert_eq!(dev_w8.device_type, Some(VlcDecoderDeviceType::D3d11Va));
        assert!(dev_w8.opaque.as_ref().is_some_and(|d| !d.forced));
        dev_w8.close();
        assert!(dev_w8.opaque.is_none());

        let mut dev_any = VlcDecoderDevice::new();
        assert!(d3d11_open_decoder_device_any(&mut dev_any, None).is_ok());
        assert_eq!(dev_any.device_type, Some(VlcDecoderDeviceType::D3d11Va));
        assert!(dev_any.opaque.as_ref().is_some_and(|d| d.forced));
        dev_any.close();
        assert!(dev_any.opaque.is_none());
    }
}
