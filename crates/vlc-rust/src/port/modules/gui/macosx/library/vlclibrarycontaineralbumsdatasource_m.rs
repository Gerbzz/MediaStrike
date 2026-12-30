//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryContainerAlbumsDataSource.m`
//! (and its companion header `VLCLibraryContainerAlbumsDataSource.h`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/library/VLCLibraryContainerAlbumsDataSource.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (VLC media player; LGPL-2.1-or-later / GPL-2.0-or-later project provenance)
//!
//! Models the `VLCLibraryContainerAlbumsDataSource` supplementary-view provider for
//! macOS `NSCollectionView` section headers (`pageHeader`) and footers (`trackList`),
//! attaching the section's content view into the dequeued reusable supplementary view
//! and installing full-bounds Auto Layout fill constraints when its superview differs.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::rc::{Rc, Weak};

use crate::prelude::*;

/// Reusable supplementary view identifier for container album section headers.
pub const VLC_LIBRARY_CONTAINER_HEADER_IDENTIFIER: &str = "VLCLibraryContainerHeader";

/// Reusable supplementary view identifier for container album section track-list footers.
pub const VLC_LIBRARY_CONTAINER_TRACKS_IDENTIFIER: &str = "VLCLibraryContainerTracks";

/// AppKit collection-view supplementary element kind for section headers.
pub const NS_COLLECTION_ELEMENT_KIND_SECTION_HEADER: &str = "NSCollectionElementKindSectionHeader";

/// AppKit collection-view supplementary element kind for section footers.
pub const NS_COLLECTION_ELEMENT_KIND_SECTION_FOOTER: &str = "NSCollectionElementKindSectionFooter";

/// Index path identifying an item or supplementary element inside a collection view.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct IndexPath {
    pub section: usize,
    pub item: usize,
}

impl IndexPath {
    /// Creates an [`IndexPath`] for the given `section` and `item`.
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Edge anchor attribute used by `NSView+VLCAdditions` fill constraints.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LayoutAttribute {
    Leading,
    Trailing,
    Top,
    Bottom,
}

/// Auto Layout constraint pinning an edge of `first_view_tag` to `second_view_tag`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LayoutConstraint {
    pub first_view_tag: String,
    pub second_view_tag: String,
    pub attribute: LayoutAttribute,
    pub active: bool,
}

struct VlcViewInner {
    tag: String,
    identifier: Option<String>,
    superview: Option<Weak<RefCell<VlcViewInner>>>,
    subviews: Vec<VlcView>,
    constraints: Vec<LayoutConstraint>,
}

/// Safe pure-Rust model of an AppKit `NSView` node with pointer-identity semantics.
#[derive(Clone)]
pub struct VlcView(Rc<RefCell<VlcViewInner>>);

impl PartialEq for VlcView {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for VlcView {}

impl fmt::Debug for VlcView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let inner = self.0.borrow();
        f.debug_struct("VlcView")
            .field("tag", &inner.tag)
            .field("identifier", &inner.identifier)
            .field("has_superview", &inner.superview.as_ref().is_some_and(|w| w.strong_count() > 0))
            .field("subview_count", &inner.subviews.len())
            .field("constraint_count", &inner.constraints.len())
            .finish()
    }
}

impl VlcView {
    /// Creates a new detached view with the given diagnostic `tag`.
    pub fn new(tag: impl Into<String>) -> Self {
        Self(Rc::new(RefCell::new(VlcViewInner {
            tag: tag.into(),
            identifier: None,
            superview: None,
            subviews: Vec::new(),
            constraints: Vec::new(),
        })))
    }

    /// Returns the view's diagnostic tag.
    pub fn tag(&self) -> String {
        self.0.borrow().tag.clone()
    }

    /// Returns the view's reuse identifier, if assigned.
    pub fn identifier(&self) -> Option<String> {
        self.0.borrow().identifier.clone()
    }

    /// Assigns a reuse identifier to this view.
    pub fn set_identifier(&self, identifier: impl Into<String>) {
        self.0.borrow_mut().identifier = Some(identifier.into());
    }

    /// Returns the current superview, if still alive.
    pub fn superview(&self) -> Option<VlcView> {
        self.0
            .borrow()
            .superview
            .as_ref()
            .and_then(Weak::upgrade)
            .map(VlcView)
    }

    /// Returns a snapshot of this view's child subviews.
    pub fn subviews(&self) -> Vec<VlcView> {
        self.0.borrow().subviews.clone()
    }

    /// Returns a snapshot of layout constraints owned by this view.
    pub fn constraints(&self) -> Vec<LayoutConstraint> {
        self.0.borrow().constraints.clone()
    }

    /// Adds `child` as a subview of `self`, detaching it from any previous superview.
    pub fn add_subview(&self, child: &VlcView) {
        if self == child {
            return;
        }
        if let Some(prev_super) = child.superview() {
            prev_super
                .0
                .borrow_mut()
                .subviews
                .retain(|existing| existing != child);
        }
        self.0.borrow_mut().subviews.push(child.clone());
        child.0.borrow_mut().superview = Some(Rc::downgrade(&self.0));
    }

    /// Builds leading/trailing/top/bottom constraints aligning `self` to `view`,
    /// mirroring `-[NSView constraintsToFillView:activate:]`.
    pub fn constraints_to_fill_view(&self, view: &VlcView, activate: bool) -> Vec<LayoutConstraint> {
        let first_tag = self.tag();
        let second_tag = view.tag();
        let created = vec![
            LayoutConstraint {
                first_view_tag: first_tag.clone(),
                second_view_tag: second_tag.clone(),
                attribute: LayoutAttribute::Leading,
                active: activate,
            },
            LayoutConstraint {
                first_view_tag: first_tag.clone(),
                second_view_tag: second_tag.clone(),
                attribute: LayoutAttribute::Trailing,
                active: activate,
            },
            LayoutConstraint {
                first_view_tag: first_tag.clone(),
                second_view_tag: second_tag.clone(),
                attribute: LayoutAttribute::Top,
                active: activate,
            },
            LayoutConstraint {
                first_view_tag: first_tag,
                second_view_tag: second_tag,
                attribute: LayoutAttribute::Bottom,
                active: activate,
            },
        ];
        if activate {
            self.0.borrow_mut().constraints.extend(created.iter().cloned());
        }
        created
    }

    /// Pins all four edges of `self` to its superview, mirroring
    /// `-[NSView applyConstraintsToFillSuperview]`.
    pub fn apply_constraints_to_fill_superview(&self) -> VlcResult<Vec<LayoutConstraint>> {
        let superview = self.superview().ok_or_else(|| {
            VlcError::InvalidArg(
                "View must have a valid superview when applying fill constraints!".to_owned(),
            )
        })?;
        Ok(superview.constraints_to_fill_view(self, true))
    }
}

/// Pure-Rust representation of `NSCollectionView` supplementary view dequeuing.
#[derive(Debug, Default)]
pub struct CollectionView {
    supplementary_views: HashMap<(String, String, IndexPath), VlcView>,
}

impl CollectionView {
    /// Creates an empty [`CollectionView`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns or allocates a reusable supplementary view for `(kind, identifier, index_path)`,
    /// mirroring `-[NSCollectionView makeSupplementaryViewOfKind:withIdentifier:forIndexPath:]`.
    pub fn make_supplementary_view_of_kind(
        &mut self,
        kind: &str,
        identifier: &str,
        index_path: IndexPath,
    ) -> VlcResult<VlcView> {
        if kind.is_empty() {
            return Err(VlcError::InvalidArg(
                "supplementary element kind must not be empty".to_owned(),
            ));
        }
        if identifier.is_empty() {
            return Err(VlcError::InvalidArg(
                "supplementary view identifier must not be empty".to_owned(),
            ));
        }

        let key = (kind.to_owned(), identifier.to_owned(), index_path);
        let view = self.supplementary_views.entry(key).or_insert_with(|| {
            let v = VlcView::new(format!(
                "{identifier}@{}:{}",
                index_path.section, index_path.item
            ));
            v.set_identifier(identifier);
            v
        });
        Ok(view.clone())
    }
}

/// Superclass delegation contract mirroring `VLCLibraryAudioGroupDataSource`
/// for non-header / non-footer supplementary element kinds.
pub trait AudioGroupDataSourceFallback {
    fn collection_view_supplementary_element(
        &self,
        collection_view: &mut CollectionView,
        kind: &str,
        index_path: IndexPath,
    ) -> VlcResult<VlcView>;
}

/// Default superclass behavior when no custom `VLCLibraryAudioGroupDataSource` handler is supplied.
#[derive(Debug, Default, Copy, Clone)]
pub struct DefaultAudioGroupDataSource;

impl AudioGroupDataSourceFallback for DefaultAudioGroupDataSource {
    fn collection_view_supplementary_element(
        &self,
        _collection_view: &mut CollectionView,
        kind: &str,
        _index_path: IndexPath,
    ) -> VlcResult<VlcView> {
        Err(VlcError::Unsupported(format!(
            "unhandled supplementary element kind: {kind}"
        )))
    }
}

/// Pure-Rust port of `VLCLibraryContainerAlbumsDataSource`.
pub struct VlcLibraryContainerAlbumsDataSource {
    /// Header view displayed for `NSCollectionElementKindSectionHeader`.
    pub page_header: VlcView,
    /// Optional track-list view displayed for `NSCollectionElementKindSectionFooter`.
    pub track_list: Option<VlcView>,
    fallback: Box<dyn AudioGroupDataSourceFallback>,
}

impl fmt::Debug for VlcLibraryContainerAlbumsDataSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcLibraryContainerAlbumsDataSource")
            .field("page_header", &self.page_header)
            .field("track_list", &self.track_list)
            .finish()
    }
}

impl VlcLibraryContainerAlbumsDataSource {
    /// Creates a data source with the required `page_header` and no `track_list`.
    pub fn new(page_header: VlcView) -> Self {
        Self::with_fallback(page_header, None, Box::new(DefaultAudioGroupDataSource))
    }

    /// Creates a data source with both `page_header` and optional `track_list`.
    pub fn with_track_list(page_header: VlcView, track_list: Option<VlcView>) -> Self {
        Self::with_fallback(
            page_header,
            track_list,
            Box::new(DefaultAudioGroupDataSource),
        )
    }

    /// Creates a data source with an explicit superclass fallback implementation.
    pub fn with_fallback(
        page_header: VlcView,
        track_list: Option<VlcView>,
        fallback: Box<dyn AudioGroupDataSourceFallback>,
    ) -> Self {
        Self {
            page_header,
            track_list,
            fallback,
        }
    }

    /// Ports `-[VLCLibraryContainerAlbumsDataSource collectionView:viewForSupplementaryElementOfKind:atIndexPath:]`.
    pub fn collection_view_supplementary_element(
        &self,
        collection_view: &mut CollectionView,
        kind: &str,
        index_path: IndexPath,
    ) -> VlcResult<VlcView> {
        let is_header = kind == NS_COLLECTION_ELEMENT_KIND_SECTION_HEADER;
        if !is_header && kind != NS_COLLECTION_ELEMENT_KIND_SECTION_FOOTER {
            return self
                .fallback
                .collection_view_supplementary_element(collection_view, kind, index_path);
        }

        let contents = if is_header {
            Some(&self.page_header)
        } else {
            self.track_list.as_ref()
        };
        let identifier = if is_header {
            VLC_LIBRARY_CONTAINER_HEADER_IDENTIFIER
        } else {
            VLC_LIBRARY_CONTAINER_TRACKS_IDENTIFIER
        };

        let reusable_view =
            collection_view.make_supplementary_view_of_kind(kind, identifier, index_path)?;

        if let Some(contents_view) = contents {
            if contents_view.superview().as_ref() != Some(&reusable_view) {
                reusable_view.add_subview(contents_view);
                contents_view.apply_constraints_to_fill_superview()?;
            }
        }

        Ok(reusable_view)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockFallback;

    impl AudioGroupDataSourceFallback for MockFallback {
        fn collection_view_supplementary_element(
            &self,
            collection_view: &mut CollectionView,
            kind: &str,
            index_path: IndexPath,
        ) -> VlcResult<VlcView> {
            collection_view.make_supplementary_view_of_kind(
                kind,
                "VLCLibraryAudioGroupFallback",
                index_path,
            )
        }
    }

    #[test]
    fn header_attaches_page_header_and_is_idempotent_on_reuse() {
        let header = VlcView::new("pageHeader");
        let ds = VlcLibraryContainerAlbumsDataSource::new(header.clone());
        let mut cv = CollectionView::new();
        let idx = IndexPath::new(0, 0);

        let view1 = ds
            .collection_view_supplementary_element(
                &mut cv,
                NS_COLLECTION_ELEMENT_KIND_SECTION_HEADER,
                idx,
            )
            .expect("header supplementary view");

        assert_eq!(
            view1.identifier().as_deref(),
            Some(VLC_LIBRARY_CONTAINER_HEADER_IDENTIFIER)
        );
        assert_eq!(header.superview().as_ref(), Some(&view1));
        assert_eq!(view1.subviews(), vec![header.clone()]);
        assert_eq!(view1.constraints().len(), 4);

        // Second request for the same slot sees contents.superview == reusable_view and skips re-adding.
        let view2 = ds
            .collection_view_supplementary_element(
                &mut cv,
                NS_COLLECTION_ELEMENT_KIND_SECTION_HEADER,
                idx,
            )
            .expect("reused header supplementary view");

        assert_eq!(view1, view2);
        assert_eq!(view2.subviews().len(), 1);
        assert_eq!(view2.constraints().len(), 4);
    }

    #[test]
    fn footer_handles_some_and_none_track_list() {
        let mut cv = CollectionView::new();
        let idx = IndexPath::new(1, 0);

        // Nullable track_list = None leaves reusable footer view empty without error.
        let ds_none = VlcLibraryContainerAlbumsDataSource::new(VlcView::new("pageHeader"));
        let empty_footer = ds_none
            .collection_view_supplementary_element(
                &mut cv,
                NS_COLLECTION_ELEMENT_KIND_SECTION_FOOTER,
                idx,
            )
            .expect("empty footer supplementary view");
        assert_eq!(
            empty_footer.identifier().as_deref(),
            Some(VLC_LIBRARY_CONTAINER_TRACKS_IDENTIFIER)
        );
        assert!(empty_footer.subviews().is_empty());

        // Present track_list attaches cleanly and constrains all 4 edges.
        let tracks = VlcView::new("trackList");
        let ds_with_tracks = VlcLibraryContainerAlbumsDataSource::with_track_list(
            VlcView::new("pageHeader"),
            Some(tracks.clone()),
        );
        let filled_footer = ds_with_tracks
            .collection_view_supplementary_element(
                &mut cv,
                NS_COLLECTION_ELEMENT_KIND_SECTION_FOOTER,
                idx,
            )
            .expect("populated footer supplementary view");
        assert_eq!(filled_footer, empty_footer);
        assert_eq!(tracks.superview().as_ref(), Some(&filled_footer));
        assert_eq!(filled_footer.constraints().len(), 4);
    }

    #[test]
    fn unknown_kind_delegates_to_superclass_fallback() {
        let mut cv = CollectionView::new();
        let idx = IndexPath::new(0, 2);

        let ds_default = VlcLibraryContainerAlbumsDataSource::new(VlcView::new("pageHeader"));
        let err = ds_default
            .collection_view_supplementary_element(&mut cv, "CustomGapKind", idx)
            .expect_err("default fallback rejects unknown kind");
        assert!(matches!(err, VlcError::Unsupported(_)));

        let ds_custom = VlcLibraryContainerAlbumsDataSource::with_fallback(
            VlcView::new("pageHeader"),
            None,
            Box::new(MockFallback),
        );
        let delegated = ds_custom
            .collection_view_supplementary_element(&mut cv, "CustomGapKind", idx)
            .expect("custom fallback handles unknown kind");
        assert_eq!(
            delegated.identifier().as_deref(),
            Some("VLCLibraryAudioGroupFallback")
        );
    }
}
