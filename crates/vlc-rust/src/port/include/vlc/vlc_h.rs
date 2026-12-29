//! Pure-Rust port of `videolan/vlc` upstream header `include/vlc/vlc.h`.
//!
//! Global umbrella header for the `libvlc` external API.
//!
//! Upstream provenance:
//! - File: `include/vlc/vlc.h`
//! - Copyright (C) 1998-2008 VLC authors and VideoLAN
//! - Authors: Vincent Seguin, Samuel Hocevar, Gildas Bazin,
//!   Derk-Jan Hartman, Pierre d'Herbemont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::fmt;

use crate::prelude::*;

/// Header include-guard constant matching `#define VLC_VLC_H 1`.
pub const VLC_VLC_H: u32 = 1;

/// Ordered list of `libvlc` public API headers included by `include/vlc/vlc.h`.
pub const LIBVLC_UMBRELLA_HEADERS: [&str; 11] = [
    "libvlc.h",
    "libvlc_renderer_discoverer.h",
    "libvlc_picture.h",
    "libvlc_media.h",
    "libvlc_media_player.h",
    "libvlc_media_list.h",
    "libvlc_media_list_player.h",
    "libvlc_media_discoverer.h",
    "libvlc_dialog.h",
    "libvlc_downloader.h",
    "libvlc_version.h",
];

/// Enumeration of every public `libvlc` API header aggregated by `include/vlc/vlc.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum LibVlcHeaderModule {
    /// Core `libvlc` instance, logging, and lifecycle API (`libvlc.h`).
    Core,
    /// Renderer discovery API (`libvlc_renderer_discoverer.h`).
    RendererDiscoverer,
    /// Picture and thumbnail representation API (`libvlc_picture.h`).
    Picture,
    /// Media descriptor, tracks, and metadata API (`libvlc_media.h`).
    Media,
    /// Media player playback, audio/video/spu control API (`libvlc_media_player.h`).
    MediaPlayer,
    /// Media list container API (`libvlc_media_list.h`).
    MediaList,
    /// Media list sequential/looping player API (`libvlc_media_list_player.h`).
    MediaListPlayer,
    /// Media source discoverer API (`libvlc_media_discoverer.h`).
    MediaDiscoverer,
    /// User interaction dialog callback API (`libvlc_dialog.h`).
    Dialog,
    /// Media/stream downloader API (`libvlc_downloader.h`).
    Downloader,
    /// Compile-time and runtime version macros (`libvlc_version.h`).
    Version,
}

impl LibVlcHeaderModule {
    /// All 11 sub-headers in exact upstream `#include` order from `include/vlc/vlc.h`.
    pub const ALL: [Self; 11] = [
        Self::Core,
        Self::RendererDiscoverer,
        Self::Picture,
        Self::Media,
        Self::MediaPlayer,
        Self::MediaList,
        Self::MediaListPlayer,
        Self::MediaDiscoverer,
        Self::Dialog,
        Self::Downloader,
        Self::Version,
    ];

    /// Returns the upstream C header filename included by `include/vlc/vlc.h`.
    pub const fn header_name(self) -> &'static str {
        match self {
            Self::Core => "libvlc.h",
            Self::RendererDiscoverer => "libvlc_renderer_discoverer.h",
            Self::Picture => "libvlc_picture.h",
            Self::Media => "libvlc_media.h",
            Self::MediaPlayer => "libvlc_media_player.h",
            Self::MediaList => "libvlc_media_list.h",
            Self::MediaListPlayer => "libvlc_media_list_player.h",
            Self::MediaDiscoverer => "libvlc_media_discoverer.h",
            Self::Dialog => "libvlc_dialog.h",
            Self::Downloader => "libvlc_downloader.h",
            Self::Version => "libvlc_version.h",
        }
    }

    /// Returns the corresponding pure-Rust port module stem under `port::include::vlc`.
    pub const fn rust_module_name(self) -> &'static str {
        match self {
            Self::Core => "libvlc_h",
            Self::RendererDiscoverer => "libvlc_renderer_discoverer_h",
            Self::Picture => "libvlc_picture_h",
            Self::Media => "libvlc_media_h",
            Self::MediaPlayer => "libvlc_media_player_h",
            Self::MediaList => "libvlc_media_list_h",
            Self::MediaListPlayer => "libvlc_media_list_player_h",
            Self::MediaDiscoverer => "libvlc_media_discoverer_h",
            Self::Dialog => "libvlc_dialog_h",
            Self::Downloader => "libvlc_downloader_h",
            Self::Version => "libvlc_version_h",
        }
    }

    /// Returns the zero-based `#include` order index within `include/vlc/vlc.h`.
    pub const fn include_order(self) -> usize {
        match self {
            Self::Core => 0,
            Self::RendererDiscoverer => 1,
            Self::Picture => 2,
            Self::Media => 3,
            Self::MediaPlayer => 4,
            Self::MediaList => 5,
            Self::MediaListPlayer => 6,
            Self::MediaDiscoverer => 7,
            Self::Dialog => 8,
            Self::Downloader => 9,
            Self::Version => 10,
        }
    }

    /// Parses a header filename (with or without `vlc/` prefix) into a [`LibVlcHeaderModule`].
    pub fn from_header_name(name: &str) -> VlcResult<Self> {
        let trimmed = name.trim().strip_prefix("vlc/").unwrap_or(name.trim());
        match trimmed {
            "libvlc.h" => Ok(Self::Core),
            "libvlc_renderer_discoverer.h" => Ok(Self::RendererDiscoverer),
            "libvlc_picture.h" => Ok(Self::Picture),
            "libvlc_media.h" => Ok(Self::Media),
            "libvlc_media_player.h" => Ok(Self::MediaPlayer),
            "libvlc_media_list.h" => Ok(Self::MediaList),
            "libvlc_media_list_player.h" => Ok(Self::MediaListPlayer),
            "libvlc_media_discoverer.h" => Ok(Self::MediaDiscoverer),
            "libvlc_dialog.h" => Ok(Self::Dialog),
            "libvlc_downloader.h" => Ok(Self::Downloader),
            "libvlc_version.h" => Ok(Self::Version),
            _ => Err(VlcError::NotFound(format!(
                "unknown libvlc umbrella header: {name}"
            ))),
        }
    }
}

impl fmt::Display for LibVlcHeaderModule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.header_name())
    }
}

/// Self-contained descriptor of the `include/vlc/vlc.h` external API umbrella.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibVlcUmbrellaManifest {
    /// Upstream header guard value (`VLC_VLC_H`).
    pub guard_macro: u32,
    /// Ordered list of sub-headers exposed by `vlc.h`.
    pub headers: Vec<LibVlcHeaderModule>,
    /// Shared VLC tick clock frequency (`CLOCK_FREQ`).
    pub api_tick_freq: i64,
}

impl Default for LibVlcUmbrellaManifest {
    fn default() -> Self {
        Self::new()
    }
}

impl LibVlcUmbrellaManifest {
    /// Constructs the canonical `libvlc` umbrella manifest matching `include/vlc/vlc.h`.
    pub fn new() -> Self {
        Self {
            guard_macro: VLC_VLC_H,
            headers: LibVlcHeaderModule::ALL.to_vec(),
            api_tick_freq: CLOCK_FREQ,
        }
    }

    /// Returns `true` if `module` is included in this umbrella manifest.
    pub fn contains(&self, module: LibVlcHeaderModule) -> bool {
        self.headers.contains(&module)
    }

    /// Resolves a header name against the umbrella's included headers.
    pub fn resolve_header(&self, name: &str) -> VlcResult<LibVlcHeaderModule> {
        let parsed = LibVlcHeaderModule::from_header_name(name)?;
        if self.contains(parsed) {
            Ok(parsed)
        } else {
            Err(VlcError::NotFound(format!(
                "header not active in umbrella manifest: {name}"
            )))
        }
    }

    /// Returns all header filenames in upstream include order.
    pub fn header_names(&self) -> Vec<&'static str> {
        self.headers.iter().map(|m| m.header_name()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guard_and_include_order_match_upstream() {
        assert_eq!(VLC_VLC_H, 1);
        assert_eq!(LIBVLC_UMBRELLA_HEADERS.len(), 11);
        assert_eq!(LibVlcHeaderModule::ALL.len(), 11);

        for (idx, (module, expected_name)) in LibVlcHeaderModule::ALL
            .iter()
            .zip(LIBVLC_UMBRELLA_HEADERS.iter())
            .enumerate()
        {
            assert_eq!(module.include_order(), idx);
            assert_eq!(module.header_name(), *expected_name);
        }
    }

    #[test]
    fn header_name_parsing_and_rust_module_mapping() {
        assert_eq!(
            LibVlcHeaderModule::from_header_name("libvlc_media_player.h").unwrap(),
            LibVlcHeaderModule::MediaPlayer
        );
        assert_eq!(
            LibVlcHeaderModule::from_header_name("vlc/libvlc_version.h").unwrap(),
            LibVlcHeaderModule::Version
        );
        assert_eq!(
            LibVlcHeaderModule::Downloader.rust_module_name(),
            "libvlc_downloader_h"
        );
        assert_eq!(LibVlcHeaderModule::Core.to_string(), "libvlc.h");

        let err = LibVlcHeaderModule::from_header_name("libvlc_nonexistent.h").unwrap_err();
        assert!(matches!(err, VlcError::NotFound(_)));
    }

    #[test]
    fn umbrella_manifest_exposes_all_headers_and_clock() {
        let manifest = LibVlcUmbrellaManifest::default();
        assert_eq!(manifest.guard_macro, VLC_VLC_H);
        assert_eq!(manifest.api_tick_freq, CLOCK_FREQ);
        assert_eq!(manifest.header_names().as_slice(), &LIBVLC_UMBRELLA_HEADERS);
        assert!(manifest.contains(LibVlcHeaderModule::Dialog));
        assert_eq!(
            manifest.resolve_header("libvlc_picture.h").unwrap(),
            LibVlcHeaderModule::Picture
        );
        assert_eq!(vlc_tick_from_sec(1), manifest.api_tick_freq);
    }
}
