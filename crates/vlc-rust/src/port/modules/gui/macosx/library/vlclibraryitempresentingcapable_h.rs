//! Pure-Rust port of `modules/gui/macosx/library/VLCLibraryItemPresentingCapable.h`
//! from `videolan/vlc`.
//!
//! Copyright (C) 2025 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! Upstream license: GPL-2.0-or-later (GNU General Public License v2.0 or later).
//!
//! This header declares the Objective-C protocol `VLCLibraryItemPresentingCapable`
//! (with non-null `NS_ASSUME_NONNULL_BEGIN` / `NS_ASSUME_NONNULL_END` semantics)
//! and forward-declares `VLCMediaLibraryItemProtocol`.

#[allow(unused_imports)]
use crate::prelude::*;

/// Forward-declared media library item protocol (`@protocol VLCMediaLibraryItemProtocol`).
///
/// Represents any media library entity (media item, album, artist, genre, group, etc.)
/// that can be passed to [`VlcLibraryItemPresentingCapable::present_library_item`].
pub trait VlcMediaLibraryItemProtocol {
    /// Returns the media library item's numeric identifier, if applicable.
    fn library_id(&self) -> i64 {
        0
    }

    /// Returns the primary human-readable display string for the item.
    fn display_string(&self) -> &str {
        ""
    }
}

/// Pure-Rust equivalent of `@protocol VLCLibraryItemPresentingCapable`.
///
/// Upstream Objective-C method:
/// `- (void)presentLibraryItem:(id<VLCMediaLibraryItemProtocol>)libraryItem;`
///
/// Because the upstream header is wrapped in `NS_ASSUME_NONNULL_BEGIN` /
/// `NS_ASSUME_NONNULL_END`, `library_item` is guaranteed non-null via a shared
/// Rust trait-object reference.
pub trait VlcLibraryItemPresentingCapable {
    /// Presents `library_item` within the implementing library view or controller.
    fn present_library_item(&mut self, library_item: &dyn VlcMediaLibraryItemProtocol);
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockLibraryItem {
        id: i64,
        title: String,
    }

    impl VlcMediaLibraryItemProtocol for MockLibraryItem {
        fn library_id(&self) -> i64 {
            self.id
        }

        fn display_string(&self) -> &str {
            &self.title
        }
    }

    struct MinimalLibraryItem;

    impl VlcMediaLibraryItemProtocol for MinimalLibraryItem {}

    #[derive(Default)]
    struct MockPresenter {
        presented_ids: Vec<i64>,
        last_title: Option<String>,
    }

    impl VlcLibraryItemPresentingCapable for MockPresenter {
        fn present_library_item(&mut self, library_item: &dyn VlcMediaLibraryItemProtocol) {
            self.presented_ids.push(library_item.library_id());
            self.last_title = Some(library_item.display_string().to_owned());
        }
    }

    #[test]
    fn present_library_item_records_item_details() {
        let mut presenter = MockPresenter::default();
        let item = MockLibraryItem {
            id: 42,
            title: "Symphony No. 9".to_owned(),
        };

        presenter.present_library_item(&item);

        assert_eq!(presenter.presented_ids, vec![42]);
        assert_eq!(presenter.last_title.as_deref(), Some("Symphony No. 9"));
    }

    #[test]
    fn presenter_and_item_support_trait_object_dispatch() {
        let mut concrete = MockPresenter::default();
        let presenter: &mut dyn VlcLibraryItemPresentingCapable = &mut concrete;

        let first = MockLibraryItem {
            id: 1,
            title: "Track One".to_owned(),
        };
        let minimal = MinimalLibraryItem;

        presenter.present_library_item(&first);
        presenter.present_library_item(&minimal);

        assert_eq!(concrete.presented_ids, vec![1, 0]);
        assert_eq!(concrete.last_title.as_deref(), Some(""));
    }
}
