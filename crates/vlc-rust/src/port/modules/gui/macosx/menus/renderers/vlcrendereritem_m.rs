//! Pure-Rust port of `modules/gui/macosx/menus/renderers/VLCRendererItem.m` from `videolan/vlc`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/menus/renderers/VLCRendererItem.m` (and `VLCRendererItem.h`)
//! - Copyright (C) 2016, 2019 VLC authors and VideoLAN
//! - Author: Marvin Scholz <epirat07 at gmail dot com>
//! - License: GPL-2.0-or-later (compatible with upstream VLC GPL-2.0-or-later / LGPL-2.1-or-later)
//!
//! Safe Rust wrapper around an immutable reference-counted renderer item
//! (`vlc_renderer_item_t`), exposing its display name, sout identifier,
//! icon URI, raw and user-readable types, capability flags, player-controller
//! attachment hook, and identity-based equality.

use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Renderer capability flag: item supports audio playback (`VLC_RENDERER_CAN_AUDIO`).
pub const VLC_RENDERER_CAN_AUDIO: i32 = 0x0001;

/// Renderer capability flag: item supports video playback (`VLC_RENDERER_CAN_VIDEO`).
pub const VLC_RENDERER_CAN_VIDEO: i32 = 0x0002;

/// Known upstream renderer type identifier for DLNA (`"stream_out_dlna"`).
pub const RENDERER_TYPE_DLNA: &str = "stream_out_dlna";

/// Known upstream renderer type identifier for Chromecast (`"chromecast"`).
pub const RENDERER_TYPE_CHROMECAST: &str = "chromecast";

/// Immutable core data of an underlying `vlc_renderer_item_t`.
///
/// Managed behind an [`Arc`] so multiple [`VlcRendererItem`] wrappers can
/// hold shared references (`vlc_renderer_item_hold` / `vlc_renderer_item_release`)
/// and compare identity via [`Arc::ptr_eq`].
#[derive(Debug, Clone)]
pub struct VlcRendererItemData {
    item_type: String,
    name: String,
    sout: String,
    demux_filter: String,
    icon_uri: String,
    capability_flags: i32,
}

impl VlcRendererItemData {
    /// Creates a new renderer item descriptor (`vlc_renderer_item_new`).
    pub fn new(
        item_type: impl Into<String>,
        name: impl Into<String>,
        sout: impl Into<String>,
        demux_filter: impl Into<String>,
        icon_uri: impl Into<String>,
        capability_flags: i32,
    ) -> Self {
        Self {
            item_type: item_type.into(),
            name: name.into(),
            sout: sout.into(),
            demux_filter: demux_filter.into(),
            icon_uri: icon_uri.into(),
            capability_flags,
        }
    }

    /// Returns the human-readable name (`vlc_renderer_item_name`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the sout identifier (`vlc_renderer_item_sout`).
    pub fn sout(&self) -> &str {
        &self.sout
    }

    /// Returns the raw renderer type (`vlc_renderer_item_type`).
    pub fn item_type(&self) -> &str {
        &self.item_type
    }

    /// Returns the demux filter string (`vlc_renderer_item_demux_filter`).
    pub fn demux_filter(&self) -> &str {
        &self.demux_filter
    }

    /// Returns the icon URI (`vlc_renderer_item_icon_uri`).
    pub fn icon_uri(&self) -> &str {
        &self.icon_uri
    }

    /// Returns the capability bitmask (`vlc_renderer_item_flags`).
    pub fn flags(&self) -> i32 {
        self.capability_flags
    }
}

/// Trait abstracting `VLCPlayerController`'s `-setRendererItem:` method.
pub trait RendererPlayerController {
    /// Assigns (or clears when `None`) the active renderer item on the player controller.
    fn set_renderer_item(&mut self, item: Option<Arc<VlcRendererItemData>>);
}

/// Pure-Rust equivalent of macOS `VLCRendererItem` wrapping `vlc_renderer_item_t`.
///
/// Cloning increments the underlying reference count (`vlc_renderer_item_hold`),
/// and dropping decrements it (`vlc_renderer_item_release`).
#[derive(Debug, Clone)]
pub struct VlcRendererItem {
    renderer_item: Arc<VlcRendererItemData>,
}

impl VlcRendererItem {
    /// Initializes a `VlcRendererItem` from an optional underlying `vlc_renderer_item_t`.
    ///
    /// Mirrors `-[VLCRendererItem initWithRendererItem:]`: rejects `None`
    /// (`NSInvalidArgumentException`) with [`VlcError::InvalidArg`] and holds
    /// a reference to the underlying item via [`Arc::clone`].
    pub fn with_renderer_item(item: Option<Arc<VlcRendererItemData>>) -> VlcResult<Self> {
        let renderer_item = item.ok_or_else(|| {
            VlcError::InvalidArg("item must not be nil".to_string())
        })?;
        Ok(Self { renderer_item })
    }

    /// Convenience constructor taking a non-null [`Arc<VlcRendererItemData>`].
    pub fn new(renderer_item: Arc<VlcRendererItemData>) -> Self {
        Self { renderer_item }
    }

    /// Returns a reference to the underlying `vlc_renderer_item_t` handle.
    pub fn renderer_item(&self) -> &Arc<VlcRendererItemData> {
        &self.renderer_item
    }

    /// Returns the human-readable description string matching
    /// `-[VLCRendererItem description]`.
    pub fn description(&self) -> String {
        format!(
            "VLCRendererItem: name: {}, type: {}",
            self.name(),
            self.item_type()
        )
    }

    /// Returns the renderer name (`-[VLCRendererItem name]`).
    pub fn name(&self) -> &str {
        self.renderer_item.name()
    }

    /// Returns the renderer sout identifier (`-[VLCRendererItem identifier]`).
    pub fn identifier(&self) -> &str {
        self.renderer_item.sout()
    }

    /// Returns the renderer icon URI (`-[VLCRendererItem iconURI]`).
    pub fn icon_uri(&self) -> &str {
        self.renderer_item.icon_uri()
    }

    /// Returns the raw renderer type (`-[VLCRendererItem type]`).
    pub fn item_type(&self) -> &str {
        self.renderer_item.item_type()
    }

    /// Returns a user-readable renderer type (`-[VLCRendererItem userReadableType]`).
    ///
    /// Maps `"stream_out_dlna"` to `"DLNA"` and `"chromecast"` to `"Chromecast"`,
    /// returning the raw type string for any other renderer type.
    pub fn user_readable_type(&self) -> &str {
        match self.item_type() {
            RENDERER_TYPE_DLNA => "DLNA",
            RENDERER_TYPE_CHROMECAST => "Chromecast",
            other => other,
        }
    }

    /// Returns the capability bitmask (`-[VLCRendererItem capabilityFlags]`).
    pub fn capability_flags(&self) -> i32 {
        self.renderer_item.flags()
    }

    /// Returns `true` if `VLC_RENDERER_CAN_AUDIO` is set in `capability_flags`.
    pub fn can_audio(&self) -> bool {
        (self.capability_flags() & VLC_RENDERER_CAN_AUDIO) != 0
    }

    /// Returns `true` if `VLC_RENDERER_CAN_VIDEO` is set in `capability_flags`.
    pub fn can_video(&self) -> bool {
        (self.capability_flags() & VLC_RENDERER_CAN_VIDEO) != 0
    }

    /// Sets this renderer item as the active renderer for `player_controller`
    /// (`-[VLCRendererItem setRendererForPlayerController:]`).
    pub fn set_renderer_for_player_controller<P: RendererPlayerController + ?Sized>(
        &self,
        player_controller: &mut P,
    ) {
        player_controller.set_renderer_item(Some(Arc::clone(&self.renderer_item)));
    }
}

impl fmt::Display for VlcRendererItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VLCRendererItem: name: {}, type: {}",
            self.name(),
            self.item_type()
        )
    }
}

impl PartialEq for VlcRendererItem {
    /// Mirrors `-[VLCRendererItem isEqual:]`: two items are equal if and only
    /// if they wrap the exact same underlying `vlc_renderer_item_t` instance.
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.renderer_item, &other.renderer_item)
    }
}

impl Eq for VlcRendererItem {}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockPlayerController {
        active_renderer: Option<Arc<VlcRendererItemData>>,
    }

    impl RendererPlayerController for MockPlayerController {
        fn set_renderer_item(&mut self, item: Option<Arc<VlcRendererItemData>>) {
            self.active_renderer = item;
        }
    }

    #[test]
    fn reject_nil_renderer_item() {
        let err = VlcRendererItem::with_renderer_item(None).unwrap_err();
        assert_eq!(
            err,
            VlcError::InvalidArg("item must not be nil".to_string())
        );
    }

    #[test]
    fn properties_and_user_readable_type_mapping() {
        let dlna = VlcRendererItem::new(Arc::new(VlcRendererItemData::new(
            "stream_out_dlna",
            "Living Room TV",
            "#dlna{ip=192.168.1.50}",
            "",
            "http://192.168.1.50/icon.png",
            VLC_RENDERER_CAN_AUDIO | VLC_RENDERER_CAN_VIDEO,
        )));

        assert_eq!(dlna.name(), "Living Room TV");
        assert_eq!(dlna.identifier(), "#dlna{ip=192.168.1.50}");
        assert_eq!(dlna.icon_uri(), "http://192.168.1.50/icon.png");
        assert_eq!(dlna.item_type(), "stream_out_dlna");
        assert_eq!(dlna.user_readable_type(), "DLNA");
        assert_eq!(
            dlna.capability_flags(),
            VLC_RENDERER_CAN_AUDIO | VLC_RENDERER_CAN_VIDEO
        );
        assert!(dlna.can_audio());
        assert!(dlna.can_video());
        assert_eq!(
            dlna.description(),
            "VLCRendererItem: name: Living Room TV, type: stream_out_dlna"
        );
        assert_eq!(dlna.to_string(), dlna.description());

        let chromecast = VlcRendererItem::new(Arc::new(VlcRendererItemData::new(
            "chromecast",
            "Bedroom Speaker",
            "#chromecast{ip=192.168.1.60}",
            "cc_demux",
            "",
            VLC_RENDERER_CAN_AUDIO,
        )));
        assert_eq!(chromecast.user_readable_type(), "Chromecast");
        assert!(chromecast.can_audio());
        assert!(!chromecast.can_video());

        let custom = VlcRendererItem::new(Arc::new(VlcRendererItemData::new(
            "airplay",
            "Studio Monitor",
            "#raop{ip=192.168.1.70}",
            "",
            "",
            VLC_RENDERER_CAN_AUDIO,
        )));
        assert_eq!(custom.user_readable_type(), "airplay");
    }

    #[test]
    fn pointer_identity_equality_and_refcount_hold() {
        let shared = Arc::new(VlcRendererItemData::new(
            "chromecast",
            "Cast",
            "#chromecast{ip=10.0.0.2}",
            "",
            "",
            VLC_RENDERER_CAN_AUDIO | VLC_RENDERER_CAN_VIDEO,
        ));
        let distinct = Arc::new(VlcRendererItemData::new(
            "chromecast",
            "Cast",
            "#chromecast{ip=10.0.0.2}",
            "",
            "",
            VLC_RENDERER_CAN_AUDIO | VLC_RENDERER_CAN_VIDEO,
        ));

        let item_a = VlcRendererItem::with_renderer_item(Some(Arc::clone(&shared))).unwrap();
        let item_b = VlcRendererItem::with_renderer_item(Some(Arc::clone(&shared))).unwrap();
        let item_c = VlcRendererItem::with_renderer_item(Some(distinct)).unwrap();

        assert_eq!(item_a, item_b);
        assert_ne!(item_a, item_c);
        assert_eq!(Arc::strong_count(&shared), 3);

        drop(item_b);
        assert_eq!(Arc::strong_count(&shared), 2);
    }

    #[test]
    fn set_renderer_for_player_controller_assigns_shared_handle() {
        let shared = Arc::new(VlcRendererItemData::new(
            "stream_out_dlna",
            "Kitchen TV",
            "#dlna{ip=10.0.0.3}",
            "",
            "",
            VLC_RENDERER_CAN_VIDEO,
        ));
        let item = VlcRendererItem::new(Arc::clone(&shared));
        let mut controller = MockPlayerController::default();

        item.set_renderer_for_player_controller(&mut controller);
        let assigned = controller
            .active_renderer
            .as_ref()
            .expect("renderer should be set on controller");
        assert!(Arc::ptr_eq(assigned, &shared));
    }
}
