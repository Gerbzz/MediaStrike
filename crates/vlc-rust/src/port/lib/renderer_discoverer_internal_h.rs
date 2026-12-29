//! Pure-Rust port of `videolan/vlc` `lib/renderer_discoverer_internal.h`.
//!
//! Upstream provenance: `lib/renderer_discoverer_internal.h` (LibVLC internal
//! renderer discoverer interface, Copyright © 2016 VLC authors and VideoLAN).
//! Licensed under GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`).
//!
//! In upstream C, `libvlc_renderer_item_t` is an opaque handle backed directly
//! by `vlc_renderer_item_t`, and `libvlc_renderer_item_to_vlc` unwraps the
//! LibVLC pointer back to the core VLC renderer item. In safe pure Rust,
//! [`LibvlcRendererItem`] wraps an `Arc<VlcRendererItem>` with reference
//! counting handled automatically and [`libvlc_renderer_item_to_vlc`] performs
//! the zero-cost safe unwrap.

use std::sync::Arc;

use crate::prelude::*;

/// Core renderer capability flag: renderer supports audio (`VLC_RENDERER_CAN_AUDIO`).
pub const VLC_RENDERER_CAN_AUDIO: u32 = 0x0001;
/// Core renderer capability flag: renderer supports video (`VLC_RENDERER_CAN_VIDEO`).
pub const VLC_RENDERER_CAN_VIDEO: u32 = 0x0002;

/// LibVLC renderer capability flag: renderer supports audio (`LIBVLC_RENDERER_CAN_AUDIO`).
pub const LIBVLC_RENDERER_CAN_AUDIO: u32 = VLC_RENDERER_CAN_AUDIO;
/// LibVLC renderer capability flag: renderer supports video (`LIBVLC_RENDERER_CAN_VIDEO`).
pub const LIBVLC_RENDERER_CAN_VIDEO: u32 = VLC_RENDERER_CAN_VIDEO;

// Mirrors `static_assert(VLC_RENDERER_CAN_AUDIO == LIBVLC_RENDERER_CAN_AUDIO && ...)`
// from `lib/renderer_discoverer.c`.
const _: () = assert!(
    VLC_RENDERER_CAN_AUDIO == LIBVLC_RENDERER_CAN_AUDIO
        && VLC_RENDERER_CAN_VIDEO == LIBVLC_RENDERER_CAN_VIDEO
);

/// Core VLC renderer item (`vlc_renderer_item_t` from `include/vlc_renderer_discovery.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcRendererItem {
    /// Untranslated renderer type (e.g., `"chromecast"`, `"upnp"`, `"airplay"`).
    pub item_type: String,
    /// Human-readable renderer name.
    pub name: String,
    /// Renderer target URI (must contain a valid protocol and host).
    pub uri: String,
    /// Optional extra stream-output (`sout`) options.
    pub extra_sout: Option<String>,
    /// Optional demux filter associated with this renderer.
    pub demux_filter: Option<String>,
    /// Optional icon URI for UI display.
    pub icon_uri: Option<String>,
    /// Capability bitmask (`VLC_RENDERER_CAN_AUDIO`, `VLC_RENDERER_CAN_VIDEO`).
    pub flags: u32,
}

impl VlcRendererItem {
    /// Creates a new core renderer item (`vlc_renderer_item_new`).
    pub fn new(
        item_type: impl Into<String>,
        name: impl Into<String>,
        uri: impl Into<String>,
        extra_sout: Option<String>,
        demux_filter: Option<String>,
        icon_uri: Option<String>,
        flags: u32,
    ) -> VlcResult<Self> {
        let item_type = item_type.into();
        let name = name.into();
        let uri = uri.into();

        if item_type.is_empty() {
            return Err(VlcError::InvalidArg("renderer item type must not be empty".to_string()));
        }
        if name.is_empty() {
            return Err(VlcError::InvalidArg("renderer item name must not be empty".to_string()));
        }
        if !uri.contains("://") {
            return Err(VlcError::InvalidArg("renderer item uri must contain a protocol scheme".to_string()));
        }

        Ok(Self {
            item_type,
            name,
            uri,
            extra_sout,
            demux_filter,
            icon_uri,
            flags,
        })
    }

    /// Returns the human-readable name (`vlc_renderer_item_name`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the untranslated type string (`vlc_renderer_item_type`).
    pub fn item_type(&self) -> &str {
        &self.item_type
    }

    /// Returns the target URI of the renderer item.
    pub fn uri(&self) -> &str {
        &self.uri
    }

    /// Returns any extra stream-output options.
    pub fn extra_sout(&self) -> Option<&str> {
        self.extra_sout.as_deref()
    }

    /// Returns the demux filter to use with this renderer (`vlc_renderer_item_demux_filter`).
    pub fn demux_filter(&self) -> Option<&str> {
        self.demux_filter.as_deref()
    }

    /// Returns the icon URI if set (`vlc_renderer_item_icon_uri`).
    pub fn icon_uri(&self) -> Option<&str> {
        self.icon_uri.as_deref()
    }

    /// Returns the capability bitmask (`vlc_renderer_item_flags`).
    pub fn flags(&self) -> u32 {
        self.flags
    }

    /// Returns `true` if the renderer can play audio.
    pub const fn can_audio(&self) -> bool {
        (self.flags & VLC_RENDERER_CAN_AUDIO) != 0
    }

    /// Returns `true` if the renderer can play video.
    pub const fn can_video(&self) -> bool {
        (self.flags & VLC_RENDERER_CAN_VIDEO) != 0
    }
}

/// Opaque LibVLC renderer item handle (`libvlc_renderer_item_t`).
///
/// Wraps an `Arc<VlcRendererItem>` so retaining and releasing references matches
/// `vlc_renderer_item_hold` / `vlc_renderer_item_release` safely.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibvlcRendererItem(Arc<VlcRendererItem>);

impl LibvlcRendererItem {
    /// Wraps an existing [`VlcRendererItem`] in a reference-counted LibVLC handle.
    pub fn new(item: VlcRendererItem) -> Self {
        Self(Arc::new(item))
    }

    /// Wraps a shared [`Arc<VlcRendererItem>`] as a [`LibvlcRendererItem`].
    pub fn from_vlc(item: Arc<VlcRendererItem>) -> Self {
        Self(item)
    }

    /// Retains a new reference to this renderer item (`libvlc_renderer_item_retain`).
    pub fn retain(&self) -> Self {
        Self(Arc::clone(&self.0))
    }

    /// Borrows the underlying core [`VlcRendererItem`].
    pub fn as_vlc(&self) -> &VlcRendererItem {
        &self.0
    }

    /// Consumes this handle and returns the underlying shared [`Arc<VlcRendererItem>`].
    pub fn into_vlc(self) -> Arc<VlcRendererItem> {
        self.0
    }

    /// Returns the human-readable name (`libvlc_renderer_item_name`).
    pub fn name(&self) -> &str {
        self.0.name()
    }

    /// Returns the untranslated type string (`libvlc_renderer_item_type`).
    pub fn item_type(&self) -> &str {
        self.0.item_type()
    }

    /// Returns the icon URI if set (`libvlc_renderer_item_icon_uri`).
    pub fn icon_uri(&self) -> Option<&str> {
        self.0.icon_uri()
    }

    /// Returns the capability bitmask (`libvlc_renderer_item_flags`).
    pub fn flags(&self) -> u32 {
        self.0.flags()
    }

    /// Returns `true` if the renderer supports audio.
    pub fn can_audio(&self) -> bool {
        self.0.can_audio()
    }

    /// Returns `true` if the renderer supports video.
    pub fn can_video(&self) -> bool {
        self.0.can_video()
    }
}

impl From<VlcRendererItem> for LibvlcRendererItem {
    fn from(item: VlcRendererItem) -> Self {
        Self::new(item)
    }
}

impl From<Arc<VlcRendererItem>> for LibvlcRendererItem {
    fn from(item: Arc<VlcRendererItem>) -> Self {
        Self::from_vlc(item)
    }
}

impl From<LibvlcRendererItem> for Arc<VlcRendererItem> {
    fn from(item: LibvlcRendererItem) -> Self {
        item.into_vlc()
    }
}

impl AsRef<VlcRendererItem> for LibvlcRendererItem {
    fn as_ref(&self) -> &VlcRendererItem {
        self.as_vlc()
    }
}

/// Converts an optional [`LibvlcRendererItem`] reference into its underlying
/// core [`VlcRendererItem`] reference (`libvlc_renderer_item_to_vlc`).
///
/// Mirrors the C declaration in `lib/renderer_discoverer_internal.h`:
/// ```c
/// vlc_renderer_item_t *libvlc_renderer_item_to_vlc( libvlc_renderer_item_t *p_item );
/// ```
pub fn libvlc_renderer_item_to_vlc(p_item: Option<&LibvlcRendererItem>) -> Option<&VlcRendererItem> {
    p_item.map(LibvlcRendererItem::as_vlc)
}

/// Converts an optional [`LibvlcRendererItem`] into a shared core
/// [`Arc<VlcRendererItem>`], returning `VlcError::InvalidArg` when `None`.
pub fn libvlc_renderer_item_to_vlc_shared(
    p_item: Option<&LibvlcRendererItem>,
) -> VlcResult<Arc<VlcRendererItem>> {
    p_item
        .map(|item| Arc::clone(&item.0))
        .ok_or_else(|| VlcError::InvalidArg("null libvlc_renderer_item_t".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capability_flags_match_core_and_libvlc() {
        assert_eq!(VLC_RENDERER_CAN_AUDIO, 0x0001);
        assert_eq!(VLC_RENDERER_CAN_VIDEO, 0x0002);
        assert_eq!(LIBVLC_RENDERER_CAN_AUDIO, VLC_RENDERER_CAN_AUDIO);
        assert_eq!(LIBVLC_RENDERER_CAN_VIDEO, VLC_RENDERER_CAN_VIDEO);
    }

    #[test]
    fn libvlc_renderer_item_to_vlc_round_trip_and_none() {
        assert!(libvlc_renderer_item_to_vlc(None).is_none());
        assert!(matches!(
            libvlc_renderer_item_to_vlc_shared(None),
            Err(VlcError::InvalidArg(_))
        ));

        let core = VlcRendererItem::new(
            "chromecast",
            "Living Room TV",
            "chromecast://192.168.1.42:8009",
            Some("mux=mkv".to_string()),
            Some("cc_demux".to_string()),
            Some("http://192.168.1.42:8008/icon.png".to_string()),
            LIBVLC_RENDERER_CAN_AUDIO | LIBVLC_RENDERER_CAN_VIDEO,
        )
        .expect("valid renderer item");

        let libvlc_item = LibvlcRendererItem::new(core.clone());
        let unwrapped = libvlc_renderer_item_to_vlc(Some(&libvlc_item)).expect("non-null item");

        assert_eq!(unwrapped, &core);
        assert_eq!(unwrapped.name(), "Living Room TV");
        assert_eq!(unwrapped.item_type(), "chromecast");
        assert!(unwrapped.can_audio());
        assert!(unwrapped.can_video());

        let retained = libvlc_item.retain();
        let shared = libvlc_renderer_item_to_vlc_shared(Some(&retained)).expect("shared arc");
        assert_eq!(&*shared, &core);
    }

    #[test]
    fn renderer_item_rejects_invalid_inputs() {
        assert!(matches!(
            VlcRendererItem::new("", "TV", "chromecast://host", None, None, None, 0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            VlcRendererItem::new("chromecast", "", "chromecast://host", None, None, None, 0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            VlcRendererItem::new("chromecast", "TV", "invalid-uri", None, None, None, 0),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
