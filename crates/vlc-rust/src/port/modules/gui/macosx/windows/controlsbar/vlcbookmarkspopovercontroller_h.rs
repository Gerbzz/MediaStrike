//! Pure-Rust port of `modules/gui/macosx/windows/controlsbar/VLCBookmarksPopoverController.h`
//! from `videolan/vlc`.
//!
//! Upstream header:
//! - Path: `modules/gui/macosx/windows/controlsbar/VLCBookmarksPopoverController.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License as published by the Free Software Foundation;
//!   either version 2 of the License, or (at your option) any later version (GPL-2.0-or-later).
//!
//! Upstream declares `@interface VLCBookmarksPopoverController : VLCPlaybackSettingsPopoverController`
//! inside `NS_ASSUME_NONNULL_BEGIN` / `NS_ASSUME_NONNULL_END`. In Rust, non-nullability is
//! enforced statically by value types, with nullable references (`popover`, `anchor`) modeled
//! explicitly via `Option`.

use crate::prelude::*;

/// Upstream VLC source path for this header.
pub const UPSTREAM_HEADER_PATH: &str =
    "modules/gui/macosx/windows/controlsbar/VLCBookmarksPopoverController.h";

/// Upstream superclass header imported by `VLCBookmarksPopoverController.h`.
pub const UPSTREAM_SUPERCLASS_HEADER: &str = "VLCPlaybackSettingsPopoverController.h";

/// Presentation lifecycle state of a macOS controls-bar popover.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PopoverVisibility {
    /// Popover is closed / not currently displayed.
    #[default]
    Hidden,
    /// `prepareForPopover:relativeToView:` has configured target state prior to display.
    Prepared,
    /// `showPopover:relativeToView:` has presented the popover on screen.
    Visible,
}

/// Non-null descriptor for the player controller context passed to `initWithPlayerController:`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlayerControllerRef {
    pub identifier: String,
    pub seekable: bool,
}

impl PlayerControllerRef {
    /// Creates a validated non-null player controller reference.
    pub fn new(identifier: impl Into<String>, seekable: bool) -> VlcResult<Self> {
        let identifier = identifier.into();
        if identifier.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "playerController identifier must not be empty".to_string(),
            ));
        }
        Ok(Self {
            identifier,
            seekable,
        })
    }
}

/// Lightweight attachment metadata for a popover and its anchor view.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PopoverAttachment {
    pub popover_id: String,
    pub anchor_view_id: String,
}

impl PopoverAttachment {
    /// Creates a validated `(NSPopover, NSView)` attachment pair.
    pub fn new(
        popover_id: impl Into<String>,
        anchor_view_id: impl Into<String>,
    ) -> VlcResult<Self> {
        let popover_id = popover_id.into();
        let anchor_view_id = anchor_view_id.into();
        if popover_id.trim().is_empty() || anchor_view_id.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "popover and anchor identifiers must not be empty".to_string(),
            ));
        }
        Ok(Self {
            popover_id,
            anchor_view_id,
        })
    }
}

/// Inherited superclass contract from `VLCPlaybackSettingsPopoverController`.
pub trait PlaybackSettingsPopoverController {
    /// Returns the non-null `playerController` associated with this popover controller.
    fn player_controller(&self) -> &PlayerControllerRef;

    /// Returns the weak/nullable popover attachment if currently bound.
    fn popover_attachment(&self) -> Option<&PopoverAttachment>;

    /// Returns `true` when the popover is currently visible (`isPopoverVisible`).
    fn is_popover_visible(&self) -> bool;

    /// Mirrors `- (void)prepareForPopover:(NSPopover *)popover relativeToView:(NSView *)anchor`.
    fn prepare_for_popover(&mut self, attachment: PopoverAttachment) -> VlcResult<()>;

    /// Mirrors `- (void)showPopover:(NSPopover *)popover relativeToView:(NSView *)anchor`.
    fn show_popover(&mut self, attachment: PopoverAttachment) -> VlcResult<()>;

    /// Closes the popover and clears active presentation state.
    fn close_popover(&mut self);

    /// Mirrors `- (void)refresh`.
    fn refresh(&mut self);

    /// Mirrors `- (enum es_format_category_e)delayCategory`.
    fn delay_category(&self) -> EsCategory {
        EsCategory::Unknown
    }
}

/// Base state inherited from `VLCPlaybackSettingsPopoverController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaybackSettingsPopoverBase {
    player_controller: PlayerControllerRef,
    attachment: Option<PopoverAttachment>,
    visibility: PopoverVisibility,
    refresh_count: u64,
    delay_category: EsCategory,
}

impl PlaybackSettingsPopoverBase {
    /// Initializes the base controller with a non-null `VLCPlayerController`.
    pub fn init_with_player_controller(player_controller: PlayerControllerRef) -> Self {
        Self {
            player_controller,
            attachment: None,
            visibility: PopoverVisibility::Hidden,
            refresh_count: 0,
            delay_category: EsCategory::Unknown,
        }
    }

    /// Returns the current presentation lifecycle state.
    pub const fn visibility(&self) -> PopoverVisibility {
        self.visibility
    }

    /// Returns how many times `refresh` has been invoked on this controller.
    pub const fn refresh_count(&self) -> u64 {
        self.refresh_count
    }

    /// Sets the elementary-stream delay category reported by `delayCategory`.
    pub fn set_delay_category(&mut self, category: EsCategory) {
        self.delay_category = category;
    }

    /// Updates the seekable capability flag on the attached player controller snapshot.
    pub fn set_player_seekable(&mut self, seekable: bool) {
        self.player_controller.seekable = seekable;
    }
}

impl PlaybackSettingsPopoverController for PlaybackSettingsPopoverBase {
    fn player_controller(&self) -> &PlayerControllerRef {
        &self.player_controller
    }

    fn popover_attachment(&self) -> Option<&PopoverAttachment> {
        self.attachment.as_ref()
    }

    fn is_popover_visible(&self) -> bool {
        self.visibility == PopoverVisibility::Visible
    }

    fn prepare_for_popover(&mut self, attachment: PopoverAttachment) -> VlcResult<()> {
        self.attachment = Some(attachment);
        self.visibility = PopoverVisibility::Prepared;
        self.refresh();
        Ok(())
    }

    fn show_popover(&mut self, attachment: PopoverAttachment) -> VlcResult<()> {
        self.prepare_for_popover(attachment)?;
        self.visibility = PopoverVisibility::Visible;
        Ok(())
    }

    fn close_popover(&mut self) {
        self.visibility = PopoverVisibility::Hidden;
        self.attachment = None;
    }

    fn refresh(&mut self) {
        self.refresh_count = self.refresh_count.saturating_add(1);
    }

    fn delay_category(&self) -> EsCategory {
        self.delay_category
    }
}

/// Pure-Rust representation of `@interface VLCBookmarksPopoverController : VLCPlaybackSettingsPopoverController`.
///
/// The Objective-C header introduces no additional public `@property` or method declarations
/// beyond `VLCPlaybackSettingsPopoverController`; it establishes the concrete subclass type
/// for the controls-bar bookmarks popover.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcBookmarksPopoverController {
    base: PlaybackSettingsPopoverBase,
}

impl VlcBookmarksPopoverController {
    /// Mirrors `-[VLCBookmarksPopoverController initWithPlayerController:]`.
    pub fn init_with_player_controller(player_controller: PlayerControllerRef) -> Self {
        Self {
            base: PlaybackSettingsPopoverBase::init_with_player_controller(player_controller),
        }
    }

    /// Returns a shared reference to the inherited `VLCPlaybackSettingsPopoverController` state.
    pub const fn as_base(&self) -> &PlaybackSettingsPopoverBase {
        &self.base
    }

    /// Returns a mutable reference to the inherited `VLCPlaybackSettingsPopoverController` state.
    pub fn as_base_mut(&mut self) -> &mut PlaybackSettingsPopoverBase {
        &mut self.base
    }

    /// Consumes the subclass wrapper and returns the inherited base state.
    pub fn into_base(self) -> PlaybackSettingsPopoverBase {
        self.base
    }
}

impl PlaybackSettingsPopoverController for VlcBookmarksPopoverController {
    fn player_controller(&self) -> &PlayerControllerRef {
        self.base.player_controller()
    }

    fn popover_attachment(&self) -> Option<&PopoverAttachment> {
        self.base.popover_attachment()
    }

    fn is_popover_visible(&self) -> bool {
        self.base.is_popover_visible()
    }

    fn prepare_for_popover(&mut self, attachment: PopoverAttachment) -> VlcResult<()> {
        self.base.prepare_for_popover(attachment)
    }

    fn show_popover(&mut self, attachment: PopoverAttachment) -> VlcResult<()> {
        self.base.show_popover(attachment)
    }

    fn close_popover(&mut self) {
        self.base.close_popover();
    }

    fn refresh(&mut self) {
        self.base.refresh();
    }

    fn delay_category(&self) -> EsCategory {
        self.base.delay_category()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initializes_hidden_with_nonnull_player_controller() {
        let player = PlayerControllerRef::new("main-player", true).expect("valid player ref");
        let controller = VlcBookmarksPopoverController::init_with_player_controller(player.clone());

        assert_eq!(controller.player_controller(), &player);
        assert!(!controller.is_popover_visible());
        assert_eq!(controller.as_base().visibility(), PopoverVisibility::Hidden);
        assert_eq!(controller.popover_attachment(), None);
        assert_eq!(controller.delay_category(), EsCategory::Unknown);
    }

    #[test]
    fn popover_prepare_show_and_close_transitions() {
        let player = PlayerControllerRef::new("main-player", true).expect("valid player ref");
        let mut controller = VlcBookmarksPopoverController::init_with_player_controller(player);
        let attachment = PopoverAttachment::new("bookmarks-popover", "bookmarks-button")
            .expect("valid attachment");

        controller
            .prepare_for_popover(attachment.clone())
            .expect("prepare succeeds");
        assert_eq!(controller.as_base().visibility(), PopoverVisibility::Prepared);
        assert!(!controller.is_popover_visible());
        assert_eq!(controller.as_base().refresh_count(), 1);
        assert_eq!(controller.popover_attachment(), Some(&attachment));

        controller
            .show_popover(attachment.clone())
            .expect("show succeeds");
        assert_eq!(controller.as_base().visibility(), PopoverVisibility::Visible);
        assert!(controller.is_popover_visible());
        assert_eq!(controller.as_base().refresh_count(), 2);

        controller.close_popover();
        assert_eq!(controller.as_base().visibility(), PopoverVisibility::Hidden);
        assert!(!controller.is_popover_visible());
        assert_eq!(controller.popover_attachment(), None);
    }

    #[test]
    fn rejects_empty_nonnull_identifiers() {
        assert!(matches!(
            PlayerControllerRef::new("   ", false),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            PopoverAttachment::new("", "anchor"),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            PopoverAttachment::new("popover", "\t"),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn upstream_metadata_constants_match_header() {
        assert_eq!(
            UPSTREAM_HEADER_PATH,
            "modules/gui/macosx/windows/controlsbar/VLCBookmarksPopoverController.h"
        );
        assert_eq!(
            UPSTREAM_SUPERCLASS_HEADER,
            "VLCPlaybackSettingsPopoverController.h"
        );
    }
}
