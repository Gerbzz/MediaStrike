//! Pure-Rust port of `videolan/vlc` header `modules/packetizer/avparser.h`.
//!
//! Upstream provenance:
//! - Original file: `modules/packetizer/avparser.h`
//! - Copyright (C) 2015 VLC authors and VideoLAN
//! - Author: Denis Charmet <typx@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) / GPL-2.0-or-later

use crate::prelude::*;

/// Upstream module subcategory identifier (`SUBCAT_SOUT_PACKETIZER`).
pub const SUBCAT_SOUT_PACKETIZER: &str = "SUBCAT_SOUT_PACKETIZER";

/// Human-readable module description from `AVPARSER_MODULE`.
pub const AVPARSER_DESCRIPTION: &str = "avparser packetizer";

/// Module capability string from `AVPARSER_MODULE`.
pub const AVPARSER_CAPABILITY: &str = "video packetizer";

/// Module capability priority score from `AVPARSER_MODULE`.
pub const AVPARSER_SCORE: i32 = 20;

/// FourCC for VP9 video elementary streams (`VLC_CODEC_VP9`).
pub const VLC_CODEC_VP9: VlcFourcc = VlcFourcc::from_bytes(*b"VP90");

/// Pure-Rust representation of the `AVPARSER_MODULE` descriptor macro in
/// `modules/packetizer/avparser.h`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub struct AvparserModuleDescriptor {
    pub subcategory: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub open_symbol: &'static str,
    pub close_symbol: &'static str,
}

impl AvparserModuleDescriptor {
    /// Returns the static module descriptor matching `AVPARSER_MODULE`.
    pub const fn new() -> Self {
        Self {
            subcategory: SUBCAT_SOUT_PACKETIZER,
            description: AVPARSER_DESCRIPTION,
            capability: AVPARSER_CAPABILITY,
            score: AVPARSER_SCORE,
            open_symbol: "avparser_OpenPacketizer",
            close_symbol: "avparser_ClosePacketizer",
        }
    }
}

impl Default for AvparserModuleDescriptor {
    fn default() -> Self {
        Self::new()
    }
}

/// Static instance mirroring the `AVPARSER_MODULE` macro definition.
pub const AVPARSER_MODULE: AvparserModuleDescriptor = AvparserModuleDescriptor::new();

/// Elementary stream input/output format parameters used when probing and
/// configuring the `avparser` packetizer.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AvparserFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub extra: Vec<u8>,
    pub has_vpx_alpha: bool,
}

impl AvparserFormat {
    /// Creates a new video format descriptor for the given codec FourCC.
    pub fn video(codec: VlcFourcc) -> Self {
        Self {
            category: EsCategory::Video,
            codec,
            extra: Vec::new(),
            has_vpx_alpha: false,
        }
    }
}

impl Default for AvparserFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            extra: Vec::new(),
            has_vpx_alpha: false,
        }
    }
}

/// Pure-Rust packetizer context initialized by [`avparser_OpenPacketizer`] and
/// torn down by [`avparser_ClosePacketizer`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AvparserPacketizerContext {
    pub fmt_in: AvparserFormat,
    pub fmt_out: AvparserFormat,
    pub offset: usize,
    pub is_open: bool,
    pub last_pts: VlcTick,
    pub last_dts: VlcTick,
}

impl AvparserPacketizerContext {
    /// Re-initializes parser offset and timestamps for stream flushing.
    pub fn reset(&mut self) -> VlcResult<()> {
        if !self.is_open {
            return Err(VlcError::NoObj);
        }
        self.offset = 0;
        self.last_pts = VLC_TICK_INVALID;
        self.last_dts = VLC_TICK_INVALID;
        self.fmt_out = self.fmt_in.clone();
        Ok(())
    }
}

/// Probes and opens the `avparser` packetizer (`avparser_OpenPacketizer`).
///
/// Matches the upstream C prototype `int avparser_OpenPacketizer(vlc_object_t *)`,
/// returning an initialized [`AvparserPacketizerContext`] on success or an
/// appropriate [`VlcError`] when the input stream is unsupported or invalid.
#[allow(non_snake_case)]
pub fn avparser_OpenPacketizer(fmt_in: &AvparserFormat) -> VlcResult<AvparserPacketizerContext> {
    if fmt_in.category != EsCategory::Video {
        return Err(VlcError::Unsupported(format!(
            "avparser only supports video packetization, got {:?}",
            fmt_in.category
        )));
    }
    if fmt_in.codec != VLC_CODEC_VP9 {
        return Err(VlcError::Unsupported(format!(
            "avparser restricted to VP9, got {}",
            fmt_in.codec
        )));
    }
    if fmt_in.has_vpx_alpha {
        return Err(VlcError::Unsupported(
            "avparser does not support VP9 alpha extradata".to_string(),
        ));
    }

    Ok(AvparserPacketizerContext {
        fmt_in: fmt_in.clone(),
        fmt_out: fmt_in.clone(),
        offset: 0,
        is_open: true,
        last_pts: VLC_TICK_INVALID,
        last_dts: VLC_TICK_INVALID,
    })
}

/// Closes and releases an open `avparser` packetizer context (`avparser_ClosePacketizer`).
///
/// Matches the upstream C prototype `void avparser_ClosePacketizer(vlc_object_t *)`.
#[allow(non_snake_case)]
pub fn avparser_ClosePacketizer(ctx: &mut Option<AvparserPacketizerContext>) {
    if let Some(mut inner) = ctx.take() {
        inner.is_open = false;
        inner.offset = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_descriptor_matches_upstream_macro() {
        assert_eq!(AVPARSER_MODULE.subcategory, "SUBCAT_SOUT_PACKETIZER");
        assert_eq!(AVPARSER_MODULE.description, "avparser packetizer");
        assert_eq!(AVPARSER_MODULE.capability, "video packetizer");
        assert_eq!(AVPARSER_MODULE.score, 20);
        assert_eq!(AVPARSER_MODULE.open_symbol, "avparser_OpenPacketizer");
        assert_eq!(AVPARSER_MODULE.close_symbol, "avparser_ClosePacketizer");
        assert_eq!(AvparserModuleDescriptor::default(), AVPARSER_MODULE);
    }

    #[test]
    fn open_and_close_vp9_packetizer() {
        let fmt = AvparserFormat::video(VLC_CODEC_VP9);
        let ctx = avparser_OpenPacketizer(&fmt).expect("VP9 video format should open");
        assert!(ctx.is_open);
        assert_eq!(ctx.offset, 0);
        assert_eq!(ctx.fmt_out, fmt);
        assert_eq!(ctx.last_pts, VLC_TICK_INVALID);
        assert_eq!(ctx.last_dts, VLC_TICK_INVALID);

        let mut opt_ctx = Some(ctx);
        avparser_ClosePacketizer(&mut opt_ctx);
        assert!(opt_ctx.is_none());

        // Closing an already-closed context is a safe no-op.
        avparser_ClosePacketizer(&mut opt_ctx);
        assert!(opt_ctx.is_none());
    }

    #[test]
    fn rejects_unsupported_codec_category_and_alpha() {
        let h264 = AvparserFormat::video(VlcFourcc::from_bytes(*b"H264"));
        assert!(matches!(
            avparser_OpenPacketizer(&h264),
            Err(VlcError::Unsupported(_))
        ));

        let mut audio = AvparserFormat::video(VLC_CODEC_VP9);
        audio.category = EsCategory::Audio;
        assert!(matches!(
            avparser_OpenPacketizer(&audio),
            Err(VlcError::Unsupported(_))
        ));

        let mut vp9_alpha = AvparserFormat::video(VLC_CODEC_VP9);
        vp9_alpha.has_vpx_alpha = true;
        assert!(matches!(
            avparser_OpenPacketizer(&vp9_alpha),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn reset_restores_initial_state() {
        let fmt = AvparserFormat::video(VLC_CODEC_VP9);
        let mut ctx = avparser_OpenPacketizer(&fmt).unwrap();
        ctx.offset = 128;
        ctx.last_pts = vlc_tick_from_ms(40);
        ctx.last_dts = vlc_tick_from_ms(20);

        ctx.reset().expect("reset on open context should succeed");
        assert_eq!(ctx.offset, 0);
        assert_eq!(ctx.last_pts, VLC_TICK_INVALID);
        assert_eq!(ctx.last_dts, VLC_TICK_INVALID);

        ctx.is_open = false;
        assert_eq!(ctx.reset(), Err(VlcError::NoObj));
    }
}
