//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/media-source/VLCMediaSourceNodeObservation.h`.
//!
//! Upstream source: `modules/gui/macosx/library/media-source/VLCMediaSourceNodeObservation.h`
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//! License: GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::fmt;

use crate::prelude::*;

/// Numeric raw value for `VLCMediaSourceNodeChangeChildrenUpdated` (`NSUInteger`).
pub const VLC_MEDIA_SOURCE_NODE_CHANGE_CHILDREN_UPDATED: usize = 0;
/// Numeric raw value for `VLCMediaSourceNodeChangeInvalidated` (`NSUInteger`).
pub const VLC_MEDIA_SOURCE_NODE_CHANGE_INVALIDATED: usize = 1;

/// Change events emitted when observing a media-source node
/// (`typedef NS_ENUM(NSUInteger, VLCMediaSourceNodeChange)`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum VlcMediaSourceNodeChange {
    /// The observed node's children list changed (`VLCMediaSourceNodeChangeChildrenUpdated`).
    ChildrenUpdated = VLC_MEDIA_SOURCE_NODE_CHANGE_CHILDREN_UPDATED,
    /// The observed node is no longer valid (`VLCMediaSourceNodeChangeInvalidated`).
    Invalidated = VLC_MEDIA_SOURCE_NODE_CHANGE_INVALIDATED,
}

/// Upstream Objective-C enum name alias for [`VlcMediaSourceNodeChange`].
#[allow(non_camel_case_types)]
pub type VLCMediaSourceNodeChange = VlcMediaSourceNodeChange;

impl VlcMediaSourceNodeChange {
    /// Converts a raw `NSUInteger` discriminant into [`VlcMediaSourceNodeChange`].
    pub const fn from_raw(raw: usize) -> Option<Self> {
        match raw {
            VLC_MEDIA_SOURCE_NODE_CHANGE_CHILDREN_UPDATED => Some(Self::ChildrenUpdated),
            VLC_MEDIA_SOURCE_NODE_CHANGE_INVALIDATED => Some(Self::Invalidated),
            _ => None,
        }
    }

    /// Returns the raw `NSUInteger` discriminant for this change variant.
    pub const fn to_raw(self) -> usize {
        self as usize
    }

    /// Returns `true` when this change indicates updated child entries.
    pub const fn is_children_updated(self) -> bool {
        matches!(self, Self::ChildrenUpdated)
    }

    /// Returns `true` when this change indicates the observed node was invalidated.
    pub const fn is_invalidated(self) -> bool {
        matches!(self, Self::Invalidated)
    }
}

impl TryFrom<usize> for VlcMediaSourceNodeChange {
    type Error = VlcError;

    fn try_from(raw: usize) -> VlcResult<Self> {
        Self::from_raw(raw).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown VLCMediaSourceNodeChange raw value: {raw}"))
        })
    }
}

impl From<VlcMediaSourceNodeChange> for usize {
    fn from(change: VlcMediaSourceNodeChange) -> Self {
        change.to_raw()
    }
}

impl fmt::Display for VlcMediaSourceNodeChange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ChildrenUpdated => f.write_str("ChildrenUpdated"),
            Self::Invalidated => f.write_str("Invalidated"),
        }
    }
}

/// Pure-Rust trait port of `@protocol VLCMediaSourceNodeObservation <NSObject>`.
///
/// Represents an active observation handle for a media-source node that can be
/// cancelled when updates are no longer desired.
pub trait VlcMediaSourceNodeObservation {
    /// Cancels the active node observation (`- (void)cancel;`).
    fn cancel(&mut self);
}

impl<T: VlcMediaSourceNodeObservation + ?Sized> VlcMediaSourceNodeObservation for Box<T> {
    fn cancel(&mut self) {
        (**self).cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestObservation {
        cancelled: bool,
        cancel_calls: usize,
    }

    impl TestObservation {
        fn new() -> Self {
            Self {
                cancelled: false,
                cancel_calls: 0,
            }
        }
    }

    impl VlcMediaSourceNodeObservation for TestObservation {
        fn cancel(&mut self) {
            self.cancelled = true;
            self.cancel_calls += 1;
        }
    }

    #[test]
    fn enum_discriminants_match_ns_enum() {
        assert_eq!(VlcMediaSourceNodeChange::ChildrenUpdated.to_raw(), 0);
        assert_eq!(VlcMediaSourceNodeChange::Invalidated.to_raw(), 1);
        assert_eq!(usize::from(VlcMediaSourceNodeChange::ChildrenUpdated), 0);
        assert_eq!(usize::from(VlcMediaSourceNodeChange::Invalidated), 1);

        let alias_val: VLCMediaSourceNodeChange = VlcMediaSourceNodeChange::ChildrenUpdated;
        assert!(alias_val.is_children_updated());
        assert!(!alias_val.is_invalidated());
        assert!(VlcMediaSourceNodeChange::Invalidated.is_invalidated());
    }

    #[test]
    fn enum_roundtrip_and_invalid_raw() {
        assert_eq!(
            VlcMediaSourceNodeChange::try_from(0),
            Ok(VlcMediaSourceNodeChange::ChildrenUpdated)
        );
        assert_eq!(
            VlcMediaSourceNodeChange::try_from(1),
            Ok(VlcMediaSourceNodeChange::Invalidated)
        );
        assert_eq!(VlcMediaSourceNodeChange::from_raw(2), None);
        assert!(matches!(
            VlcMediaSourceNodeChange::try_from(99),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn enum_display_formatting() {
        assert_eq!(
            VlcMediaSourceNodeChange::ChildrenUpdated.to_string(),
            "ChildrenUpdated"
        );
        assert_eq!(
            VlcMediaSourceNodeChange::Invalidated.to_string(),
            "Invalidated"
        );
    }

    #[test]
    fn observation_trait_and_boxed_dispatch_cancel() {
        let mut obs: Box<dyn VlcMediaSourceNodeObservation> = Box::new(TestObservation::new());
        obs.cancel();
        obs.cancel();

        let mut concrete = TestObservation::new();
        assert!(!concrete.cancelled);
        concrete.cancel();
        assert!(concrete.cancelled);
        assert_eq!(concrete.cancel_calls, 1);
    }
}
