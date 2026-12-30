//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryContainerAlbumsDataSource.h`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/library/VLCLibraryContainerAlbumsDataSource.h` (~37 LOC)
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with VLC's LGPL-2.1-or-later / GPL-2.0-or-later
//!   licensing)
//!
//! Declares the supplementary view identifier constants and the pure-Rust interface
//! for `VLCLibraryContainerAlbumsDataSource`, which subclasses
//! `VLCLibraryAudioGroupDataSource` to attach a non-null `pageHeader` view and an
//! optional `trackList` view to album container collection views.

use std::ops::{Deref, DerefMut};

use crate::prelude::*;

/// Collection view supplementary element identifier for the container page header
/// (`VLCLibraryContainerHeaderIdentifier`).
pub const VLC_LIBRARY_CONTAINER_HEADER_IDENTIFIER: &str = "VLCLibraryContainerHeader";

/// Collection view supplementary element identifier for the container track list
/// (`VLCLibraryContainerTracksIdentifier`).
pub const VLC_LIBRARY_CONTAINER_TRACKS_IDENTIFIER: &str = "VLCLibraryContainerTracks";

/// AppKit supplementary element kind (`NSCollectionViewSupplementaryElementKind`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub enum VlcCollectionSupplementaryElementKind {
    /// Section header (`NSCollectionElementKindSectionHeader`).
    SectionHeader,
    /// Section footer (`NSCollectionElementKindSectionFooter`).
    SectionFooter,
    /// Any other supplementary element kind delegated to the superclass.
    Custom(String),
}

impl VlcCollectionSupplementaryElementKind {
    /// Returns the canonical AppKit supplementary element kind identifier string.
    pub fn as_kind_str(&self) -> &str {
        match self {
            Self::SectionHeader => "NSCollectionElementKindSectionHeader",
            Self::SectionFooter => "NSCollectionElementKindSectionFooter",
            Self::Custom(kind) => kind.as_str(),
        }
    }
}

/// Pure-Rust handle modeling an AppKit `NSView` instance for container header
/// and track-list properties.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcViewRef {
    /// Stable runtime identifier of the view.
    pub id: u64,
    /// Optional AppKit user-interface identifier.
    pub identifier: String,
    /// Identifier of the current superview, if attached.
    pub superview_id: Option<u64>,
    /// Whether edge constraints filling the superview have been applied.
    pub fills_superview: bool,
}

impl VlcViewRef {
    /// Creates a new [`VlcViewRef`] with the given runtime `id` and `identifier`.
    pub fn new(id: u64, identifier: impl Into<String>) -> Self {
        Self {
            id,
            identifier: identifier.into(),
            superview_id: None,
            fills_superview: false,
        }
    }

    /// Attaches this view to `superview_id` and marks superview-filling constraints applied.
    pub fn attach_filling_superview(&mut self, superview_id: u64) {
        self.superview_id = Some(superview_id);
        self.fills_superview = true;
    }
}

/// Lightweight handle representing an AppKit `NSTableView` instance.
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcTableViewRef {
    /// Stable runtime identifier for the table view.
    pub id: u64,
    /// Optional AppKit user-interface identifier.
    pub identifier: String,
}

impl VlcTableViewRef {
    /// Creates a new [`VlcTableViewRef`].
    pub fn new(id: u64, identifier: impl Into<String>) -> Self {
        Self {
            id,
            identifier: identifier.into(),
        }
    }
}

/// Lightweight handle representing an AppKit `NSCollectionView` instance.
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcCollectionViewRef {
    /// Stable runtime identifier for the collection view.
    pub id: u64,
    /// Optional AppKit user-interface identifier.
    pub identifier: String,
    /// Registered supplementary view identifiers on this collection view.
    pub registered_supplementary_identifiers: Vec<String>,
}

impl VlcCollectionViewRef {
    /// Creates a new [`VlcCollectionViewRef`].
    pub fn new(id: u64, identifier: impl Into<String>) -> Self {
        Self {
            id,
            identifier: identifier.into(),
            registered_supplementary_identifiers: Vec::new(),
        }
    }

    /// Registers a supplementary reusable view identifier if not already present.
    pub fn register_supplementary_identifier(&mut self, identifier: impl Into<String>) {
        let id = identifier.into();
        if !self.registered_supplementary_identifiers.contains(&id) {
            self.registered_supplementary_identifiers.push(id);
        }
    }
}

/// Pure-Rust representation of `VLCMediaLibraryAlbum` referenced by
/// `VLCLibraryAudioGroupDataSource`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryAlbum {
    /// Unique media library album identifier.
    pub library_id: i64,
    /// Album title.
    pub title: String,
    /// Primary artist display name.
    pub artist_name: String,
    /// Total duration of all album tracks in VLC ticks.
    pub duration: VlcTick,
    /// Release year, or `0` if unknown.
    pub year: i32,
    /// Number of tracks contained in the album.
    pub track_count: u32,
    /// Associated album metadata.
    pub meta: VlcMeta,
}

impl Default for VlcMediaLibraryAlbum {
    fn default() -> Self {
        Self {
            library_id: 0,
            title: String::new(),
            artist_name: String::new(),
            duration: VLC_TICK_INVALID,
            year: 0,
            track_count: 0,
            meta: VlcMeta::new(),
        }
    }
}

impl VlcMediaLibraryAlbum {
    /// Creates a new [`VlcMediaLibraryAlbum`] with an identifier and title.
    pub fn new(library_id: i64, title: impl Into<String>) -> Self {
        Self {
            library_id,
            title: title.into(),
            ..Self::default()
        }
    }
}

/// Pure-Rust representation of `id<VLCMediaLibraryAudioGroupProtocol>`
/// (e.g. an artist or genre audio group) backing `VLCLibraryAudioGroupDataSource`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMediaLibraryAudioGroup {
    /// Unique media library identifier of the audio group.
    pub library_id: i64,
    /// Primary display title of the audio group.
    pub display_string: String,
    /// Albums belonging to this audio group.
    pub albums: Vec<VlcMediaLibraryAlbum>,
}

impl VlcMediaLibraryAudioGroup {
    /// Creates a new [`VlcMediaLibraryAudioGroup`].
    pub fn new(
        library_id: i64,
        display_string: impl Into<String>,
        albums: Vec<VlcMediaLibraryAlbum>,
    ) -> Self {
        Self {
            library_id,
            display_string: display_string.into(),
            albums,
        }
    }
}

/// Pure-Rust representation of the superclass `VLCLibraryAudioGroupDataSource`.
///
/// Mirrors the properties and class setup method declared in
/// `library/audio-library/VLCLibraryAudioGroupDataSource.h`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcLibraryAudioGroupDataSource {
    /// Represented audio group (`representedAudioGroup`, nullable).
    pub represented_audio_group: Option<VlcMediaLibraryAudioGroup>,
    /// Managed table views (`tableViews`).
    pub table_views: Vec<VlcTableViewRef>,
    /// Managed collection view (`collectionView`).
    pub collection_view: Option<VlcCollectionViewRef>,
}

impl VlcLibraryAudioGroupDataSource {
    /// Creates an empty [`VlcLibraryAudioGroupDataSource`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Configures a collection view for audio-group album presentation
    /// (`+ [VLCLibraryAudioGroupDataSource setupCollectionView:]`).
    pub fn setup_collection_view(collection_view: &mut VlcCollectionViewRef) {
        collection_view.register_supplementary_identifier(VLC_LIBRARY_CONTAINER_HEADER_IDENTIFIER);
        collection_view.register_supplementary_identifier(VLC_LIBRARY_CONTAINER_TRACKS_IDENTIFIER);
    }

    /// Returns the read-only list of albums for the represented audio group
    /// (`representedListOfAlbums`).
    pub fn represented_list_of_albums(&self) -> &[VlcMediaLibraryAlbum] {
        self.represented_audio_group
            .as_ref()
            .map(|group| group.albums.as_slice())
            .unwrap_or(&[])
    }
}

/// Descriptor returned when resolving a container supplementary element for a
/// collection view section.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcContainerSupplementarySpec {
    /// Reusable supplementary identifier (`VLC_LIBRARY_CONTAINER_HEADER_IDENTIFIER` or
    /// `VLC_LIBRARY_CONTAINER_TRACKS_IDENTIFIER`).
    pub identifier: &'static str,
    /// View assigned to the supplementary slot (`page_header` or `track_list`).
    pub view: VlcViewRef,
}

/// Pure-Rust port of `@interface VLCLibraryContainerAlbumsDataSource : VLCLibraryAudioGroupDataSource`.
///
/// Extends [`VlcLibraryAudioGroupDataSource`] with a non-null `page_header` view and an
/// optional (`nullable`) `track_list` view used as collection view header and footer
/// supplementary views.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcLibraryContainerAlbumsDataSource {
    /// Embedded superclass state (`VLCLibraryAudioGroupDataSource`).
    pub base: VlcLibraryAudioGroupDataSource,
    /// Non-null header view (`@property (nonatomic) NSView *pageHeader`).
    pub page_header: VlcViewRef,
    /// Optional track list view (`@property (nonatomic, nullable) NSView *trackList`).
    pub track_list: Option<VlcViewRef>,
}

impl VlcLibraryContainerAlbumsDataSource {
    /// Creates a new [`VlcLibraryContainerAlbumsDataSource`] with the required
    /// `page_header` view and an initially unset (`None`) `track_list`.
    pub fn new(page_header: VlcViewRef) -> Self {
        Self {
            base: VlcLibraryAudioGroupDataSource::new(),
            page_header,
            track_list: None,
        }
    }

    /// Creates a new [`VlcLibraryContainerAlbumsDataSource`] with an existing
    /// superclass state, `page_header`, and optional `track_list`.
    pub fn with_parts(
        base: VlcLibraryAudioGroupDataSource,
        page_header: VlcViewRef,
        track_list: Option<VlcViewRef>,
    ) -> Self {
        Self {
            base,
            page_header,
            track_list,
        }
    }

    /// Returns a reference to the non-null `page_header` view.
    pub fn page_header(&self) -> &VlcViewRef {
        &self.page_header
    }

    /// Replaces the non-null `page_header` view.
    pub fn set_page_header(&mut self, page_header: VlcViewRef) {
        self.page_header = page_header;
    }

    /// Returns a reference to the optional `track_list` view, if set.
    pub fn track_list(&self) -> Option<&VlcViewRef> {
        self.track_list.as_ref()
    }

    /// Sets or clears the nullable `track_list` view.
    pub fn set_track_list(&mut self, track_list: Option<VlcViewRef>) {
        self.track_list = track_list;
    }

    /// Maps a collection view supplementary element kind to the container data source's
    /// supplementary identifier constant, returning `None` for kinds handled by the
    /// superclass.
    pub const fn supplementary_identifier_for_kind(
        kind: &VlcCollectionSupplementaryElementKind,
    ) -> Option<&'static str> {
        match kind {
            VlcCollectionSupplementaryElementKind::SectionHeader => {
                Some(VLC_LIBRARY_CONTAINER_HEADER_IDENTIFIER)
            }
            VlcCollectionSupplementaryElementKind::SectionFooter => {
                Some(VLC_LIBRARY_CONTAINER_TRACKS_IDENTIFIER)
            }
            VlcCollectionSupplementaryElementKind::Custom(_) => None,
        }
    }

    /// Resolves the supplementary identifier and attached view for `kind`.
    ///
    /// Returns [`VlcError::Unsupported`] for kinds not owned by
    /// `VLCLibraryContainerAlbumsDataSource`, and [`VlcError::NoObj`] when requesting
    /// `SectionFooter` while `track_list` is `None`.
    pub fn resolve_supplementary_spec(
        &self,
        kind: &VlcCollectionSupplementaryElementKind,
    ) -> VlcResult<VlcContainerSupplementarySpec> {
        match kind {
            VlcCollectionSupplementaryElementKind::SectionHeader => {
                Ok(VlcContainerSupplementarySpec {
                    identifier: VLC_LIBRARY_CONTAINER_HEADER_IDENTIFIER,
                    view: self.page_header.clone(),
                })
            }
            VlcCollectionSupplementaryElementKind::SectionFooter => {
                let view = self.track_list.clone().ok_or(VlcError::NoObj)?;
                Ok(VlcContainerSupplementarySpec {
                    identifier: VLC_LIBRARY_CONTAINER_TRACKS_IDENTIFIER,
                    view,
                })
            }
            VlcCollectionSupplementaryElementKind::Custom(other) => {
                Err(VlcError::Unsupported(format!(
                    "supplementary kind '{other}' is delegated to VLCLibraryAudioGroupDataSource"
                )))
            }
        }
    }
}

impl Deref for VlcLibraryContainerAlbumsDataSource {
    type Target = VlcLibraryAudioGroupDataSource;

    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl DerefMut for VlcLibraryContainerAlbumsDataSource {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifier_constants_match_upstream_names() {
        assert_eq!(
            VLC_LIBRARY_CONTAINER_HEADER_IDENTIFIER,
            "VLCLibraryContainerHeader"
        );
        assert_eq!(
            VLC_LIBRARY_CONTAINER_TRACKS_IDENTIFIER,
            "VLCLibraryContainerTracks"
        );
        assert_eq!(
            VlcLibraryContainerAlbumsDataSource::supplementary_identifier_for_kind(
                &VlcCollectionSupplementaryElementKind::SectionHeader
            ),
            Some(VLC_LIBRARY_CONTAINER_HEADER_IDENTIFIER)
        );
        assert_eq!(
            VlcLibraryContainerAlbumsDataSource::supplementary_identifier_for_kind(
                &VlcCollectionSupplementaryElementKind::SectionFooter
            ),
            Some(VLC_LIBRARY_CONTAINER_TRACKS_IDENTIFIER)
        );
        assert_eq!(
            VlcLibraryContainerAlbumsDataSource::supplementary_identifier_for_kind(
                &VlcCollectionSupplementaryElementKind::Custom("OtherKind".to_string())
            ),
            None
        );
    }

    #[test]
    fn page_header_and_nullable_track_list_properties() {
        let header = VlcViewRef::new(10, VLC_LIBRARY_CONTAINER_HEADER_IDENTIFIER);
        let mut ds = VlcLibraryContainerAlbumsDataSource::new(header.clone());

        assert_eq!(ds.page_header(), &header);
        assert_eq!(ds.track_list(), None);

        let mut tracks = VlcViewRef::new(20, VLC_LIBRARY_CONTAINER_TRACKS_IDENTIFIER);
        tracks.attach_filling_superview(99);
        ds.set_track_list(Some(tracks.clone()));
        assert_eq!(ds.track_list(), Some(&tracks));
        assert!(ds.track_list().is_some_and(|v| v.fills_superview));

        let replacement_header = VlcViewRef::new(11, "UpdatedHeader");
        ds.set_page_header(replacement_header.clone());
        assert_eq!(ds.page_header(), &replacement_header);

        ds.set_track_list(None);
        assert_eq!(ds.track_list(), None);
    }

    #[test]
    fn inherits_audio_group_data_source_state_via_deref() {
        let mut album = VlcMediaLibraryAlbum::new(42, "Kind of Blue");
        album.duration = vlc_tick_from_sec(2744);
        let group = VlcMediaLibraryAudioGroup::new(7, "Miles Davis", vec![album.clone()]);

        let mut ds = VlcLibraryContainerAlbumsDataSource::new(VlcViewRef::new(1, "Header"));
        assert!(ds.represented_list_of_albums().is_empty());

        ds.represented_audio_group = Some(group);
        ds.table_views.push(VlcTableViewRef::new(2, "AlbumTable"));

        let mut cv = VlcCollectionViewRef::new(3, "AlbumGrid");
        VlcLibraryAudioGroupDataSource::setup_collection_view(&mut cv);
        ds.collection_view = Some(cv);

        assert_eq!(ds.represented_list_of_albums(), &[album]);
        assert_eq!(ds.table_views.len(), 1);
        assert_eq!(
            ds.collection_view
                .as_ref()
                .map(|c| c.registered_supplementary_identifiers.as_slice()),
            Some(
                [
                    VLC_LIBRARY_CONTAINER_HEADER_IDENTIFIER.to_string(),
                    VLC_LIBRARY_CONTAINER_TRACKS_IDENTIFIER.to_string(),
                ]
                .as_slice()
            )
        );
    }

    #[test]
    fn resolves_supplementary_specs_and_reports_missing_or_unsupported() {
        let header = VlcViewRef::new(1, "HeaderView");
        let mut ds = VlcLibraryContainerAlbumsDataSource::new(header.clone());

        let header_spec = ds
            .resolve_supplementary_spec(&VlcCollectionSupplementaryElementKind::SectionHeader)
            .expect("header should always resolve");
        assert_eq!(header_spec.identifier, VLC_LIBRARY_CONTAINER_HEADER_IDENTIFIER);
        assert_eq!(header_spec.view, header);

        assert_eq!(
            ds.resolve_supplementary_spec(&VlcCollectionSupplementaryElementKind::SectionFooter),
            Err(VlcError::NoObj)
        );

        let tracks = VlcViewRef::new(2, "TracksView");
        ds.set_track_list(Some(tracks.clone()));
        let footer_spec = ds
            .resolve_supplementary_spec(&VlcCollectionSupplementaryElementKind::SectionFooter)
            .expect("footer should resolve when track_list is set");
        assert_eq!(footer_spec.identifier, VLC_LIBRARY_CONTAINER_TRACKS_IDENTIFIER);
        assert_eq!(footer_spec.view, tracks);

        assert!(matches!(
            ds.resolve_supplementary_spec(&VlcCollectionSupplementaryElementKind::Custom(
                "Custom".to_string()
            )),
            Err(VlcError::Unsupported(_))
        ));
    }
}
