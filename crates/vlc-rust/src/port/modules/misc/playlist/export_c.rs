//! Pure-Rust port of `videolan/vlc` `modules/misc/playlist/export.c`.
//!
//! Upstream file: `modules/misc/playlist/export.c` (~72 LOC)
//! Copyright (C) 2004-2009 the VideoLAN team
//! Authors: Clément Stenac <zorglub@videolan.org>
//! License: GPL-2.0-or-later (`VLC_LICENSE_GPL_2_PLUS`)
//!
//! Declares the VLC playlist export plugin descriptor (`vlc_module_begin` /
//! `vlc_module_end`) and its four `"playlist export"` submodules: M3U, M3U8,
//! XSPF, and HTML.

use std::fmt;

use crate::prelude::*;

/// Upstream `VLC_MODULE_LICENSE` (`VLC_LICENSE_GPL_2_PLUS`).
pub const VLC_MODULE_LICENSE: &str = "GPL-2.0-or-later";

/// Upstream `SUBCAT_PLAYLIST_EXPORT` subcategory identifier.
pub const SUBCAT_PLAYLIST_EXPORT: &str = "SUBCAT_PLAYLIST_EXPORT";

/// Capability string shared by all playlist export submodules (`"playlist export"`).
pub const PLAYLIST_EXPORT_CAPABILITY: &str = "playlist export";

/// Capability priority score registered by all playlist export submodules (`0`).
pub const PLAYLIST_EXPORT_SCORE: i32 = 0;

/// Module shortcut for M3U playlist export (`"export-m3u"`).
pub const SHORTCUT_EXPORT_M3U: &str = "export-m3u";

/// Module shortcut for M3U8 playlist export (`"export-m3u8"`).
pub const SHORTCUT_EXPORT_M3U8: &str = "export-m3u8";

/// Module shortcut for XSPF playlist export (`"export-xspf"`).
pub const SHORTCUT_EXPORT_XSPF: &str = "export-xspf";

/// Module shortcut for HTML playlist export (`"export-html"`).
pub const SHORTCUT_EXPORT_HTML: &str = "export-html";

/// Supported playlist export submodule formats declared in `export.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlaylistExportFormat {
    /// M3U playlist export (`Export_M3U`, `"export-m3u"`).
    M3u,
    /// M3U8 playlist export (`Export_M3U8`, `"export-m3u8"`).
    M3u8,
    /// XSPF playlist export (`xspf_export_playlist`, `"export-xspf"`).
    Xspf,
    /// HTML playlist export (`Export_HTML`, `"export-html"`).
    Html,
}

impl PlaylistExportFormat {
    /// Resolves a format from an upstream `add_shortcut(...)` string.
    pub fn from_shortcut(shortcut: &str) -> Option<Self> {
        match shortcut {
            SHORTCUT_EXPORT_M3U => Some(Self::M3u),
            SHORTCUT_EXPORT_M3U8 => Some(Self::M3u8),
            SHORTCUT_EXPORT_XSPF => Some(Self::Xspf),
            SHORTCUT_EXPORT_HTML => Some(Self::Html),
            _ => None,
        }
    }

    /// Returns the upstream `add_shortcut(...)` string for this format.
    pub const fn shortcut(self) -> &'static str {
        match self {
            Self::M3u => SHORTCUT_EXPORT_M3U,
            Self::M3u8 => SHORTCUT_EXPORT_M3U8,
            Self::Xspf => SHORTCUT_EXPORT_XSPF,
            Self::Html => SHORTCUT_EXPORT_HTML,
        }
    }

    /// Returns the upstream `set_description(N_(...))` string for this format.
    pub const fn description(self) -> &'static str {
        match self {
            Self::M3u => "M3U playlist export",
            Self::M3u8 => "M3U8 playlist export",
            Self::Xspf => "XSPF playlist export",
            Self::Html => "HTML playlist export",
        }
    }

    /// Returns the upstream C `set_callback(...)` symbol name for this format.
    pub const fn callback_name(self) -> &'static str {
        match self {
            Self::M3u => "Export_M3U",
            Self::M3u8 => "Export_M3U8",
            Self::Xspf => "xspf_export_playlist",
            Self::Html => "Export_HTML",
        }
    }
}

impl fmt::Display for PlaylistExportFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.description())
    }
}

/// Descriptor for a single `add_submodule()` entry in `modules/misc/playlist/export.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaylistExportSubmodule {
    pub description: &'static str,
    pub shortcut: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub callback_name: &'static str,
    pub format: PlaylistExportFormat,
}

/// Top-level `vlc_module_begin() ... vlc_module_end()` descriptor for `export.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaylistExportModuleDescriptor {
    pub license: &'static str,
    pub subcategory: &'static str,
    pub submodules: [PlaylistExportSubmodule; 4],
}

/// Static module descriptor mirroring `modules/misc/playlist/export.c`.
pub const PLAYLIST_EXPORT_MODULE: PlaylistExportModuleDescriptor =
    PlaylistExportModuleDescriptor {
        license: VLC_MODULE_LICENSE,
        subcategory: SUBCAT_PLAYLIST_EXPORT,
        submodules: [
            PlaylistExportSubmodule {
                description: "M3U playlist export",
                shortcut: SHORTCUT_EXPORT_M3U,
                capability: PLAYLIST_EXPORT_CAPABILITY,
                score: PLAYLIST_EXPORT_SCORE,
                callback_name: "Export_M3U",
                format: PlaylistExportFormat::M3u,
            },
            PlaylistExportSubmodule {
                description: "M3U8 playlist export",
                shortcut: SHORTCUT_EXPORT_M3U8,
                capability: PLAYLIST_EXPORT_CAPABILITY,
                score: PLAYLIST_EXPORT_SCORE,
                callback_name: "Export_M3U8",
                format: PlaylistExportFormat::M3u8,
            },
            PlaylistExportSubmodule {
                description: "XSPF playlist export",
                shortcut: SHORTCUT_EXPORT_XSPF,
                capability: PLAYLIST_EXPORT_CAPABILITY,
                score: PLAYLIST_EXPORT_SCORE,
                callback_name: "xspf_export_playlist",
                format: PlaylistExportFormat::Xspf,
            },
            PlaylistExportSubmodule {
                description: "HTML playlist export",
                shortcut: SHORTCUT_EXPORT_HTML,
                capability: PLAYLIST_EXPORT_CAPABILITY,
                score: PLAYLIST_EXPORT_SCORE,
                callback_name: "Export_HTML",
                format: PlaylistExportFormat::Html,
            },
        ],
    };

/// Returns all four registered playlist export submodules in declaration order.
pub fn export_submodules() -> &'static [PlaylistExportSubmodule; 4] {
    &PLAYLIST_EXPORT_MODULE.submodules
}

/// Finds a registered playlist export submodule by its shortcut name.
pub fn find_export_submodule_by_shortcut(
    shortcut: &str,
) -> Option<&'static PlaylistExportSubmodule> {
    PLAYLIST_EXPORT_MODULE
        .submodules
        .iter()
        .find(|sub| sub.shortcut == shortcut)
}

/// Finds a registered playlist export submodule by its upstream C callback symbol name.
pub fn find_export_submodule_by_callback(
    callback_name: &str,
) -> Option<&'static PlaylistExportSubmodule> {
    PLAYLIST_EXPORT_MODULE
        .submodules
        .iter()
        .find(|sub| sub.callback_name == callback_name)
}

/// Context object passed to playlist export callbacks (replacing `vlc_object_t *p_intf`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlaylistExportContext {
    pub shortcut: Option<String>,
    pub metadata: VlcMeta,
    pub output: String,
}

impl PlaylistExportContext {
    /// Creates an empty playlist export context.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Callback interface implementing the four prototypes declared in `export.c`:
/// `Export_M3U`, `Export_M3U8`, `xspf_export_playlist`, and `Export_HTML`.
pub trait PlaylistExportBackend {
    /// Upstream prototype: `int Export_M3U( vlc_object_t *p_intf );`
    fn export_m3u(&mut self, ctx: &mut PlaylistExportContext) -> VlcResult<()>;

    /// Upstream prototype: `int Export_M3U8( vlc_object_t *p_intf );`
    fn export_m3u8(&mut self, ctx: &mut PlaylistExportContext) -> VlcResult<()>;

    /// Upstream prototype: `int xspf_export_playlist( vlc_object_t *p_intf );`
    fn xspf_export_playlist(&mut self, ctx: &mut PlaylistExportContext) -> VlcResult<()>;

    /// Upstream prototype: `int Export_HTML( vlc_object_t *p_intf );`
    fn export_html(&mut self, ctx: &mut PlaylistExportContext) -> VlcResult<()>;
}

/// Safe wrapper corresponding to upstream `Export_M3U(vlc_object_t *)`.
pub fn export_m3u<B: PlaylistExportBackend>(
    backend: &mut B,
    ctx: &mut PlaylistExportContext,
) -> VlcResult<()> {
    ctx.shortcut = Some(SHORTCUT_EXPORT_M3U.to_string());
    backend.export_m3u(ctx)
}

/// Safe wrapper corresponding to upstream `Export_M3U8(vlc_object_t *)`.
pub fn export_m3u8<B: PlaylistExportBackend>(
    backend: &mut B,
    ctx: &mut PlaylistExportContext,
) -> VlcResult<()> {
    ctx.shortcut = Some(SHORTCUT_EXPORT_M3U8.to_string());
    backend.export_m3u8(ctx)
}

/// Safe wrapper corresponding to upstream `xspf_export_playlist(vlc_object_t *)`.
pub fn xspf_export_playlist<B: PlaylistExportBackend>(
    backend: &mut B,
    ctx: &mut PlaylistExportContext,
) -> VlcResult<()> {
    ctx.shortcut = Some(SHORTCUT_EXPORT_XSPF.to_string());
    backend.xspf_export_playlist(ctx)
}

/// Safe wrapper corresponding to upstream `Export_HTML(vlc_object_t *)`.
pub fn export_html<B: PlaylistExportBackend>(
    backend: &mut B,
    ctx: &mut PlaylistExportContext,
) -> VlcResult<()> {
    ctx.shortcut = Some(SHORTCUT_EXPORT_HTML.to_string());
    backend.export_html(ctx)
}

/// Dispatches a playlist export invocation by module shortcut (`"export-m3u"`, etc.).
pub fn dispatch_playlist_export<B: PlaylistExportBackend>(
    shortcut: &str,
    backend: &mut B,
    ctx: &mut PlaylistExportContext,
) -> VlcResult<()> {
    let sub = find_export_submodule_by_shortcut(shortcut).ok_or_else(|| {
        VlcError::NotFound(format!("unknown playlist export shortcut: {shortcut}"))
    })?;
    match sub.format {
        PlaylistExportFormat::M3u => export_m3u(backend, ctx),
        PlaylistExportFormat::M3u8 => export_m3u8(backend, ctx),
        PlaylistExportFormat::Xspf => xspf_export_playlist(backend, ctx),
        PlaylistExportFormat::Html => export_html(backend, ctx),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockExporter {
        called: Vec<&'static str>,
    }

    impl MockExporter {
        fn new() -> Self {
            Self { called: Vec::new() }
        }
    }

    impl PlaylistExportBackend for MockExporter {
        fn export_m3u(&mut self, ctx: &mut PlaylistExportContext) -> VlcResult<()> {
            self.called.push("Export_M3U");
            ctx.output = "#EXTM3U\n".to_string();
            Ok(())
        }

        fn export_m3u8(&mut self, ctx: &mut PlaylistExportContext) -> VlcResult<()> {
            self.called.push("Export_M3U8");
            ctx.output = "#EXTM3U\n".to_string();
            Ok(())
        }

        fn xspf_export_playlist(&mut self, ctx: &mut PlaylistExportContext) -> VlcResult<()> {
            self.called.push("xspf_export_playlist");
            ctx.output = "<playlist/>".to_string();
            Ok(())
        }

        fn export_html(&mut self, ctx: &mut PlaylistExportContext) -> VlcResult<()> {
            self.called.push("Export_HTML");
            ctx.output = "<html></html>".to_string();
            Ok(())
        }
    }

    #[test]
    fn module_descriptor_matches_upstream() {
        assert_eq!(PLAYLIST_EXPORT_MODULE.license, "GPL-2.0-or-later");
        assert_eq!(PLAYLIST_EXPORT_MODULE.subcategory, "SUBCAT_PLAYLIST_EXPORT");
        let subs = export_submodules();
        assert_eq!(subs.len(), 4);
        for sub in subs {
            assert_eq!(sub.capability, "playlist export");
            assert_eq!(sub.score, 0);
        }
        assert_eq!(subs[0].shortcut, "export-m3u");
        assert_eq!(subs[1].shortcut, "export-m3u8");
        assert_eq!(subs[2].shortcut, "export-xspf");
        assert_eq!(subs[3].shortcut, "export-html");
    }

    #[test]
    fn lookup_by_shortcut_and_callback() {
        let m3u = find_export_submodule_by_shortcut("export-m3u").unwrap();
        assert_eq!(m3u.callback_name, "Export_M3U");
        assert_eq!(m3u.description, "M3U playlist export");

        let xspf = find_export_submodule_by_callback("xspf_export_playlist").unwrap();
        assert_eq!(xspf.shortcut, "export-xspf");
        assert_eq!(xspf.format, PlaylistExportFormat::Xspf);

        assert!(find_export_submodule_by_shortcut("export-pls").is_none());
        assert!(find_export_submodule_by_callback("Export_PLS").is_none());
    }

    #[test]
    fn dispatch_routes_all_formats_and_rejects_unknown() {
        let mut backend = MockExporter::new();
        let mut ctx = PlaylistExportContext::new();

        dispatch_playlist_export("export-m3u", &mut backend, &mut ctx).unwrap();
        assert_eq!(ctx.shortcut.as_deref(), Some("export-m3u"));

        dispatch_playlist_export("export-m3u8", &mut backend, &mut ctx).unwrap();
        dispatch_playlist_export("export-xspf", &mut backend, &mut ctx).unwrap();
        dispatch_playlist_export("export-html", &mut backend, &mut ctx).unwrap();

        assert_eq!(
            backend.called,
            vec![
                "Export_M3U",
                "Export_M3U8",
                "xspf_export_playlist",
                "Export_HTML"
            ]
        );

        let err = dispatch_playlist_export("export-unknown", &mut backend, &mut ctx)
            .expect_err("unknown shortcut must return NotFound");
        assert!(matches!(err, VlcError::NotFound(_)));
    }

    #[test]
    fn format_roundtrip_and_display() {
        for fmt in [
            PlaylistExportFormat::M3u,
            PlaylistExportFormat::M3u8,
            PlaylistExportFormat::Xspf,
            PlaylistExportFormat::Html,
        ] {
            assert_eq!(PlaylistExportFormat::from_shortcut(fmt.shortcut()), Some(fmt));
            assert_eq!(fmt.to_string(), fmt.description());
            assert!(!fmt.callback_name().is_empty());
        }
        assert_eq!(PlaylistExportFormat::from_shortcut(""), None);
    }
}
