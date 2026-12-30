//! Direct3D11 VideoProcessor-based HDR tonemapping interface.
//!
//! Pure-Rust port of `videolan/vlc` header `modules/video_output/win32/d3d11_tonemap.h`.
//!
//! SPDX-License-Identifier: LGPL-2.1-or-later
//! Copyright (C) 2024 Videolabs, VLC authors and VideoLAN
//! Original author: Steve Lhomme <robux4@videolabs.io>

use crate::prelude::*;

/// Maximum number of shader resource views per DXGI texture set (`DXGI_MAX_SHADER_VIEW`).
pub const DXGI_MAX_SHADER_VIEW: usize = 4;

/// Index for the primary resource/texture with a known DXGI format (`KNOWN_DXGI_INDEX`).
pub const KNOWN_DXGI_INDEX: usize = 0;

/// Unknown DXGI format sentinel (`DXGI_FORMAT_UNKNOWN`).
pub const DXGI_FORMAT_UNKNOWN: u32 = 0;

/// DXGI 10-bit RGBA output format used for tonemapped frames (`DXGI_FORMAT_R10G10B10A2_UNORM`).
pub const DXGI_FORMAT_R10G10B10A2_UNORM: u32 = 24;

/// NVIDIA PCI vendor ID (`GPU_MANUFACTURER_NVIDIA`).
pub const GPU_MANUFACTURER_NVIDIA: u32 = 0x10DE;

/// Minimum NVIDIA WDDM `revision * 10000 + build` threshold for True HDR (545+ driver).
pub const NVIDIA_TRUE_HDR_MIN_WDDM_VERSION: i64 = 154_500;

/// NVIDIA True HDR VideoProcessor stream extension method identifier (`kStreamExtensionMethodTrueHDR`).
pub const NVIDIA_STREAM_EXTENSION_METHOD_TRUE_HDR: u32 = 0x3;

/// NVIDIA True HDR stream extension version (`TrueHDRVersion4`).
pub const NVIDIA_TRUE_HDR_VERSION: u32 = 4;

/// D3D11 opaque 4:2:0 8-bpc chroma (`VLC_CODEC_D3D11_OPAQUE`).
pub const VLC_CODEC_D3D11_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DX11");

/// D3D11 opaque 4:2:0 10-bpc chroma (`VLC_CODEC_D3D11_OPAQUE_10B`).
pub const VLC_CODEC_D3D11_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"DX10");

/// D3D11 opaque RGBA chroma (`VLC_CODEC_D3D11_OPAQUE_RGBA`).
pub const VLC_CODEC_D3D11_OPAQUE_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"DXRG");

/// D3D11 opaque BGRA chroma (`VLC_CODEC_D3D11_OPAQUE_BGRA`).
pub const VLC_CODEC_D3D11_OPAQUE_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"DAGR");

/// D3D11 opaque 4:2:0 8-bpc with extra alpha plane (`VLC_CODEC_D3D11_OPAQUE_ALPHA`).
pub const VLC_CODEC_D3D11_OPAQUE_ALPHA: VlcFourcc = VlcFourcc::from_bytes(*b"DA11");

/// Win32/DXGI GUID representation (`GUID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

/// NVIDIA True HDR VideoProcessor stream extension GUID (`kNvidiaTrueHDRInterfaceGUID`).
pub const NVIDIA_TRUE_HDR_INTERFACE_GUID: Guid = Guid {
    data1: 0xfdd6_2bb4,
    data2: 0x620b,
    data3: 0x4fd7,
    data4: [0x9a, 0xb3, 0x1e, 0x59, 0xd0, 0xd5, 0x44, 0xb3],
};

/// Returns `true` if `chroma` is an opaque Direct3D11 surface format (`is_d3d11_opaque`).
pub const fn is_d3d11_opaque(chroma: VlcFourcc) -> bool {
    chroma.0 == VLC_CODEC_D3D11_OPAQUE.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_10B.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_RGBA.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_BGRA.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_ALPHA.0
}

/// Video transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef,
    Linear,
    Srgb,
    Bt470Bg,
    Bt470M,
    Bt709,
    SmpteSt2084,
    Smpte240,
    Hlg,
}

impl VideoTransferFunc {
    /// Returns `true` when the transfer function is already HDR (PQ / ST 2084 or HLG).
    pub const fn is_hdr(self) -> bool {
        matches!(self, Self::SmpteSt2084 | Self::Hlg)
    }
}

/// Pure-Rust representation of `video_format_t` fields used by `d3d11_tonemap`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub transfer: VideoTransferFunc,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc(0),
            width: 0,
            height: 0,
            frame_rate: 0,
            frame_rate_base: 1,
            transfer: VideoTransferFunc::Undef,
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
    pub supports_true_hdr_extension: bool,
}

impl Default for D3d11Device {
    fn default() -> Self {
        Self {
            vendor_id: 0,
            wddm_revision: 0,
            wddm_build: 0,
            feature_level: 0xb000, // D3D_FEATURE_LEVEL_11_0
            supports_true_hdr_extension: false,
        }
    }
}

impl D3d11Device {
    /// Computes the combined WDDM driver version (`WDDM.revision * 10000 + WDDM.build`).
    pub fn wddm_driver_version(&self) -> i64 {
        i64::from(self.wddm_revision) * 10_000 + i64::from(self.wddm_build)
    }

    /// Returns `true` if the device is an NVIDIA 545+ adapter supporting the True HDR extension.
    pub fn supports_nvidia_true_hdr(&self) -> bool {
        self.vendor_id == GPU_MANUFACTURER_NVIDIA
            && self.wddm_driver_version() >= NVIDIA_TRUE_HDR_MIN_WDDM_VERSION
            && self.supports_true_hdr_extension
    }
}

/// NVIDIA True HDR stream extension payload passed to `VideoProcessorSetStreamExtension`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct NvidiaTrueHdrStreamExtension {
    pub version: u32,
    pub method: u32,
    pub enable: bool,
}

impl Default for NvidiaTrueHdrStreamExtension {
    fn default() -> Self {
        Self {
            version: NVIDIA_TRUE_HDR_VERSION,
            method: NVIDIA_STREAM_EXTENSION_METHOD_TRUE_HDR,
            enable: true,
        }
    }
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
    pub has_processor_output: bool,
    pub render_src: [Option<ShaderResourceView>; DXGI_MAX_SHADER_VIEW],
}

/// Direct3D11 VideoProcessor-based HDR tonemapper state (`struct d3d11_tonemapper`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct D3d11Tonemapper {
    width: u32,
    height: u32,
    frame_rate: u32,
    frame_rate_base: u32,
    output_format: u32,
    true_hdr_enabled: bool,
    stream_extension: NvidiaTrueHdrStreamExtension,
    picsys: PictureSysD3d11,
    processed_frames: u64,
}

impl D3d11Tonemapper {
    /// Returns the configured tonemapped output `(width, height)` in pixels.
    pub const fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Returns the configured input/output frame rate `(numerator, denominator)`.
    pub const fn frame_rate(&self) -> (u32, u32) {
        (self.frame_rate, self.frame_rate_base)
    }

    /// Returns the output DXGI texture format (`DXGI_FORMAT_R10G10B10A2_UNORM`).
    pub const fn output_format(&self) -> u32 {
        self.output_format
    }

    /// Returns `true` if the NVIDIA True HDR VideoProcessor stream extension is enabled.
    pub const fn is_true_hdr_enabled(&self) -> bool {
        self.true_hdr_enabled
    }

    /// Returns the stream extension configuration applied to stream 0.
    pub const fn stream_extension(&self) -> NvidiaTrueHdrStreamExtension {
        self.stream_extension
    }

    /// Returns the number of frames processed through `d3d11_tonemapper_process`.
    pub const fn processed_frames(&self) -> u64 {
        self.processed_frames
    }
}

/// Creates a new `D3d11Tonemapper` (`D3D11_TonemapperCreate`).
pub fn d3d11_tonemapper_create(
    device: &D3d11Device,
    input: &VideoFormat,
) -> VlcResult<D3d11Tonemapper> {
    if !is_d3d11_opaque(input.chroma) {
        return Err(VlcError::Unsupported(
            "VideoProcessor tone mapping not supported by CPU formats".to_string(),
        ));
    }

    if input.transfer.is_hdr() {
        return Err(VlcError::Unsupported(
            "source video is already in HDR".to_string(),
        ));
    }

    if input.width == 0 || input.height == 0 {
        return Err(VlcError::InvalidArg(
            "input video dimensions must be non-zero".to_string(),
        ));
    }

    if device.vendor_id != GPU_MANUFACTURER_NVIDIA
        || device.wddm_driver_version() < NVIDIA_TRUE_HDR_MIN_WDDM_VERSION
    {
        return Err(VlcError::Unsupported(
            "D3D11 tonemapper requires an NVIDIA 545+ WDDM driver".to_string(),
        ));
    }

    if !device.supports_true_hdr_extension {
        return Err(VlcError::Unsupported(
            "NVIDIA True HDR VideoProcessor extension is not supported".to_string(),
        ));
    }

    let output_format = DXGI_FORMAT_R10G10B10A2_UNORM;
    let srv = ShaderResourceView {
        plane_index: KNOWN_DXGI_INDEX,
        dxgi_format: output_format,
        width: input.width,
        height: input.height,
    };

    let mut render_src: [Option<ShaderResourceView>; DXGI_MAX_SHADER_VIEW] = Default::default();
    render_src[KNOWN_DXGI_INDEX] = Some(srv);

    let picsys = PictureSysD3d11 {
        slice_index: 0,
        width: input.width,
        height: input.height,
        dxgi_format: output_format,
        has_processor_input: false,
        has_processor_output: true,
        render_src,
    };

    Ok(D3d11Tonemapper {
        width: input.width,
        height: input.height,
        frame_rate: input.frame_rate,
        frame_rate_base: input.frame_rate_base,
        output_format,
        true_hdr_enabled: true,
        stream_extension: NvidiaTrueHdrStreamExtension::default(),
        picsys,
        processed_frames: 0,
    })
}

/// Releases resources held by a `D3d11Tonemapper` (`D3D11_TonemapperDestroy`).
pub fn d3d11_tonemapper_destroy(mut tonemapper: D3d11Tonemapper) {
    for slot in &mut tonemapper.picsys.render_src {
        *slot = None;
    }
    tonemapper.picsys.has_processor_output = false;
    tonemapper.true_hdr_enabled = false;
    drop(tonemapper);
}

/// Processes an input D3D11 picture through the tonemapping VideoProcessor (`D3D11_TonemapperProcess`).
pub fn d3d11_tonemapper_process(
    tonemapper: &mut D3d11Tonemapper,
    input: &mut PictureSysD3d11,
) -> VlcResult<()> {
    if !tonemapper.picsys.has_processor_output {
        return Err(VlcError::Generic(
            "D3D11 tonemapper output view is not initialized".to_string(),
        ));
    }

    if input.dxgi_format == DXGI_FORMAT_UNKNOWN {
        return Err(VlcError::InvalidArg(
            "input picture has unknown DXGI format".to_string(),
        ));
    }

    if !input.has_processor_input {
        input.has_processor_input = true;
    }

    tonemapper.processed_frames = tonemapper.processed_frames.saturating_add(1);
    Ok(())
}

/// Returns a shared reference to the tonemapper's output picture descriptor (`D3D11_TonemapperGetOutput`).
pub fn d3d11_tonemapper_get_output(tonemapper: &D3d11Tonemapper) -> &PictureSysD3d11 {
    &tonemapper.picsys
}

/// Returns a mutable reference to the tonemapper's output picture descriptor.
pub fn d3d11_tonemapper_get_output_mut(tonemapper: &mut D3d11Tonemapper) -> &mut PictureSysD3d11 {
    &mut tonemapper.picsys
}

/// Compatibility alias for C `D3D11_TonemapperCreate`.
#[allow(non_snake_case)]
pub fn D3D11_TonemapperCreate(
    device: &D3d11Device,
    input: &VideoFormat,
) -> VlcResult<D3d11Tonemapper> {
    d3d11_tonemapper_create(device, input)
}

/// Compatibility alias for C `D3D11_TonemapperDestroy`.
#[allow(non_snake_case)]
pub fn D3D11_TonemapperDestroy(tonemapper: D3d11Tonemapper) {
    d3d11_tonemapper_destroy(tonemapper);
}

/// Compatibility alias for C `D3D11_TonemapperProcess`.
#[allow(non_snake_case)]
pub fn D3D11_TonemapperProcess(
    tonemapper: &mut D3d11Tonemapper,
    input: &mut PictureSysD3d11,
) -> VlcResult<()> {
    d3d11_tonemapper_process(tonemapper, input)
}

/// Compatibility alias for C `D3D11_TonemapperGetOutput`.
#[allow(non_snake_case)]
pub fn D3D11_TonemapperGetOutput(tonemapper: &D3d11Tonemapper) -> &PictureSysD3d11 {
    d3d11_tonemapper_get_output(tonemapper)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nvidia_545_device() -> D3d11Device {
        D3d11Device {
            vendor_id: GPU_MANUFACTURER_NVIDIA,
            wddm_revision: 15,
            wddm_build: 4500,
            feature_level: 0xb000,
            supports_true_hdr_extension: true,
        }
    }

    fn sdr_d3d11_format() -> VideoFormat {
        VideoFormat {
            chroma: VLC_CODEC_D3D11_OPAQUE,
            width: 1920,
            height: 1080,
            frame_rate: 60,
            frame_rate_base: 1,
            transfer: VideoTransferFunc::Bt709,
        }
    }

    #[test]
    fn opaque_chroma_detection_matches_d3d11_formats() {
        assert!(is_d3d11_opaque(VLC_CODEC_D3D11_OPAQUE));
        assert!(is_d3d11_opaque(VLC_CODEC_D3D11_OPAQUE_10B));
        assert!(is_d3d11_opaque(VLC_CODEC_D3D11_OPAQUE_RGBA));
        assert!(is_d3d11_opaque(VLC_CODEC_D3D11_OPAQUE_BGRA));
        assert!(is_d3d11_opaque(VLC_CODEC_D3D11_OPAQUE_ALPHA));

        assert!(!is_d3d11_opaque(VlcFourcc::from_bytes(*b"NV12")));
        assert!(!is_d3d11_opaque(VlcFourcc::from_bytes(*b"I420")));
    }

    #[test]
    fn create_rejects_cpu_hdr_and_unsupported_adapters() {
        let dev = nvidia_545_device();

        let cpu_fmt = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"NV12"),
            ..sdr_d3d11_format()
        };
        assert!(matches!(
            d3d11_tonemapper_create(&dev, &cpu_fmt),
            Err(VlcError::Unsupported(_))
        ));

        let hdr_pq = VideoFormat {
            transfer: VideoTransferFunc::SmpteSt2084,
            ..sdr_d3d11_format()
        };
        assert!(matches!(
            d3d11_tonemapper_create(&dev, &hdr_pq),
            Err(VlcError::Unsupported(_))
        ));

        let hdr_hlg = VideoFormat {
            transfer: VideoTransferFunc::Hlg,
            ..sdr_d3d11_format()
        };
        assert!(matches!(
            d3d11_tonemapper_create(&dev, &hdr_hlg),
            Err(VlcError::Unsupported(_))
        ));

        let old_nvidia = D3d11Device {
            wddm_build: 4499,
            ..nvidia_545_device()
        };
        assert!(matches!(
            d3d11_tonemapper_create(&old_nvidia, &sdr_d3d11_format()),
            Err(VlcError::Unsupported(_))
        ));

        let non_nvidia = D3d11Device {
            vendor_id: 0x8086,
            ..nvidia_545_device()
        };
        assert!(matches!(
            d3d11_tonemapper_create(&non_nvidia, &sdr_d3d11_format()),
            Err(VlcError::Unsupported(_))
        ));

        let no_ext = D3d11Device {
            supports_true_hdr_extension: false,
            ..nvidia_545_device()
        };
        assert!(matches!(
            d3d11_tonemapper_create(&no_ext, &sdr_d3d11_format()),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn tonemapper_lifecycle_creates_10bit_output_and_processes_frames() {
        let dev = nvidia_545_device();
        let fmt = sdr_d3d11_format();

        let mut tonemapper =
            D3D11_TonemapperCreate(&dev, &fmt).expect("NVIDIA 545+ SDR opaque should succeed");

        assert_eq!(tonemapper.size(), (1920, 1080));
        assert_eq!(tonemapper.frame_rate(), (60, 1));
        assert_eq!(tonemapper.output_format(), DXGI_FORMAT_R10G10B10A2_UNORM);
        assert!(tonemapper.is_true_hdr_enabled());
        assert_eq!(
            tonemapper.stream_extension(),
            NvidiaTrueHdrStreamExtension {
                version: NVIDIA_TRUE_HDR_VERSION,
                method: NVIDIA_STREAM_EXTENSION_METHOD_TRUE_HDR,
                enable: true,
            }
        );

        let out = D3D11_TonemapperGetOutput(&tonemapper);
        assert!(out.has_processor_output);
        assert_eq!(out.dxgi_format, DXGI_FORMAT_R10G10B10A2_UNORM);
        assert_eq!(
            out.render_src[KNOWN_DXGI_INDEX]
                .as_ref()
                .map(|s| (s.plane_index, s.dxgi_format, s.width, s.height)),
            Some((0, DXGI_FORMAT_R10G10B10A2_UNORM, 1920, 1080))
        );
        assert!(out.render_src[1].is_none());

        let mut input_pic = PictureSysD3d11 {
            slice_index: 2,
            width: 1920,
            height: 1080,
            dxgi_format: 103, // DXGI_FORMAT_NV12
            has_processor_input: false,
            has_processor_output: false,
            render_src: Default::default(),
        };

        D3D11_TonemapperProcess(&mut tonemapper, &mut input_pic)
            .expect("processing valid D3D11 picture should succeed");
        assert!(input_pic.has_processor_input);
        assert_eq!(tonemapper.processed_frames(), 1);

        D3D11_TonemapperDestroy(tonemapper);
    }

    #[test]
    fn process_rejects_unknown_dxgi_format() {
        let dev = nvidia_545_device();
        let fmt = sdr_d3d11_format();
        let mut tonemapper = d3d11_tonemapper_create(&dev, &fmt).expect("create should succeed");

        let mut bad_pic = PictureSysD3d11::default();
        assert!(matches!(
            d3d11_tonemapper_process(&mut tonemapper, &mut bad_pic),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(tonemapper.processed_frames(), 0);
    }
}
