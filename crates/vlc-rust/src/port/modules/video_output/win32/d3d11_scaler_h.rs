//! Direct3D11 VideoProcessor-based output scaling interface.
//!
//! Pure-Rust port of `videolan/vlc` header `modules/video_output/win32/d3d11_scaler.h`.
//!
//! SPDX-License-Identifier: LGPL-2.1-or-later
//! Copyright (C) 2023 Videolabs, VLC authors and VideoLAN
//! Original authors: Chilledheart <hukeyue@hotmail.com>, Steve Lhomme <robux4@videolabs.io>

use crate::prelude::*;

/// Maximum number of shader resource views per DXGI texture set (`DXGI_MAX_SHADER_VIEW`).
pub const DXGI_MAX_SHADER_VIEW: usize = 4;

/// Unknown DXGI format sentinel (`DXGI_FORMAT_UNKNOWN`).
pub const DXGI_FORMAT_UNKNOWN: u32 = 0;

/// GPU PCI vendor IDs used for D3D11 Video Super Resolution capability checks.
pub const GPU_MANUFACTURER_AMD: u32 = 0x1002;
pub const GPU_MANUFACTURER_NVIDIA: u32 = 0x10DE;
pub const GPU_MANUFACTURER_INTEL: u32 = 0x8086;
pub const GPU_MANUFACTURER_MTGPU: u32 = 0x1ED5;

/// Minimum NVIDIA WDDM revision*10000 + build threshold for RTX Video Super Resolution (530+ driver).
pub const NVIDIA_VSR_MIN_WDDM_VERSION: i64 = 153_000;

/// Pure-Rust representation of `d3d_format_t` from `modules/video_chroma/dxgi_fmt.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct D3dFormat {
    pub name: &'static str,
    pub format_texture: u32,
    pub alpha_texture: u32,
    pub fourcc: VlcFourcc,
    pub bits_per_channel: u8,
    pub width_denominator: u8,
    pub height_denominator: u8,
    pub bits_for_alpha: u8,
    pub resource_factor: u8,
    pub resource_format: [u32; DXGI_MAX_SHADER_VIEW],
}

impl Default for D3dFormat {
    fn default() -> Self {
        Self {
            name: "UNKNOWN",
            format_texture: DXGI_FORMAT_UNKNOWN,
            alpha_texture: DXGI_FORMAT_UNKNOWN,
            fourcc: VlcFourcc(0),
            bits_per_channel: 0,
            width_denominator: 1,
            height_denominator: 1,
            bits_for_alpha: 0,
            resource_factor: 1,
            resource_format: [DXGI_FORMAT_UNKNOWN; DXGI_MAX_SHADER_VIEW],
        }
    }
}

/// Pure-Rust representation of `d3d11_device_t` from `modules/video_chroma/d3d11_fmt.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct D3d11Device {
    pub vendor_id: u32,
    pub wddm_revision: i32,
    pub wddm_build: i32,
    pub feature_level: u32,
    pub supports_nvidia_ppe: bool,
}

impl Default for D3d11Device {
    fn default() -> Self {
        Self {
            vendor_id: 0,
            wddm_revision: 0,
            wddm_build: 0,
            feature_level: 0xb000, // D3D_FEATURE_LEVEL_11_0
            supports_nvidia_ppe: false,
        }
    }
}

impl D3d11Device {
    /// Returns whether the device supports D3D11 Video Super Resolution.
    pub fn supports_super_resolution(&self) -> bool {
        match self.vendor_id {
            GPU_MANUFACTURER_NVIDIA => {
                let wddm_version =
                    i64::from(self.wddm_revision) * 10_000 + i64::from(self.wddm_build);
                wddm_version > NVIDIA_VSR_MIN_WDDM_VERSION && self.supports_nvidia_ppe
            }
            GPU_MANUFACTURER_INTEL | GPU_MANUFACTURER_MTGPU | GPU_MANUFACTURER_AMD => true,
            _ => false,
        }
    }
}

/// Pure-Rust representation of `video_format_t` fields used by `d3d11_scaler`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc(0),
            width: 0,
            height: 0,
            x_offset: 0,
            y_offset: 0,
            visible_width: 0,
            visible_height: 0,
            sar_num: 1,
            sar_den: 1,
            frame_rate: 0,
            frame_rate_base: 1,
        }
    }
}

/// Pure-Rust representation of `vout_display_place_t`.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Pure-Rust descriptor modeling an `ID3D11ShaderResourceView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShaderResourceView {
    pub plane_index: usize,
    pub dxgi_format: u32,
    pub width: u32,
    pub height: u32,
}

/// Pure-Rust representation of `picture_sys_d3d11_t` from `modules/video_chroma/d3d11_fmt.h`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PictureSysD3d11 {
    pub slice_index: u32,
    pub width: u32,
    pub height: u32,
    pub dxgi_format: u32,
    pub has_processor_input: bool,
    pub render_src: [Option<ShaderResourceView>; DXGI_MAX_SHADER_VIEW],
}

/// Direct3D11 VideoProcessor-based output scaler state (`struct d3d11_scaler`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct D3d11Scaler {
    usable: bool,
    d3d_fmt: D3dFormat,
    place: VoutDisplayPlace,
    super_res: bool,
    upscaling: bool,
    width: u32,
    height: u32,
    srvs: [Option<ShaderResourceView>; DXGI_MAX_SHADER_VIEW],
    scaled_frames: u64,
}

impl D3d11Scaler {
    /// Returns `true` if the scaler has been configured and is ready to process frames.
    pub fn is_used(&self) -> bool {
        self.usable
    }

    /// Returns `true` if super-resolution upscaling is currently active.
    pub fn is_upscaling(&self) -> bool {
        self.upscaling
    }

    /// Returns the configured output `(width, height)` in pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Returns a reference to the output shader resource views.
    pub fn srvs(&self) -> &[Option<ShaderResourceView>; DXGI_MAX_SHADER_VIEW] {
        &self.srvs
    }

    /// Returns the configured Direct3D output format.
    pub fn format(&self) -> &D3dFormat {
        &self.d3d_fmt
    }

    /// Returns the number of frames successfully scaled by this instance.
    pub fn scaled_frames(&self) -> u64 {
        self.scaled_frames
    }
}

fn align_up_dim(value: u32, denominator: u8) -> u32 {
    let denom = u32::from(denominator.max(1));
    if denom <= 1 {
        return value;
    }
    if denom.is_power_of_two() {
        let mask = denom - 1;
        value.saturating_add(mask) & !mask
    } else {
        let rem = value % denom;
        if rem == 0 {
            value
        } else {
            value.saturating_add(denom - rem)
        }
    }
}

/// Creates a new `D3d11Scaler` (`D3D11_UpscalerCreate`).
pub fn d3d11_upscaler_create(
    device: &D3d11Device,
    chroma: VlcFourcc,
    super_res: bool,
    out_fmt: &mut D3dFormat,
) -> VlcResult<D3d11Scaler> {
    if out_fmt.format_texture == DXGI_FORMAT_UNKNOWN {
        return Err(VlcError::Unsupported(format!(
            "chroma upscale of {chroma} not supported"
        )));
    }

    if super_res && !device.supports_super_resolution() {
        return Err(VlcError::Unsupported(
            "Super Resolution filter not supported on this device".to_string(),
        ));
    }

    Ok(D3d11Scaler {
        usable: false,
        d3d_fmt: out_fmt.clone(),
        place: VoutDisplayPlace::default(),
        super_res,
        upscaling: false,
        width: 0,
        height: 0,
        srvs: Default::default(),
        scaled_frames: 0,
    })
}

/// Releases resources held by the scaler and consumes it (`D3D11_UpscalerDestroy`).
pub fn d3d11_upscaler_destroy(mut scaler: D3d11Scaler) {
    for slot in &mut scaler.srvs {
        *slot = None;
    }
    scaler.usable = false;
    drop(scaler);
}

/// Updates scaler output resolution, placement, and SRVs (`D3D11_UpscalerUpdate`).
pub fn d3d11_upscaler_update(
    scaler: &mut D3d11Scaler,
    device: &D3d11Device,
    fmt: &VideoFormat,
    quad_fmt: &mut VideoFormat,
    display_width: u32,
    display_height: u32,
    video_place: &VoutDisplayPlace,
) -> VlcResult<()> {
    if display_width == 0 || display_height == 0 {
        return Err(VlcError::InvalidArg(
            "display dimensions must be non-zero".to_string(),
        ));
    }

    let out_width = align_up_dim(display_width, scaler.d3d_fmt.width_denominator);
    let out_height = align_up_dim(display_height, scaler.d3d_fmt.height_denominator);

    quad_fmt.x_offset = 0;
    quad_fmt.width = out_width;
    quad_fmt.visible_width = out_width;
    quad_fmt.y_offset = 0;
    quad_fmt.height = out_height;
    quad_fmt.visible_height = out_height;
    quad_fmt.sar_num = 1;
    quad_fmt.sar_den = 1;

    if scaler.width == out_width && scaler.height == out_height && scaler.place == *video_place {
        return Ok(());
    }

    if scaler.super_res && !device.supports_super_resolution() {
        scaler.usable = false;
        return Err(VlcError::Unsupported(
            "Super Resolution filter not supported on device".to_string(),
        ));
    }

    scaler.place = *video_place;
    scaler.usable = false;

    if scaler.width != out_width || scaler.height != out_height {
        scaler.width = out_width;
        scaler.height = out_height;

        for (plane_index, slot) in scaler.srvs.iter_mut().enumerate() {
            let fmt_code = scaler.d3d_fmt.resource_format[plane_index];
            let effective_fmt = if fmt_code != DXGI_FORMAT_UNKNOWN {
                fmt_code
            } else if plane_index == 0 {
                scaler.d3d_fmt.format_texture
            } else {
                DXGI_FORMAT_UNKNOWN
            };

            *slot = if effective_fmt != DXGI_FORMAT_UNKNOWN {
                Some(ShaderResourceView {
                    plane_index,
                    dxgi_format: effective_fmt,
                    width: out_width,
                    height: out_height,
                })
            } else {
                None
            };
        }
    }

    let upscale = scaler.super_res
        && (fmt.visible_width < video_place.width || fmt.visible_height < video_place.height);
    scaler.upscaling = upscale;
    scaler.usable = true;

    Ok(())
}

/// Scales the given input picture using the configured D3D11 scaler (`D3D11_UpscalerScale`).
pub fn d3d11_upscaler_scale(
    scaler: &mut D3d11Scaler,
    pic_sys: &mut PictureSysD3d11,
) -> VlcResult<()> {
    if !scaler.usable {
        return Err(VlcError::Generic(
            "D3D11 scaler is not usable; call d3d11_upscaler_update first".to_string(),
        ));
    }

    if pic_sys.dxgi_format == DXGI_FORMAT_UNKNOWN {
        return Err(VlcError::InvalidArg(
            "input picture has unknown DXGI format".to_string(),
        ));
    }

    if !pic_sys.has_processor_input {
        pic_sys.has_processor_input = true;
    }

    scaler.scaled_frames = scaler.scaled_frames.saturating_add(1);
    Ok(())
}

/// Returns `true` when the scaler is usable (`D3D11_UpscalerUsed`).
pub fn d3d11_upscaler_used(scaler: &D3d11Scaler) -> bool {
    scaler.is_used()
}

/// Copies the scaler's shader resource view descriptors into `srv` (`D3D11_UpscalerGetSRV`).
pub fn d3d11_upscaler_get_srv(
    scaler: &D3d11Scaler,
    srv: &mut [Option<ShaderResourceView>; DXGI_MAX_SHADER_VIEW],
) {
    srv.clone_from_slice(&scaler.srvs);
}

/// Writes the configured output dimensions into `width` and `height` (`D3D11_UpscalerGetSize`).
pub fn d3d11_upscaler_get_size(scaler: &D3d11Scaler, width: &mut u32, height: &mut u32) {
    *width = scaler.width;
    *height = scaler.height;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgba_format() -> D3dFormat {
        D3dFormat {
            name: "R8G8B8A8",
            format_texture: 28, // DXGI_FORMAT_R8G8B8A8_UNORM
            alpha_texture: DXGI_FORMAT_UNKNOWN,
            fourcc: VlcFourcc::from_bytes(*b"RGBA"),
            bits_per_channel: 8,
            width_denominator: 2,
            height_denominator: 2,
            bits_for_alpha: 8,
            resource_factor: 1,
            resource_format: [28, DXGI_FORMAT_UNKNOWN, DXGI_FORMAT_UNKNOWN, DXGI_FORMAT_UNKNOWN],
        }
    }

    #[test]
    fn create_rejects_unknown_format_and_unsupported_super_res() {
        let dev = D3d11Device::default();
        let mut unknown = D3dFormat::default();
        assert!(matches!(
            d3d11_upscaler_create(&dev, VlcFourcc::from_bytes(*b"NV12"), false, &mut unknown),
            Err(VlcError::Unsupported(_))
        ));

        let mut fmt = rgba_format();
        assert!(matches!(
            d3d11_upscaler_create(&dev, VlcFourcc::from_bytes(*b"RGBA"), true, &mut fmt),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn update_aligns_dimensions_populates_srvs_and_toggles_upscaling() {
        let dev = D3d11Device {
            vendor_id: GPU_MANUFACTURER_NVIDIA,
            wddm_revision: 15,
            wddm_build: 3500,
            feature_level: 0xb000,
            supports_nvidia_ppe: true,
        };
        let mut fmt = rgba_format();
        let mut scaler =
            d3d11_upscaler_create(&dev, VlcFourcc::from_bytes(*b"RGBA"), true, &mut fmt)
                .expect("nvidia 530+ device should support super res");
        assert!(!d3d11_upscaler_used(&scaler));

        let src_fmt = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"RGBA"),
            width: 1280,
            height: 720,
            visible_width: 1280,
            visible_height: 720,
            ..VideoFormat::default()
        };
        let mut quad_fmt = VideoFormat::default();
        let place = VoutDisplayPlace {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };

        d3d11_upscaler_update(&mut scaler, &dev, &src_fmt, &mut quad_fmt, 1919, 1079, &place)
            .expect("update should succeed");

        assert!(d3d11_upscaler_used(&scaler));
        assert!(scaler.is_upscaling());
        assert_eq!(quad_fmt.width, 1920);
        assert_eq!(quad_fmt.height, 1080);
        assert_eq!((quad_fmt.sar_num, quad_fmt.sar_den), (1, 1));

        let mut w = 0;
        let mut h = 0;
        d3d11_upscaler_get_size(&scaler, &mut w, &mut h);
        assert_eq!((w, h), (1920, 1080));

        let mut srvs: [Option<ShaderResourceView>; DXGI_MAX_SHADER_VIEW] = Default::default();
        d3d11_upscaler_get_srv(&scaler, &mut srvs);
        assert_eq!(srvs[0].as_ref().map(|s| (s.dxgi_format, s.width, s.height)), Some((28, 1920, 1080)));
        assert!(srvs[1].is_none());

        // Idempotent repeat update with identical aligned dimensions and place.
        d3d11_upscaler_update(&mut scaler, &dev, &src_fmt, &mut quad_fmt, 1919, 1079, &place)
            .expect("no-op update should succeed");
        assert!(d3d11_upscaler_used(&scaler));
    }

    #[test]
    fn scale_requires_usable_scaler_and_tracks_processor_input() {
        let dev = D3d11Device {
            vendor_id: GPU_MANUFACTURER_INTEL,
            ..D3d11Device::default()
        };
        let mut fmt = rgba_format();
        let mut scaler =
            d3d11_upscaler_create(&dev, VlcFourcc::from_bytes(*b"RGBA"), false, &mut fmt)
                .expect("create should succeed");

        let mut pic = PictureSysD3d11 {
            slice_index: 0,
            width: 1280,
            height: 720,
            dxgi_format: 28,
            has_processor_input: false,
            render_src: Default::default(),
        };

        assert!(d3d11_upscaler_scale(&mut scaler, &mut pic).is_err());

        let src_fmt = VideoFormat {
            visible_width: 1280,
            visible_height: 720,
            ..VideoFormat::default()
        };
        let mut quad_fmt = VideoFormat::default();
        let place = VoutDisplayPlace {
            x: 0,
            y: 0,
            width: 1280,
            height: 720,
        };
        d3d11_upscaler_update(&mut scaler, &dev, &src_fmt, &mut quad_fmt, 1280, 720, &place)
            .expect("update should succeed");

        d3d11_upscaler_scale(&mut scaler, &mut pic).expect("scale should succeed");
        assert!(pic.has_processor_input);
        assert_eq!(scaler.scaled_frames(), 1);

        d3d11_upscaler_destroy(scaler);
    }
}
