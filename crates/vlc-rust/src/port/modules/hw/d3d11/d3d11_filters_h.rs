//! Pure-Rust port of `videolan/vlc` `modules/hw/d3d11/d3d11_filters.h`.
//!
//! Upstream provenance:
//! - Source file: `modules/hw/d3d11/d3d11_filters.h`
//! - Copyright © 2017 VLC authors, VideoLAN and VideoLabs (Author: Steve Lhomme)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later) as distributed by VideoLAN.
//!
//! Declares the pure-Rust module callback contracts, symbol metadata, and
//! self-contained context descriptors corresponding to the D3D11 hardware
//! filter, chroma/surface converter, block decoder, and decoder-device
//! entry points declared in `d3d11_filters.h`.

use std::collections::HashMap;

use crate::prelude::*;

/// Upstream C symbol name for `D3D11OpenDeinterlace`.
pub const SYMBOL_D3D11_OPEN_DEINTERLACE: &str = "D3D11OpenDeinterlace";
/// Upstream C symbol name for `D3D11OpenConverter`.
pub const SYMBOL_D3D11_OPEN_CONVERTER: &str = "D3D11OpenConverter";
/// Upstream C symbol name for `D3D11OpenCPUConverter`.
pub const SYMBOL_D3D11_OPEN_CPU_CONVERTER: &str = "D3D11OpenCPUConverter";
/// Upstream C symbol name for `D3D11OpenBlockDecoder`.
pub const SYMBOL_D3D11_OPEN_BLOCK_DECODER: &str = "D3D11OpenBlockDecoder";
/// Upstream C symbol name for `D3D11CloseBlockDecoder`.
pub const SYMBOL_D3D11_CLOSE_BLOCK_DECODER: &str = "D3D11CloseBlockDecoder";
/// Upstream C symbol name for `D3D11OpenDecoderDeviceW8`.
pub const SYMBOL_D3D11_OPEN_DECODER_DEVICE_W8: &str = "D3D11OpenDecoderDeviceW8";
/// Upstream C symbol name for `D3D11OpenDecoderDeviceAny`.
pub const SYMBOL_D3D11_OPEN_DECODER_DEVICE_ANY: &str = "D3D11OpenDecoderDeviceAny";

/// All seven callback symbols exported by `modules/hw/d3d11/d3d11_filters.h`.
pub const UPSTREAM_CALLBACK_SYMBOLS: [&str; 7] = [
    SYMBOL_D3D11_OPEN_DEINTERLACE,
    SYMBOL_D3D11_OPEN_CONVERTER,
    SYMBOL_D3D11_OPEN_CPU_CONVERTER,
    SYMBOL_D3D11_OPEN_BLOCK_DECODER,
    SYMBOL_D3D11_CLOSE_BLOCK_DECODER,
    SYMBOL_D3D11_OPEN_DECODER_DEVICE_W8,
    SYMBOL_D3D11_OPEN_DECODER_DEVICE_ANY,
];

/// FourCC for D3D11 opaque 8-bit GPU video surface (`DX11`).
pub const VLC_CODEC_D3D11_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DX11");
/// FourCC for D3D11 opaque 10-bit GPU video surface (`DX10`).
pub const VLC_CODEC_D3D11_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"DX10");
/// FourCC for D3D11 opaque RGBA GPU video surface (`DXRG`).
pub const VLC_CODEC_D3D11_OPAQUE_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"DXRG");
/// FourCC for D3D11 opaque BGRA GPU video surface (`DXBG`).
pub const VLC_CODEC_D3D11_OPAQUE_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"DXBG");

/// Returns `true` if `fourcc` identifies a D3D11 opaque GPU surface format.
#[must_use]
pub const fn is_d3d11_opaque_fourcc(fourcc: VlcFourcc) -> bool {
    matches!(
        fourcc.0,
        x if x == VLC_CODEC_D3D11_OPAQUE.0
            || x == VLC_CODEC_D3D11_OPAQUE_10B.0
            || x == VLC_CODEC_D3D11_OPAQUE_RGBA.0
            || x == VLC_CODEC_D3D11_OPAQUE_BGRA.0
    )
}

/// Identifies each callback entry point declared in `d3d11_filters.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum D3D11FilterEntrypoint {
    OpenDeinterlace,
    OpenConverter,
    OpenCpuConverter,
    OpenBlockDecoder,
    CloseBlockDecoder,
    OpenDecoderDeviceW8,
    OpenDecoderDeviceAny,
}

impl D3D11FilterEntrypoint {
    /// Returns the exact upstream C function symbol name.
    #[must_use]
    pub const fn upstream_symbol(self) -> &'static str {
        match self {
            Self::OpenDeinterlace => SYMBOL_D3D11_OPEN_DEINTERLACE,
            Self::OpenConverter => SYMBOL_D3D11_OPEN_CONVERTER,
            Self::OpenCpuConverter => SYMBOL_D3D11_OPEN_CPU_CONVERTER,
            Self::OpenBlockDecoder => SYMBOL_D3D11_OPEN_BLOCK_DECODER,
            Self::CloseBlockDecoder => SYMBOL_D3D11_CLOSE_BLOCK_DECODER,
            Self::OpenDecoderDeviceW8 => SYMBOL_D3D11_OPEN_DECODER_DEVICE_W8,
            Self::OpenDecoderDeviceAny => SYMBOL_D3D11_OPEN_DECODER_DEVICE_ANY,
        }
    }

    /// Parses an upstream C function symbol name into its enum variant.
    #[must_use]
    pub fn from_upstream_symbol(symbol: &str) -> Option<Self> {
        match symbol {
            SYMBOL_D3D11_OPEN_DEINTERLACE => Some(Self::OpenDeinterlace),
            SYMBOL_D3D11_OPEN_CONVERTER => Some(Self::OpenConverter),
            SYMBOL_D3D11_OPEN_CPU_CONVERTER => Some(Self::OpenCpuConverter),
            SYMBOL_D3D11_OPEN_BLOCK_DECODER => Some(Self::OpenBlockDecoder),
            SYMBOL_D3D11_CLOSE_BLOCK_DECODER => Some(Self::CloseBlockDecoder),
            SYMBOL_D3D11_OPEN_DECODER_DEVICE_W8 => Some(Self::OpenDecoderDeviceW8),
            SYMBOL_D3D11_OPEN_DECODER_DEVICE_ANY => Some(Self::OpenDecoderDeviceAny),
            _ => None,
        }
    }
}

/// Active role assigned to a D3D11 filter instance after opening.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum D3D11FilterRole {
    Deinterlace,
    GpuConverter,
    CpuConverter,
}

/// Video format description corresponding to the video slice of `filter_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3D11VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub interlaced: bool,
    pub frame_rate: VlcRational,
}

impl D3D11VideoFormat {
    /// Creates a new video format descriptor with default frame rate (`0/1`).
    #[must_use]
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            interlaced: false,
            frame_rate: VlcRational::new(0, 1),
        }
    }

    /// Validates that dimensions and chroma are usable for filter setup.
    pub fn validate(&self) -> VlcResult<()> {
        if self.width == 0 || self.height == 0 {
            return Err(VlcError::InvalidArg(
                "video filter dimensions must be non-zero".to_string(),
            ));
        }
        if self.chroma.0 == 0 {
            return Err(VlcError::InvalidArg(
                "video filter chroma FourCC must be non-zero".to_string(),
            ));
        }
        Ok(())
    }
}

/// Self-contained safe representation of VLC's `filter_t` for D3D11 filters.
#[derive(Debug, Clone, PartialEq)]
pub struct D3D11FilterContext {
    pub fmt_in: D3D11VideoFormat,
    pub fmt_out: D3D11VideoFormat,
    pub allow_sysmem_fallback: bool,
    pub options: HashMap<String, VlcValue>,
    pub active_role: Option<D3D11FilterRole>,
}

impl D3D11FilterContext {
    /// Constructs a filter context from input and output video formats.
    #[must_use]
    pub fn new(fmt_in: D3D11VideoFormat, fmt_out: D3D11VideoFormat) -> Self {
        Self {
            fmt_in,
            fmt_out,
            allow_sysmem_fallback: false,
            options: HashMap::new(),
            active_role: None,
        }
    }
}

/// Self-contained safe representation of VLC's `vlc_object_t` for block decoder hooks.
#[derive(Debug, Clone, PartialEq)]
pub struct D3D11ObjectContext {
    pub object_name: String,
    pub properties: HashMap<String, VlcValue>,
    pub block_decoder_open: bool,
}

impl D3D11ObjectContext {
    /// Creates an inactive object context with the given object name.
    #[must_use]
    pub fn new(object_name: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
            properties: HashMap::new(),
            block_decoder_open: false,
        }
    }
}

/// Self-contained safe representation of VLC's `vlc_window_t` passed to decoder-device open hooks.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3D11WindowContext {
    pub window_id: u64,
    pub width: u32,
    pub height: u32,
    pub supports_d3d11_swapchain: bool,
}

impl D3D11WindowContext {
    /// Creates a window descriptor.
    #[must_use]
    pub const fn new(window_id: u64, width: u32, height: u32) -> Self {
        Self {
            window_id,
            width,
            height,
            supports_d3d11_swapchain: true,
        }
    }
}

/// Decoder device mode selected by `D3D11OpenDecoderDeviceW8` vs `D3D11OpenDecoderDeviceAny`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum D3D11DecoderDeviceProfile {
    /// Windows 8+ (`D3D11OpenDecoderDeviceW8`): prefers modern DXGI/D3D11 video decoding.
    Windows8Plus,
    /// Any supported Windows version (`D3D11OpenDecoderDeviceAny`): permits fallback paths.
    AnyWindows,
}

/// Self-contained safe representation of VLC's `vlc_decoder_device` for D3D11.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3D11DecoderDevice {
    pub adapter_index: u32,
    pub profile: Option<D3D11DecoderDeviceProfile>,
    pub attached_window_id: Option<u64>,
    pub supports_video_processor: bool,
}

impl Default for D3D11DecoderDevice {
    fn default() -> Self {
        Self {
            adapter_index: 0,
            profile: None,
            attached_window_id: None,
            supports_video_processor: true,
        }
    }
}

/// Trait mirroring the seven callback declarations in `modules/hw/d3d11/d3d11_filters.h`.
pub trait D3D11FiltersCallbacks {
    /// Mirrors `int D3D11OpenDeinterlace(filter_t *);`.
    fn d3d11_open_deinterlace(&mut self, filter: &mut D3D11FilterContext) -> VlcResult<()>;

    /// Mirrors `int D3D11OpenConverter(filter_t *);`.
    fn d3d11_open_converter(&mut self, filter: &mut D3D11FilterContext) -> VlcResult<()>;

    /// Mirrors `int D3D11OpenCPUConverter(filter_t *);`.
    fn d3d11_open_cpu_converter(&mut self, filter: &mut D3D11FilterContext) -> VlcResult<()>;

    /// Mirrors `int D3D11OpenBlockDecoder(vlc_object_t *);`.
    fn d3d11_open_block_decoder(&mut self, obj: &mut D3D11ObjectContext) -> VlcResult<()>;

    /// Mirrors `void D3D11CloseBlockDecoder(vlc_object_t *);`.
    fn d3d11_close_block_decoder(&mut self, obj: &mut D3D11ObjectContext);

    /// Mirrors `int D3D11OpenDecoderDeviceW8(vlc_decoder_device *, vlc_window_t *);`.
    fn d3d11_open_decoder_device_w8(
        &mut self,
        device: &mut D3D11DecoderDevice,
        window: Option<&D3D11WindowContext>,
    ) -> VlcResult<()>;

    /// Mirrors `int D3D11OpenDecoderDeviceAny(vlc_decoder_device *, vlc_window_t *);`.
    fn d3d11_open_decoder_device_any(
        &mut self,
        device: &mut D3D11DecoderDevice,
        window: Option<&D3D11WindowContext>,
    ) -> VlcResult<()>;
}

/// Pure-Rust implementation of the `d3d11_filters.h` callback contract for
/// capability validation, state transitions, and surface routing.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3D11FilterDriver {
    pub windows8_or_newer: bool,
    pub open_block_decoders: usize,
}

impl Default for D3D11FilterDriver {
    fn default() -> Self {
        Self {
            windows8_or_newer: true,
            open_block_decoders: 0,
        }
    }
}

impl D3D11FilterDriver {
    /// Creates a new driver instance with explicit OS capability flag.
    #[must_use]
    pub const fn new(windows8_or_newer: bool) -> Self {
        Self {
            windows8_or_newer,
            open_block_decoders: 0,
        }
    }

    fn open_decoder_device_with_profile(
        &self,
        device: &mut D3D11DecoderDevice,
        window: Option<&D3D11WindowContext>,
        profile: D3D11DecoderDeviceProfile,
    ) -> VlcResult<()> {
        if profile == D3D11DecoderDeviceProfile::Windows8Plus && !self.windows8_or_newer {
            return Err(VlcError::Unsupported(
                "D3D11OpenDecoderDeviceW8 requires Windows 8 or newer".to_string(),
            ));
        }
        if let Some(win) = window {
            if !win.supports_d3d11_swapchain && profile == D3D11DecoderDeviceProfile::Windows8Plus {
                return Err(VlcError::Unsupported(
                    "window does not support D3D11 swapchain".to_string(),
                ));
            }
            device.attached_window_id = Some(win.window_id);
        } else {
            device.attached_window_id = None;
        }
        device.profile = Some(profile);
        Ok(())
    }
}

impl D3D11FiltersCallbacks for D3D11FilterDriver {
    fn d3d11_open_deinterlace(&mut self, filter: &mut D3D11FilterContext) -> VlcResult<()> {
        filter.fmt_in.validate()?;
        filter.fmt_out.validate()?;

        if !is_d3d11_opaque_fourcc(filter.fmt_in.chroma)
            || filter.fmt_in.chroma != filter.fmt_out.chroma
        {
            return Err(VlcError::Unsupported(format!(
                "D3D11 deinterlace requires matching D3D11 opaque formats (in={}, out={})",
                filter.fmt_in.chroma, filter.fmt_out.chroma
            )));
        }
        if filter.fmt_in.width != filter.fmt_out.width
            || filter.fmt_in.height != filter.fmt_out.height
        {
            return Err(VlcError::InvalidArg(
                "D3D11 deinterlace input and output dimensions must match".to_string(),
            ));
        }

        filter.fmt_out.interlaced = false;
        filter.active_role = Some(D3D11FilterRole::Deinterlace);
        Ok(())
    }

    fn d3d11_open_converter(&mut self, filter: &mut D3D11FilterContext) -> VlcResult<()> {
        filter.fmt_in.validate()?;
        filter.fmt_out.validate()?;

        if !is_d3d11_opaque_fourcc(filter.fmt_in.chroma)
            && !is_d3d11_opaque_fourcc(filter.fmt_out.chroma)
        {
            return Err(VlcError::Unsupported(
                "D3D11 GPU converter requires at least one D3D11 opaque surface format"
                    .to_string(),
            ));
        }

        filter.active_role = Some(D3D11FilterRole::GpuConverter);
        Ok(())
    }

    fn d3d11_open_cpu_converter(&mut self, filter: &mut D3D11FilterContext) -> VlcResult<()> {
        filter.fmt_in.validate()?;
        filter.fmt_out.validate()?;

        let in_opaque = is_d3d11_opaque_fourcc(filter.fmt_in.chroma);
        let out_opaque = is_d3d11_opaque_fourcc(filter.fmt_out.chroma);
        if in_opaque == out_opaque {
            return Err(VlcError::Unsupported(
                "D3D11 CPU converter requires one GPU opaque surface and one CPU surface"
                    .to_string(),
            ));
        }

        filter.active_role = Some(D3D11FilterRole::CpuConverter);
        Ok(())
    }

    fn d3d11_open_block_decoder(&mut self, obj: &mut D3D11ObjectContext) -> VlcResult<()> {
        if obj.object_name.is_empty() {
            return Err(VlcError::InvalidArg(
                "block decoder object name must not be empty".to_string(),
            ));
        }
        if obj.block_decoder_open {
            return Err(VlcError::Generic(
                "D3D11 block decoder is already open".to_string(),
            ));
        }
        obj.block_decoder_open = true;
        self.open_block_decoders += 1;
        Ok(())
    }

    fn d3d11_close_block_decoder(&mut self, obj: &mut D3D11ObjectContext) {
        if obj.block_decoder_open {
            obj.block_decoder_open = false;
            self.open_block_decoders = self.open_block_decoders.saturating_sub(1);
        }
    }

    fn d3d11_open_decoder_device_w8(
        &mut self,
        device: &mut D3D11DecoderDevice,
        window: Option<&D3D11WindowContext>,
    ) -> VlcResult<()> {
        self.open_decoder_device_with_profile(
            device,
            window,
            D3D11DecoderDeviceProfile::Windows8Plus,
        )
    }

    fn d3d11_open_decoder_device_any(
        &mut self,
        device: &mut D3D11DecoderDevice,
        window: Option<&D3D11WindowContext>,
    ) -> VlcResult<()> {
        self.open_decoder_device_with_profile(
            device,
            window,
            D3D11DecoderDeviceProfile::AnyWindows,
        )
    }
}

/// Top-level free-function wrappers matching the exact signatures of `d3d11_filters.h`.
pub fn d3d11_open_deinterlace(
    callbacks: &mut impl D3D11FiltersCallbacks,
    filter: &mut D3D11FilterContext,
) -> VlcResult<()> {
    callbacks.d3d11_open_deinterlace(filter)
}

/// Top-level wrapper mirroring `D3D11OpenConverter`.
pub fn d3d11_open_converter(
    callbacks: &mut impl D3D11FiltersCallbacks,
    filter: &mut D3D11FilterContext,
) -> VlcResult<()> {
    callbacks.d3d11_open_converter(filter)
}

/// Top-level wrapper mirroring `D3D11OpenCPUConverter`.
pub fn d3d11_open_cpu_converter(
    callbacks: &mut impl D3D11FiltersCallbacks,
    filter: &mut D3D11FilterContext,
) -> VlcResult<()> {
    callbacks.d3d11_open_cpu_converter(filter)
}

/// Top-level wrapper mirroring `D3D11OpenBlockDecoder`.
pub fn d3d11_open_block_decoder(
    callbacks: &mut impl D3D11FiltersCallbacks,
    obj: &mut D3D11ObjectContext,
) -> VlcResult<()> {
    callbacks.d3d11_open_block_decoder(obj)
}

/// Top-level wrapper mirroring `D3D11CloseBlockDecoder`.
pub fn d3d11_close_block_decoder(
    callbacks: &mut impl D3D11FiltersCallbacks,
    obj: &mut D3D11ObjectContext,
) {
    callbacks.d3d11_close_block_decoder(obj);
}

/// Top-level wrapper mirroring `D3D11OpenDecoderDeviceW8`.
pub fn d3d11_open_decoder_device_w8(
    callbacks: &mut impl D3D11FiltersCallbacks,
    device: &mut D3D11DecoderDevice,
    window: Option<&D3D11WindowContext>,
) -> VlcResult<()> {
    callbacks.d3d11_open_decoder_device_w8(device, window)
}

/// Top-level wrapper mirroring `D3D11OpenDecoderDeviceAny`.
pub fn d3d11_open_decoder_device_any(
    callbacks: &mut impl D3D11FiltersCallbacks,
    device: &mut D3D11DecoderDevice,
    window: Option<&D3D11WindowContext>,
) -> VlcResult<()> {
    callbacks.d3d11_open_decoder_device_any(device, window)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_symbols_roundtrip() {
        assert_eq!(UPSTREAM_CALLBACK_SYMBOLS.len(), 7);
        for sym in UPSTREAM_CALLBACK_SYMBOLS {
            let entry = D3D11FilterEntrypoint::from_upstream_symbol(sym)
                .expect("known upstream symbol must parse");
            assert_eq!(entry.upstream_symbol(), sym);
        }
        assert_eq!(D3D11FilterEntrypoint::from_upstream_symbol("Unknown"), None);
    }

    #[test]
    fn deinterlace_and_converters_validate_formats() {
        let mut driver = D3D11FilterDriver::default();

        let mut in_fmt = D3D11VideoFormat::new(VLC_CODEC_D3D11_OPAQUE, 1920, 1080);
        in_fmt.interlaced = true;
        let mut out_fmt = D3D11VideoFormat::new(VLC_CODEC_D3D11_OPAQUE, 1920, 1080);
        out_fmt.interlaced = true;

        let mut deint = D3D11FilterContext::new(in_fmt.clone(), out_fmt);
        d3d11_open_deinterlace(&mut driver, &mut deint).expect("deinterlace open");
        assert_eq!(deint.active_role, Some(D3D11FilterRole::Deinterlace));
        assert!(!deint.fmt_out.interlaced);

        let nv12 = VlcFourcc::from_bytes(*b"NV12");
        let mut cpu_conv = D3D11FilterContext::new(
            D3D11VideoFormat::new(VLC_CODEC_D3D11_OPAQUE, 1280, 720),
            D3D11VideoFormat::new(nv12, 1280, 720),
        );
        d3d11_open_cpu_converter(&mut driver, &mut cpu_conv).expect("cpu converter open");
        assert_eq!(cpu_conv.active_role, Some(D3D11FilterRole::CpuConverter));

        let mut invalid_cpu = D3D11FilterContext::new(
            D3D11VideoFormat::new(nv12, 1280, 720),
            D3D11VideoFormat::new(nv12, 1280, 720),
        );
        assert!(d3d11_open_cpu_converter(&mut driver, &mut invalid_cpu).is_err());
    }

    #[test]
    fn block_decoder_lifecycle_tracks_open_count() {
        let mut driver = D3D11FilterDriver::default();
        let mut obj = D3D11ObjectContext::new("d3d11_block_dec");

        d3d11_open_block_decoder(&mut driver, &mut obj).expect("open block decoder");
        assert!(obj.block_decoder_open);
        assert_eq!(driver.open_block_decoders, 1);

        assert!(d3d11_open_block_decoder(&mut driver, &mut obj).is_err());

        d3d11_close_block_decoder(&mut driver, &mut obj);
        assert!(!obj.block_decoder_open);
        assert_eq!(driver.open_block_decoders, 0);

        d3d11_close_block_decoder(&mut driver, &mut obj);
        assert_eq!(driver.open_block_decoders, 0);
    }

    #[test]
    fn decoder_device_w8_and_any_profiles() {
        let win = D3D11WindowContext::new(42, 1920, 1080);

        let mut legacy_driver = D3D11FilterDriver::new(false);
        let mut dev = D3D11DecoderDevice::default();
        assert!(d3d11_open_decoder_device_w8(&mut legacy_driver, &mut dev, Some(&win)).is_err());

        d3d11_open_decoder_device_any(&mut legacy_driver, &mut dev, Some(&win))
            .expect("any-windows fallback succeeds");
        assert_eq!(dev.profile, Some(D3D11DecoderDeviceProfile::AnyWindows));
        assert_eq!(dev.attached_window_id, Some(42));

        let mut modern_driver = D3D11FilterDriver::new(true);
        let mut dev_w8 = D3D11DecoderDevice::default();
        d3d11_open_decoder_device_w8(&mut modern_driver, &mut dev_w8, None)
            .expect("w8 decoder device opens windowless");
        assert_eq!(dev_w8.profile, Some(D3D11DecoderDeviceProfile::Windows8Plus));
        assert_eq!(dev_w8.attached_window_id, None);
    }
}
