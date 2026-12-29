//! Pure-Rust port of `videolan/vlc` `src/test/headers.c` — Test for public headers usability.
//!
//! Upstream provenance:
//! - Source: `src/test/headers.c` (~49 LOC)
//! - Copyright (C) 2007 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! In upstream VLC, `headers.c` verifies that all public `<vlc/*.h>` headers can be
//! included and compiled cleanly by an external third-party consumer without `config.h`
//! and with `LIBVLC_INTERNAL_` undefined. In this pure-Rust port, this module checks
//! the public `crate::prelude::*` API surface and tracks the exact upstream header list
//! and preprocessor contract.

use crate::prelude::*;

/// Upstream `#define PACKAGE "vlc"`.
pub const PACKAGE: &str = "vlc";

/// Upstream invariant: public headers MUST NOT depend on `config.h`.
pub const DEPENDS_ON_CONFIG_H: bool = false;

/// Upstream `#undef LIBVLC_INTERNAL_` — verifies external third-party consumer usage.
pub const LIBVLC_INTERNAL: bool = false;

/// Exact status message printed by `main()` in `src/test/headers.c`.
pub const HEADERS_USABLE_MESSAGE: &str = "Public headers can be used for external compilation.";

/// Exact list of public LibVLC headers included in `src/test/headers.c`.
pub const PUBLIC_HEADERS: &[&str] = &[
    "vlc/vlc.h",
    "vlc/libvlc.h",
    "vlc/libvlc_media.h",
    "vlc/libvlc_media_discoverer.h",
    "vlc/libvlc_media_list.h",
    "vlc/libvlc_media_list_player.h",
    "vlc/libvlc_media_player.h",
];

/// Summary produced by [`verify_public_headers_usability`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PublicApiSmokeReport {
    pub package: &'static str,
    pub depends_on_config_h: bool,
    pub libvlc_internal: bool,
    pub header_count: usize,
    pub clock_freq: i64,
    pub tick_zero: VlcTick,
    pub tick_invalid: VlcTick,
    pub message: &'static str,
    pub exit_code: i32,
}

/// Validates the external-consumer contract and exercises the public `crate::prelude::*`
/// types and helpers, mirroring `src/test/headers.c`.
pub fn verify_public_headers_usability() -> VlcResult<PublicApiSmokeReport> {
    if PACKAGE != "vlc" {
        return Err(VlcError::InvalidArg("unexpected PACKAGE constant".to_string()));
    }
    if DEPENDS_ON_CONFIG_H || LIBVLC_INTERNAL {
        return Err(VlcError::InvalidArg(
            "public header check must run without config.h or LIBVLC_INTERNAL_".to_string(),
        ));
    }

    for (idx, &header) in PUBLIC_HEADERS.iter().enumerate() {
        if !header.starts_with("vlc/") || !header.ends_with(".h") {
            return Err(VlcError::InvalidArg(format!("invalid public header entry: {header}")));
        }
        if PUBLIC_HEADERS[..idx].contains(&header) {
            return Err(VlcError::InvalidArg(format!("duplicate public header entry: {header}")));
        }
    }

    // Exercise public core types as an external consumer would.
    let fourcc = VlcFourcc::from_bytes(*b"h264");
    let rate = VlcRational::new(30_000, 1_001);
    let mut frame = VlcFrame::new(Vec::from(fourcc.to_bytes()));
    frame.pts = vlc_tick_from_sec(1);
    frame.length = vlc_tick_from_ms(33);

    let mut meta = VlcMeta::new();
    meta.set("package", PACKAGE);

    let _val = VlcValue::String(meta.get("package").unwrap_or_default().to_string());
    let _cat = EsCategory::Video;

    if rate.den == 0 || sec_from_vlc_tick(frame.pts) != 1 || ms_from_vlc_tick(frame.length) != 33 {
        return Err(VlcError::Generic("public prelude self-check failed".to_string()));
    }

    Ok(PublicApiSmokeReport {
        package: PACKAGE,
        depends_on_config_h: DEPENDS_ON_CONFIG_H,
        libvlc_internal: LIBVLC_INTERNAL,
        header_count: PUBLIC_HEADERS.len(),
        clock_freq: CLOCK_FREQ,
        tick_zero: VLC_TICK_0,
        tick_invalid: VLC_TICK_INVALID,
        message: HEADERS_USABLE_MESSAGE,
        exit_code: 0,
    })
}

/// Entry-point equivalent to `int main(void)` in `src/test/headers.c`.
/// Returns `0` when all public interface checks pass.
pub fn run_headers_check() -> i32 {
    match verify_public_headers_usability() {
        Ok(report) => report.exit_code,
        Err(_) => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_header_list_matches_upstream() {
        assert_eq!(PUBLIC_HEADERS.len(), 7);
        assert_eq!(
            PUBLIC_HEADERS,
            &[
                "vlc/vlc.h",
                "vlc/libvlc.h",
                "vlc/libvlc_media.h",
                "vlc/libvlc_media_discoverer.h",
                "vlc/libvlc_media_list.h",
                "vlc/libvlc_media_list_player.h",
                "vlc/libvlc_media_player.h",
            ]
        );
    }

    #[test]
    fn external_compilation_constants() {
        assert_eq!(PACKAGE, "vlc");
        assert!(!DEPENDS_ON_CONFIG_H);
        assert!(!LIBVLC_INTERNAL);
        assert_eq!(
            HEADERS_USABLE_MESSAGE,
            "Public headers can be used for external compilation."
        );
    }

    #[test]
    fn verify_public_headers_usability_succeeds() {
        let report = verify_public_headers_usability().expect("public headers check must pass");
        assert_eq!(report.exit_code, 0);
        assert_eq!(report.header_count, 7);
        assert_eq!(report.clock_freq, CLOCK_FREQ);
        assert_eq!(report.tick_zero, VLC_TICK_0);
        assert_eq!(report.tick_invalid, VLC_TICK_INVALID);
        assert_eq!(run_headers_check(), 0);
    }

    #[test]
    fn public_prelude_types_are_usable() {
        let fcc = VlcFourcc::from_bytes(*b"mp4a");
        assert_eq!(fcc.to_string(), "mp4a");

        let rational = VlcRational::new(48_000, 1);
        assert!((rational.as_f64() - 48_000.0).abs() < f64::EPSILON);

        let err = VlcError::Unsupported("test".to_string());
        assert!(err.to_string().contains("unsupported"));
    }
}
