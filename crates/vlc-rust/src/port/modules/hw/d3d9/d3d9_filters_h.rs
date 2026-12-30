//! Pure-Rust port of `videolan/vlc` `modules/hw/d3d9/d3d9_filters.h`.
//!
//! Upstream provenance:
//! - Source file: `modules/hw/d3d9/d3d9_filters.h`
//! - Copyright © 2017 VLC authors, VideoLAN and VideoLabs (Author: Steve Lhomme)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later) as distributed by VideoLAN.
//!
//! Declares the pure-Rust module callback contracts, symbol metadata, and
//! self-contained context descriptors corresponding to the D3D9 hardware
//! filter, chroma/surface converter, and DXVA2 decoder-device entry points
//! declared in `d3d9_filters.h`.

use std::collections::HashMap;

use crate::prelude::*;

/// Upstream C symbol name for `D3D9OpenDeinterlace`.
pub const SYMBOL_D3D9_OPEN_DEINTERLACE: &str = "D3D9OpenDeinterlace";
/// Upstream C symbol name for `D3D9OpenConverter`.
pub const SYMBOL_D3D9_OPEN_CONVERTER: &str = "D3D9OpenConverter";
/// Upstream C symbol name for `D3D9OpenCPUConverter`.
pub const SYMBOL_D3D9_OPEN_CPU_CONVERTER: &str = "D3D9OpenCPUConverter";
/// Upstream C symbol name for `D3D9OpenDecoderDevice`.
pub const SYMBOL_D3D9_OPEN_DECODER_DEVICE: &str = "D3D9OpenDecoderDevice";

/// All four callback symbols exported by `modules/hw/d3d9/d3d9_filters.h`.
pub const UPSTREAM_CALLBACK_SYMBOLS: [&str; 4] = [
    SYMBOL_D3D9_OPEN_DEINTERLACE,
    SYMBOL_D3D9_OPEN_CONVERTER,
    SYMBOL_D3D9_OPEN_CPU_CONVERTER,
    SYMBOL_D3D9_OPEN_DECODER_DEVICE,
];

/// FourCC for D3D9 opaque 4:2:0 8-bit GPU video surface (`DXA9`).
pub const VLC_CODEC_D3D9_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DXA9");
/// FourCC for D3D9 opaque 4:2:0 10-bit GPU video surface (`DXA0`).
pub const VLC_CODEC_D3D9_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"DXA0");

/// Returns `true` if `fourcc` identifies a D3D9 opaque GPU surface format
/// (matching `is_d3d9_opaque` from `d3d9_fmt.h`).
#[must_use]
pub const fn is_d3d9_opaque_fourcc(fourcc: VlcFourcc) -> bool {
    fourcc.0 == VLC_CODEC_D3D9_OPAQUE.0 || fourcc.0 == VLC_CODEC_D3D9_OPAQUE_10B.0
}

/// Identifies each callback entry point declared in `d3d9_filters.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum D3D9FilterEntrypoint {
    OpenDeinterlace,
    OpenConverter,
    OpenCpuConverter,
    OpenDecoderDevice,
}

impl D3D9FilterEntrypoint {
    /// Returns the exact upstream C function symbol name.
    #[must_use]
    pub const fn upstream_symbol(self) -> &'static str {
        match self {
            Self::OpenDeinterlace => SYMBOL_D3D9_OPEN_DEINTERLACE,
            Self::OpenConverter => SYMBOL_D3D9_OPEN_CONVERTER,
            Self::OpenCpuConverter => SYMBOL_D3D9_OPEN_CPU_CONVERTER,
            Self::OpenDecoderDevice => SYMBOL_D3D9_OPEN_DECODER_DEVICE,
        }
    }

    /// Parses an upstream C function symbol name into its enum variant.
    #[must_use]
    pub fn from_upstream_symbol(symbol: &str) -> Option<Self> {
        match symbol {
            SYMBOL_D3D9_OPEN_DEINTERLACE => Some(Self::OpenDeinterlace),
            SYMBOL_D3D9_OPEN_CONVERTER => Some(Self::OpenConverter),
            SYMBOL_D3D9_OPEN_CPU_CONVERTER => Some(Self::OpenCpuConverter),
            SYMBOL_D3D9_OPEN_DECODER_DEVICE => Some(Self::OpenDecoderDevice),
            _ => None,
        }
    }
}

/// Active role assigned to a D3D9 filter instance after opening.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum D3D9FilterRole {
    Deinterlace,
    GpuConverter,
    CpuConverter,
}

/// Decoder device type corresponding to `VLC_DECODER_DEVICE_DXVA2`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum D3D9DecoderDeviceType {
    Dxva2,
}

/// Video format description corresponding to the video slice of `filter_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3D9VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub interlaced: bool,
    pub frame_rate: VlcRational,
}

impl D3D9VideoFormat {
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

    /// Validates that dimensions and chroma are usable for D3D9 filter setup.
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

/// Self-contained safe representation of VLC's `filter_t` for D3D9 filters.
#[derive(Debug, Clone, PartialEq)]
pub struct D3D9FilterContext {
    pub fmt_in: D3D9VideoFormat,
    pub fmt_out: D3D9VideoFormat,
    pub allow_sysmem_fallback: bool,
    pub options: HashMap<String, VlcValue>,
    pub active_role: Option<D3D9FilterRole>,
}

impl D3D9FilterContext {
    /// Constructs a filter context from input and output video formats.
    #[must_use]
    pub fn new(fmt_in: D3D9VideoFormat, fmt_out: D3D9VideoFormat) -> Self {
        Self {
            fmt_in,
            fmt_out,
            allow_sysmem_fallback: false,
            options: HashMap::new(),
            active_role: None,
        }
    }
}

/// Self-contained safe representation of VLC's `vlc_window_t` passed to `D3D9OpenDecoderDevice`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3D9WindowContext {
    pub window_id: u64,
    pub width: u32,
    pub height: u32,
    pub supports_dxva2: bool,
}

impl D3D9WindowContext {
    /// Creates a window descriptor.
    #[must_use]
    pub const fn new(window_id: u64, width: u32, height: u32) -> Self {
        Self {
            window_id,
            width,
            height,
            supports_dxva2: true,
        }
    }
}

/// Self-contained safe representation of VLC's `vlc_decoder_device` for D3D9 / DXVA2.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3D9DecoderDevice {
    pub adapter_index: u32,
    pub device_type: Option<D3D9DecoderDeviceType>,
    pub attached_window_id: Option<u64>,
    pub use_ex: bool,
    pub supports_video_processor: bool,
}

impl Default for D3D9DecoderDevice {
    fn default() -> Self {
        Self {
            adapter_index: 0,
            device_type: None,
            attached_window_id: None,
            use_ex: false,
            supports_video_processor: true,
        }
    }
}

/// Trait mirroring the four callback declarations in `modules/hw/d3d9/d3d9_filters.h`.
pub trait D3D9FiltersCallbacks {
    /// Mirrors `int D3D9OpenDeinterlace(filter_t *);`.
    fn d3d9_open_deinterlace(&mut self, filter: &mut D3D9FilterContext) -> VlcResult<()>;

    /// Mirrors `int D3D9OpenConverter(filter_t *);`.
    fn d3d9_open_converter(&mut self, filter: &mut D3D9FilterContext) -> VlcResult<()>;

    /// Mirrors `int D3D9OpenCPUConverter(filter_t *);`.
    fn d3d9_open_cpu_converter(&mut self, filter: &mut D3D9FilterContext) -> VlcResult<()>;

    /// Mirrors `int D3D9OpenDecoderDevice(vlc_decoder_device *, vlc_window_t *);`.
    fn d3d9_open_decoder_device(
        &mut self,
        device: &mut D3D9DecoderDevice,
        window: Option<&D3D9WindowContext>,
    ) -> VlcResult<()>;
}

/// Pure-Rust implementation of the `d3d9_filters.h` callback contract for
/// capability validation, state transitions, and surface routing.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3D9FilterDriver {
    pub d3d9_available: bool,
    pub prefer_d3d9_ex: bool,
}

impl Default for D3D9FilterDriver {
    fn default() -> Self {
        Self {
            d3d9_available: true,
            prefer_d3d9_ex: false,
        }
    }
}

impl D3D9FilterDriver {
    /// Creates a new D3D9 filter driver with explicit runtime availability.
    #[must_use]
    pub const fn new(d3d9_available: bool, prefer_d3d9_ex: bool) -> Self {
        Self {
            d3d9_available,
            prefer_d3d9_ex,
        }
    }
}

impl D3D9FiltersCallbacks for D3D9FilterDriver {
    fn d3d9_open_deinterlace(&mut self, filter: &mut D3D9FilterContext) -> VlcResult<()> {
        filter.fmt_in.validate()?;
        filter.fmt_out.validate()?;

        if !is_d3d9_opaque_fourcc(filter.fmt_in.chroma)
            || filter.fmt_in.chroma != filter.fmt_out.chroma
        {
            return Err(VlcError::Unsupported(format!(
                "D3D9 deinterlace requires matching D3D9 opaque formats (in={}, out={})",
                filter.fmt_in.chroma, filter.fmt_out.chroma
            )));
        }
        if filter.fmt_in.width != filter.fmt_out.width
            || filter.fmt_in.height != filter.fmt_out.height
        {
            return Err(VlcError::InvalidArg(
                "D3D9 deinterlace input and output dimensions must match".to_string(),
            ));
        }

        filter.fmt_out.interlaced = false;
        filter.active_role = Some(D3D9FilterRole::Deinterlace);
        Ok(())
    }

    fn d3d9_open_converter(&mut self, filter: &mut D3D9FilterContext) -> VlcResult<()> {
        filter.fmt_in.validate()?;
        filter.fmt_out.validate()?;

        if !is_d3d9_opaque_fourcc(filter.fmt_in.chroma)
            && !is_d3d9_opaque_fourcc(filter.fmt_out.chroma)
        {
            return Err(VlcError::Unsupported(
                "D3D9 GPU converter requires at least one D3D9 opaque surface format"
                    .to_string(),
            ));
        }

        filter.active_role = Some(D3D9FilterRole::GpuConverter);
        Ok(())
    }

    fn d3d9_open_cpu_converter(&mut self, filter: &mut D3D9FilterContext) -> VlcResult<()> {
        filter.fmt_in.validate()?;
        filter.fmt_out.validate()?;

        let in_opaque = is_d3d9_opaque_fourcc(filter.fmt_in.chroma);
        let out_opaque = is_d3d9_opaque_fourcc(filter.fmt_out.chroma);
        if in_opaque == out_opaque {
            return Err(VlcError::Unsupported(
                "D3D9 CPU converter requires one GPU opaque surface and one CPU surface"
                    .to_string(),
            ));
        }

        filter.active_role = Some(D3D9FilterRole::CpuConverter);
        Ok(())
    }

    fn d3d9_open_decoder_device(
        &mut self,
        device: &mut D3D9DecoderDevice,
        window: Option<&D3D9WindowContext>,
    ) -> VlcResult<()> {
        if !self.d3d9_available {
            return Err(VlcError::Generic(
                "D3D9 decoder device creation failed: D3D9 runtime unavailable".to_string(),
            ));
        }
        if let Some(win) = window {
            if !win.supports_dxva2 {
                return Err(VlcError::Unsupported(
                    "window does not support DXVA2 / D3D9".to_string(),
                ));
            }
            device.attached_window_id = Some(win.window_id);
        } else {
            device.attached_window_id = None;
        }
        device.device_type = Some(D3D9DecoderDeviceType::Dxva2);
        device.use_ex = self.prefer_d3d9_ex;
        Ok(())
    }
}

/// Top-level free-function wrapper mirroring `D3D9OpenDeinterlace`.
pub fn d3d9_open_deinterlace(
    callbacks: &mut impl D3D9FiltersCallbacks,
    filter: &mut D3D9FilterContext,
) -> VlcResult<()> {
    callbacks.d3d9_open_deinterlace(filter)
}

/// Top-level free-function wrapper mirroring `D3D9OpenConverter`.
pub fn d3d9_open_converter(
    callbacks: &mut impl D3D9FiltersCallbacks,
    filter: &mut D3D9FilterContext,
) -> VlcResult<()> {
    callbacks.d3d9_open_converter(filter)
}

/// Top-level free-function wrapper mirroring `D3D9OpenCPUConverter`.
pub fn d3d9_open_cpu_converter(
    callbacks: &mut impl D3D9FiltersCallbacks,
    filter: &mut D3D9FilterContext,
) -> VlcResult<()> {
    callbacks.d3d9_open_cpu_converter(filter)
}

/// Top-level free-function wrapper mirroring `D3D9OpenDecoderDevice`.
pub fn d3d9_open_decoder_device(
    callbacks: &mut impl D3D9FiltersCallbacks,
    device: &mut D3D9DecoderDevice,
    window: Option<&D3D9WindowContext>,
) -> VlcResult<()> {
    callbacks.d3d9_open_decoder_device(device, window)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_symbols_roundtrip() {
        assert_eq!(UPSTREAM_CALLBACK_SYMBOLS.len(), 4);
        for sym in UPSTREAM_CALLBACK_SYMBOLS {
            let entry = D3D9FilterEntrypoint::from_upstream_symbol(sym)
                .expect("known upstream symbol must parse");
            assert_eq!(entry.upstream_symbol(), sym);
        }
        assert_eq!(D3D9FilterEntrypoint::from_upstream_symbol("Unknown"), None);
    }

    #[test]
    fn opaque_fourcc_detection() {
        assert!(is_d3d9_opaque_fourcc(VLC_CODEC_D3D9_OPAQUE));
        assert!(is_d3d9_opaque_fourcc(VLC_CODEC_D3D9_OPAQUE_10B));
        assert!(!is_d3d9_opaque_fourcc(VlcFourcc::from_bytes(*b"NV12")));
        assert!(!is_d3d9_opaque_fourcc(VlcFourcc::from_bytes(*b"DX11")));
    }

    #[test]
    fn deinterlace_and_converters_validate_formats() {
        let mut driver = D3D9FilterDriver::default();

        let mut in_fmt = D3D9VideoFormat::new(VLC_CODEC_D3D9_OPAQUE, 1920, 1080);
        in_fmt.interlaced = true;
        let mut out_fmt = D3D9VideoFormat::new(VLC_CODEC_D3D9_OPAQUE, 1920, 1080);
        out_fmt.interlaced = true;

        let mut deint = D3D9FilterContext::new(in_fmt, out_fmt);
        d3d9_open_deinterlace(&mut driver, &mut deint).expect("deinterlace open");
        assert_eq!(deint.active_role, Some(D3D9FilterRole::Deinterlace));
        assert!(!deint.fmt_out.interlaced);

        let nv12 = VlcFourcc::from_bytes(*b"NV12");
        let mut gpu_conv = D3D9FilterContext::new(
            D3D9VideoFormat::new(VLC_CODEC_D3D9_OPAQUE_10B, 1280, 720),
            D3D9VideoFormat::new(VLC_CODEC_D3D9_OPAQUE, 1280, 720),
        );
        d3d9_open_converter(&mut driver, &mut gpu_conv).expect("gpu converter open");
        assert_eq!(gpu_conv.active_role, Some(D3D9FilterRole::GpuConverter));

        let mut cpu_conv = D3D9FilterContext::new(
            D3D9VideoFormat::new(VLC_CODEC_D3D9_OPAQUE, 1280, 720),
            D3D9VideoFormat::new(nv12, 1280, 720),
        );
        d3d9_open_cpu_converter(&mut driver, &mut cpu_conv).expect("cpu converter open");
        assert_eq!(cpu_conv.active_role, Some(D3D9FilterRole::CpuConverter));

        let mut invalid_cpu = D3D9FilterContext::new(
            D3D9VideoFormat::new(nv12, 1280, 720),
            D3D9VideoFormat::new(nv12, 1280, 720),
        );
        assert!(d3d9_open_cpu_converter(&mut driver, &mut invalid_cpu).is_err());

        let mut mismatched_deint = D3D9FilterContext::new(
            D3D9VideoFormat::new(VLC_CODEC_D3D9_OPAQUE, 1920, 1080),
            D3D9VideoFormat::new(VLC_CODEC_D3D9_OPAQUE, 1280, 720),
        );
        assert!(d3d9_open_deinterlace(&mut driver, &mut mismatched_deint).is_err());
    }

    #[test]
    fn decoder_device_open_handles_window_and_availability() {
        let mut unavailable = D3D9FilterDriver::new(false, false);
        let mut dev = D3D9DecoderDevice::default();
        let win = D3D9WindowContext::new(7, 1920, 1080);
        assert!(d3d9_open_decoder_device(&mut unavailable, &mut dev, Some(&win)).is_err());

        let mut driver = D3D9FilterDriver::new(true, true);
        d3d9_open_decoder_device(&mut driver, &mut dev, Some(&win))
            .expect("decoder device opens with window");
        assert_eq!(dev.device_type, Some(D3D9DecoderDeviceType::Dxva2));
        assert_eq!(dev.attached_window_id, Some(7));
        assert!(dev.use_ex);

        let mut windowless_dev = D3D9DecoderDevice::default();
        d3d9_open_decoder_device(&mut driver, &mut windowless_dev, None)
            .expect("decoder device opens windowless");
        assert_eq!(windowless_dev.device_type, Some(D3D9DecoderDeviceType::Dxva2));
        assert_eq!(windowless_dev.attached_window_id, None);

        let mut unsupported_win = D3D9WindowContext::new(8, 640, 480);
        unsupported_win.supports_dxva2 = false;
        assert!(d3d9_open_decoder_device(&mut driver, &mut dev, Some(&unsupported_win)).is_err());
    }
}
