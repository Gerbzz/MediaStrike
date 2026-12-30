//! Pure-Rust port of `videolan/vlc` header `modules/gui/macosx/menus/renderers/VLCRendererItem.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/menus/renderers/VLCRendererItem.h`
//! - Copyright (C) 2016, 2019 VLC authors and VideoLAN
//! - Author: Marvin Scholz <epirat07 at gmail dot com>
//! - License: GPL-2.0-or-later (within the `vlc-rust` LGPL-2.1-or-later / GPL-2.0-or-later crate)
//!
//! `VlcRendererItem` wraps a reference-counted `VlcRendererItemInner` (`vlc_renderer_item_t`)
//! and manages its lifetime via `Arc` (`vlc_renderer_item_hold` / `vlc_renderer_item_release`).

use std::fmt;
use std::sync::Arc;

use crate::prelude::{VlcError, VlcResult};

/// Capability flag indicating the renderer supports audio playback (`VLC_RENDERER_CAN_AUDIO`).
pub const VLC_RENDERER_CAN_AUDIO: i32 = 0x0001;

/// Capability flag indicating the renderer supports video playback (`VLC_RENDERER_CAN_VIDEO`).
pub const VLC_RENDERER_CAN_VIDEO: i32 = 0x0002;

/// Pure-Rust representation of `vlc_renderer_item_t` metadata and capability flags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcRendererItemInner {
    name: String,
    identifier: String,
    renderer_type: String,
    icon_uri: String,
    capability_flags: i32,
}

impl VlcRendererItemInner {
    /// Creates a new renderer item descriptor.
    pub fn new(
        name: impl Into<String>,
        identifier: impl Into<String>,
        renderer_type: impl Into<String>,
        icon_uri: impl Into<String>,
        capability_flags: i32,
    ) -> Self {
        Self {
            name: name.into(),
            identifier: identifier.into(),
            renderer_type: renderer_type.into(),
            icon_uri: icon_uri.into(),
            capability_flags,
        }
    }

    /// Creates a validated renderer item descriptor, rejecting empty names or types.
    pub fn try_new(
        name: impl Into<String>,
        identifier: impl Into<String>,
        renderer_type: impl Into<String>,
        icon_uri: impl Into<String>,
        capability_flags: i32,
    ) -> VlcResult<Self> {
        let name = name.into();
        let renderer_type = renderer_type.into();
        if name.trim().is_empty() {
            return Err(VlcError::InvalidArg("renderer item name must not be empty".to_owned()));
        }
        if renderer_type.trim().is_empty() {
            return Err(VlcError::InvalidArg("renderer item type must not be empty".to_owned()));
        }
        Ok(Self {
            name,
            identifier: identifier.into(),
            renderer_type,
            icon_uri: icon_uri.into(),
            capability_flags,
        })
    }

    /// Human-readable name of the renderer item (`vlc_renderer_item_name`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Southbound / output identifier of the renderer item (`vlc_renderer_item_sout`).
    pub fn identifier(&self) -> &str {
        &self.identifier
    }

    /// Technical type string of the renderer item (`vlc_renderer_item_type`).
    pub fn renderer_type(&self) -> &str {
        &self.renderer_type
    }

    /// Icon URI of the renderer item (`vlc_renderer_item_icon_uri`).
    pub fn icon_uri(&self) -> &str {
        &self.icon_uri
    }

    /// Capability bitmask (`VLC_RENDERER_CAN_AUDIO` | `VLC_RENDERER_CAN_VIDEO`).
    pub fn capability_flags(&self) -> i32 {
        self.capability_flags
    }
}

/// Abstract receiver interface mirroring the forward-declared `@class VLCPlayerController`
/// target accepted by `-[VLCRendererItem setRendererForPlayerController:]`.
pub trait VlcPlayerControllerRendererTarget {
    /// Assigns or clears the active renderer item for the player controller.
    fn set_renderer_item(&mut self, item: Option<Arc<VlcRendererItemInner>>);

    /// Returns the currently assigned renderer item, if any.
    fn renderer_item(&self) -> Option<&Arc<VlcRendererItemInner>>;
}

/// Lightweight player controller handle tracking the active renderer item.
#[derive(Debug, Clone, Default)]
pub struct VlcPlayerController {
    active_renderer: Option<Arc<VlcRendererItemInner>>,
}

impl VlcPlayerController {
    /// Creates a new player controller handle with no active renderer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears the active renderer on the player controller.
    pub fn clear_renderer_item(&mut self) {
        self.active_renderer = None;
    }
}

impl VlcPlayerControllerRendererTarget for VlcPlayerController {
    fn set_renderer_item(&mut self, item: Option<Arc<VlcRendererItemInner>>) {
        self.active_renderer = item;
    }

    fn renderer_item(&self) -> Option<&Arc<VlcRendererItemInner>> {
        self.active_renderer.as_ref()
    }
}

/// Wrapper struct for `vlc_renderer_item_t` mirroring `VLCRendererItem`.
///
/// Initialized with a renderer item (typically received from a renderer discovery event)
/// and manages its reference-counted lifetime via `Arc`.
#[derive(Debug, Clone)]
pub struct VlcRendererItem {
    renderer_item: Arc<VlcRendererItemInner>,
}

impl VlcRendererItem {
    /// Initializes the wrapper with an optional renderer item, mirroring
    /// `-[VLCRendererItem initWithRendererItem:]` and rejecting `None`.
    pub fn init_with_renderer_item(item: Option<Arc<VlcRendererItemInner>>) -> VlcResult<Self> {
        let renderer_item = item.ok_or_else(|| {
            VlcError::InvalidArg("item must not be nil".to_owned())
        })?;
        Ok(Self { renderer_item })
    }

    /// Initializes the wrapper directly from a held `Arc<VlcRendererItemInner>`.
    pub fn from_item(item: Arc<VlcRendererItemInner>) -> Self {
        Self {
            renderer_item: item,
        }
    }

    /// Returns a reference to the underlying `vlc_renderer_item_t` handle.
    pub fn renderer_item(&self) -> &Arc<VlcRendererItemInner> {
        &self.renderer_item
    }

    /// Returns the name of the renderer item.
    pub fn name(&self) -> &str {
        self.renderer_item.name()
    }

    /// Returns the identifier (`sout` target) of the renderer item.
    pub fn identifier(&self) -> &str {
        self.renderer_item.identifier()
    }

    /// Returns the type of the renderer item.
    pub fn renderer_type(&self) -> &str {
        self.renderer_item.renderer_type()
    }

    /// Returns a user-readable renderer type label (`DLNA`, `Chromecast`, or the raw type).
    pub fn user_readable_type(&self) -> &str {
        match self.renderer_item.renderer_type() {
            "stream_out_dlna" => "DLNA",
            "chromecast" => "Chromecast",
            other => other,
        }
    }

    /// Returns the icon URI of the renderer item.
    pub fn icon_uri(&self) -> &str {
        self.renderer_item.icon_uri()
    }

    /// Returns flags indicating capabilities of the renderer item
    /// (`VLC_RENDERER_CAN_AUDIO`, `VLC_RENDERER_CAN_VIDEO`).
    pub fn capability_flags(&self) -> i32 {
        self.renderer_item.capability_flags()
    }

    /// Returns `true` if `VLC_RENDERER_CAN_AUDIO` is set in `capability_flags`.
    pub fn can_audio(&self) -> bool {
        (self.capability_flags() & VLC_RENDERER_CAN_AUDIO) != 0
    }

    /// Returns `true` if `VLC_RENDERER_CAN_VIDEO` is set in `capability_flags`.
    pub fn can_video(&self) -> bool {
        (self.capability_flags() & VLC_RENDERER_CAN_VIDEO) != 0
    }

    /// Sets the renderer represented by this `VlcRendererItem` as active
    /// for the given player controller.
    pub fn set_renderer_for_player_controller<P: VlcPlayerControllerRendererTarget>(
        &self,
        player_controller: &mut P,
    ) {
        player_controller.set_renderer_item(Some(Arc::clone(&self.renderer_item)));
    }
}

impl PartialEq for VlcRendererItem {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.renderer_item, &other.renderer_item)
    }
}

impl Eq for VlcRendererItem {}

impl fmt::Display for VlcRendererItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VLCRendererItem: name: {}, type: {}",
            self.name(),
            self.renderer_type()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_inner(renderer_type: &str, flags: i32) -> Arc<VlcRendererItemInner> {
        Arc::new(VlcRendererItemInner::new(
            "Living Room TV",
            "chromecast{ip=192.168.1.50,port=8009}",
            renderer_type,
            "http://192.168.1.50/icon.png",
            flags,
        ))
    }

    #[test]
    fn init_rejects_none_and_preserves_properties() {
        assert!(matches!(
            VlcRendererItem::init_with_renderer_item(None),
            Err(VlcError::InvalidArg(_))
        ));

        let inner = sample_inner("chromecast", VLC_RENDERER_CAN_AUDIO | VLC_RENDERER_CAN_VIDEO);
        let item = VlcRendererItem::init_with_renderer_item(Some(Arc::clone(&inner)))
            .expect("valid renderer item");

        assert_eq!(item.name(), "Living Room TV");
        assert_eq!(item.identifier(), "chromecast{ip=192.168.1.50,port=8009}");
        assert_eq!(item.renderer_type(), "chromecast");
        assert_eq!(item.user_readable_type(), "Chromecast");
        assert_eq!(item.icon_uri(), "http://192.168.1.50/icon.png");
        assert_eq!(
            item.capability_flags(),
            VLC_RENDERER_CAN_AUDIO | VLC_RENDERER_CAN_VIDEO
        );
        assert!(item.can_audio());
        assert!(item.can_video());
    }

    #[test]
    fn user_readable_type_and_capability_flags() {
        let dlna = VlcRendererItem::from_item(sample_inner(
            "stream_out_dlna",
            VLC_RENDERER_CAN_AUDIO,
        ));
        assert_eq!(dlna.user_readable_type(), "DLNA");
        assert!(dlna.can_audio());
        assert!(!dlna.can_video());

        let custom = VlcRendererItem::from_item(sample_inner("airplay", 0));
        assert_eq!(custom.user_readable_type(), "airplay");
        assert!(!custom.can_audio());
        assert!(!custom.can_video());
    }

    #[test]
    fn pointer_equality_and_player_controller_assignment() {
        let inner_a = sample_inner("chromecast", VLC_RENDERER_CAN_AUDIO);
        let inner_b = sample_inner("chromecast", VLC_RENDERER_CAN_AUDIO);

        let item_a1 = VlcRendererItem::from_item(Arc::clone(&inner_a));
        let item_a2 = VlcRendererItem::from_item(Arc::clone(&inner_a));
        let item_b = VlcRendererItem::from_item(Arc::clone(&inner_b));

        assert_eq!(item_a1, item_a2);
        assert_ne!(item_a1, item_b);

        let mut controller = VlcPlayerController::new();
        assert!(controller.renderer_item().is_none());

        item_a1.set_renderer_for_player_controller(&mut controller);
        let assigned = controller.renderer_item().expect("renderer should be set");
        assert!(Arc::ptr_eq(assigned, item_a1.renderer_item()));

        controller.clear_renderer_item();
        assert!(controller.renderer_item().is_none());
    }

    #[test]
    fn display_and_validated_inner_construction() {
        assert!(VlcRendererItemInner::try_new(" ", "id", "chromecast", "", 0).is_err());
        assert!(VlcRendererItemInner::try_new("Speaker", "id", "", "", 0).is_err());

        let inner = Arc::new(
            VlcRendererItemInner::try_new(
                "Studio Speaker",
                "raop{host=10.0.0.2}",
                "airplay",
                "",
                VLC_RENDERER_CAN_AUDIO,
            )
            .expect("valid inner"),
        );
        let item = VlcRendererItem::from_item(inner);
        assert_eq!(
            item.to_string(),
            "VLCRendererItem: name: Studio Speaker, type: airplay"
        );
    }
}
