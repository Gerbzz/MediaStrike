//! Pure-Rust port of `videolan/vlc` `modules/control/upnp_server/cds/cds.hpp`.
//!
//! CDS is short for ContentDirectory Service, the UPnP service that clients use
//! to browse the server media hierarchy.
//!
//! Specs: <http://www.upnp.org/specs/av/UPnP-av-ContentDirectory-v3-Service-20080930.pdf>
//!
//! # Upstream Provenance
//! - File: `modules/control/upnp_server/cds/cds.hpp`
//! - Copyright © 2024 VLC authors and VideoLAN
//! - Authors: Alaric Senat <alaric@videolabs.io>
//! - License: LGPL-2.1-or-later

use crate::prelude::*;

/// Kind of a ContentDirectory Service (`cds::Object::Type`) node.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ObjectType {
    /// Leaf media item (`<item>`).
    Item,
    /// Browsable container (`<container>`).
    Container,
}

/// Optional medialibrary-backed identity attached to a dynamic CDS object ID.
///
/// Mirrors `cds::Object::ExtraIdData`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct ExtraIdData {
    /// Medialibrary object identifier (media, album, artist, genre, playlist, or folder).
    pub ml_id: i64,
    /// Serialized CDS parent object ID when the parent itself carries an `ml_id`.
    pub parent: String,
}

/// Optional extra identification payload for dynamic CDS objects (`cds::Object::ExtraId`).
pub type ExtraId = Option<ExtraIdData>;

/// Backing source kind for nodes in the UPnP CDS hierarchy.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ContainerKind {
    Fixed,
    Item,
    AllVideos,
    AllAudio,
    AllArtists,
    ArtistTracks,
    AllGenres,
    GenreTracks,
    AllAlbums,
    AlbumTracks,
    ArtistAlbums,
    GenreAlbums,
    Playlists,
    PlaylistMedia,
    AllEntryPoints,
    Folder,
}

/// Minimal pure-Rust representation of `ml::MediaLibraryContext`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MediaLibraryContext {
    /// Whether private medialibrary items are exposed over UPnP.
    pub share_private_media: bool,
}

impl MediaLibraryContext {
    /// Creates a new medialibrary context configuration.
    pub const fn new(share_private_media: bool) -> Self {
        Self { share_private_media }
    }
}

/// Opaque UPnP ContentDirectory Service object (`cds::Object`).
///
/// Specs: UPnP-av-ContentDirectory-v3-Service, section "2.2.2 - Object".
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Object {
    pub id: i64,
    pub parent_id: i64,
    pub name: Option<String>,
    pub object_type: ObjectType,
    pub kind: ContainerKind,
    pub children: Vec<usize>,
    pub share_private_media: bool,
}

impl Object {
    /// Constructs a CDS object node.
    pub fn new(
        id: i64,
        parent_id: i64,
        name: Option<&str>,
        object_type: ObjectType,
        kind: ContainerKind,
        share_private_media: bool,
    ) -> Self {
        Self {
            id,
            parent_id,
            name: name.map(str::to_owned),
            object_type,
            kind,
            children: Vec::new(),
            share_private_media,
        }
    }

    /// Returns `true` if this node is a `<container>`.
    pub const fn is_container(&self) -> bool {
        matches!(self.object_type, ObjectType::Container)
    }

    /// Returns `true` if this node is an `<item>`.
    pub const fn is_item(&self) -> bool {
        matches!(self.object_type, ObjectType::Item)
    }

    /// Builds a dynamic CDS object ID string from `self.id` and an optional [`ExtraId`].
    ///
    /// Mirrors `cds::Object::get_dynamic_id`:
    /// - Without `extra_id`: `"<id>"`
    /// - With `extra_id` and empty parent: `"<id>:<ml_id>"`
    /// - With `extra_id` and non-empty parent: `"<id>:<ml_id>(<parent>)"`
    pub fn dynamic_id(&self, extra_id: &ExtraId) -> String {
        match extra_id {
            None => self.id.to_string(),
            Some(extra) if extra.parent.is_empty() => format!("{}:{}", self.id, extra.ml_id),
            Some(extra) => format!("{}:{}({})", self.id, extra.ml_id, extra.parent),
        }
    }
}

/// Splits the given CDS string ID and returns the `cds::Object` index it refers to
/// along with optional extra medialibrary metadata.
///
/// A string ID follows the pattern:
/// `"OBJ_ID:ML_ID(PARENT_ID)"` where:
/// - `OBJ_ID` is the CDS object index (`u32`).
/// - `ML_ID` (optional) is a medialibrary ID (media, album, artist, etc.).
/// - `PARENT_ID` (optional) is the serialized CDS parent object ID, used when the
///   parent itself has an `ML_ID` bound to it.
///
/// Returns [`VlcError::InvalidArg`] if `OBJ_ID` cannot be parsed.
pub fn parse_id(id: &str) -> VlcResult<(u32, ExtraId)> {
    let (obj_part, rest) = match id.split_once(':') {
        Some((head, tail)) => (head, Some(tail)),
        None => (id, None),
    };

    let parsed_id = obj_part
        .parse::<u32>()
        .map_err(|_| VlcError::InvalidArg(format!("Invalid id: {id:?}")))?;

    let Some(after_colon) = rest else {
        return Ok((parsed_id, None));
    };

    if after_colon.is_empty() {
        return Ok((parsed_id, None));
    }

    let (ml_part, parent_part) = match after_colon.split_once('(') {
        Some((ml, parent)) => (ml, Some(parent)),
        None => (after_colon, None),
    };

    let Ok(parsed_ml_id) = ml_part.parse::<i64>() else {
        return Ok((parsed_id, None));
    };

    let parent = match parent_part {
        Some(tail) if tail.ends_with(')') => tail[..tail.len() - 1].to_owned(),
        _ => String::new(),
    };

    Ok((
        parsed_id,
        Some(ExtraIdData {
            ml_id: parsed_ml_id,
            parent,
        }),
    ))
}

/// Initializes the UPnP server CDS object hierarchy.
///
/// This is called once at server startup and mirrors `cds::init_hierarchy`
/// (`modules/control/upnp_server/cds/cds.cpp`), constructing the root `"Home"`
/// container (`id = 0`), the shared dynamic `"Item"` node (`id = 1`), and all
/// Video, Music (Tracks & Albums), Playlists, and Folders containers.
pub fn init_hierarchy(ml: &MediaLibraryContext) -> Vec<Object> {
    let share_private = ml.share_private_media;
    let mut hierarchy = Vec::with_capacity(24);

    // Index 0: Root "Home" fixed container.
    hierarchy.push(Object::new(
        0,
        -1,
        Some("Home"),
        ObjectType::Container,
        ContainerKind::Fixed,
        share_private,
    ));
    // Index 1: Shared leaf media item template.
    hierarchy.push(Object::new(
        1,
        -1,
        None,
        ObjectType::Item,
        ContainerKind::Item,
        share_private,
    ));

    let add_fixed_container =
        |hierarchy: &mut Vec<Object>, name: &str, children: Vec<usize>| -> usize {
            let id = hierarchy.len() as i64;
            for &child_idx in &children {
                hierarchy[child_idx].parent_id = id;
            }
            let mut obj = Object::new(
                id,
                -1,
                Some(name),
                ObjectType::Container,
                ContainerKind::Fixed,
                share_private,
            );
            obj.children = children;
            hierarchy.push(obj);
            hierarchy.len() - 1
        };

    let add_ml_container = |hierarchy: &mut Vec<Object>,
                            kind: ContainerKind,
                            name: Option<&str>,
                            child_idx: usize|
     -> usize {
        let id = hierarchy.len() as i64;
        hierarchy[child_idx].parent_id = id;
        let mut obj = Object::new(
            id,
            -1,
            name,
            ObjectType::Container,
            kind,
            share_private,
        );
        obj.children = vec![child_idx];
        hierarchy.push(obj);
        hierarchy.len() - 1
    };

    let add_ml_media_container =
        |hierarchy: &mut Vec<Object>, kind: ContainerKind, name: Option<&str>| -> usize {
            let id = hierarchy.len() as i64;
            let mut obj = Object::new(
                id,
                -1,
                name,
                ObjectType::Container,
                kind,
                share_private,
            );
            // References the shared Item node (index 1) without modifying item.parent_id.
            obj.children = vec![1];
            hierarchy.push(obj);
            hierarchy.len() - 1
        };

    let add_ml_folder_container = |hierarchy: &mut Vec<Object>| -> usize {
        let id = hierarchy.len() as i64;
        let mut obj = Object::new(
            id,
            -1,
            None,
            ObjectType::Container,
            ContainerKind::Folder,
            share_private,
        );
        obj.children = vec![1];
        hierarchy.push(obj);
        hierarchy.len() - 1
    };

    // Video branch
    let all_videos = add_ml_media_container(&mut hierarchy, ContainerKind::AllVideos, Some("All Video"));
    let video = add_fixed_container(&mut hierarchy, "Video", vec![all_videos]);

    // Music -> Tracks branch
    let all_audio = add_ml_media_container(&mut hierarchy, ContainerKind::AllAudio, Some("All"));
    let artist_tracks =
        add_ml_media_container(&mut hierarchy, ContainerKind::ArtistTracks, None);
    let tracks_by_artist = add_ml_container(
        &mut hierarchy,
        ContainerKind::AllArtists,
        Some("By Artist"),
        artist_tracks,
    );
    let genre_tracks = add_ml_media_container(&mut hierarchy, ContainerKind::GenreTracks, None);
    let tracks_by_genre = add_ml_container(
        &mut hierarchy,
        ContainerKind::AllGenres,
        Some("By Genre"),
        genre_tracks,
    );
    let tracks = add_fixed_container(
        &mut hierarchy,
        "Tracks",
        vec![all_audio, tracks_by_artist, tracks_by_genre],
    );

    // Music -> Albums branch
    let album_tracks_all =
        add_ml_media_container(&mut hierarchy, ContainerKind::AlbumTracks, None);
    let albums_all = add_ml_container(
        &mut hierarchy,
        ContainerKind::AllAlbums,
        Some("All"),
        album_tracks_all,
    );

    let album_tracks_artist =
        add_ml_media_container(&mut hierarchy, ContainerKind::AlbumTracks, None);
    let artist_albums = add_ml_container(
        &mut hierarchy,
        ContainerKind::ArtistAlbums,
        None,
        album_tracks_artist,
    );
    let albums_by_artist = add_ml_container(
        &mut hierarchy,
        ContainerKind::AllArtists,
        Some("By Artist"),
        artist_albums,
    );

    let album_tracks_genre =
        add_ml_media_container(&mut hierarchy, ContainerKind::AlbumTracks, None);
    let genre_albums = add_ml_container(
        &mut hierarchy,
        ContainerKind::GenreAlbums,
        None,
        album_tracks_genre,
    );
    let albums_by_genre = add_ml_container(
        &mut hierarchy,
        ContainerKind::AllGenres,
        Some("By Genre"),
        genre_albums,
    );

    let albums = add_fixed_container(
        &mut hierarchy,
        "Albums",
        vec![albums_all, albums_by_artist, albums_by_genre],
    );

    let music = add_fixed_container(&mut hierarchy, "Music", vec![tracks, albums]);

    // Playlists branch
    let playlist_media =
        add_ml_media_container(&mut hierarchy, ContainerKind::PlaylistMedia, None);
    let playlists = add_ml_container(
        &mut hierarchy,
        ContainerKind::Playlists,
        Some("Playlists"),
        playlist_media,
    );

    // Folders branch
    let folder_container = add_ml_folder_container(&mut hierarchy);
    let folders = add_ml_container(
        &mut hierarchy,
        ContainerKind::AllEntryPoints,
        Some("Folders"),
        folder_container,
    );

    // Attach top-level containers to root "Home" (index 0).
    let top_level = [video, music, playlists, folders];
    for child_idx in top_level {
        hierarchy[child_idx].parent_id = 0;
    }
    hierarchy[0].children = top_level.to_vec();

    hierarchy
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_id_valid_forms() {
        assert_eq!(parse_id("0").unwrap(), (0, None));
        assert_eq!(
            parse_id("1:42").unwrap(),
            (
                1,
                Some(ExtraIdData {
                    ml_id: 42,
                    parent: String::new(),
                })
            )
        );
        assert_eq!(
            parse_id("5:12(3:4)").unwrap(),
            (
                5,
                Some(ExtraIdData {
                    ml_id: 12,
                    parent: "3:4".to_owned(),
                })
            )
        );
        assert_eq!(
            parse_id("7:99()").unwrap(),
            (
                7,
                Some(ExtraIdData {
                    ml_id: 99,
                    parent: String::new(),
                })
            )
        );
    }

    #[test]
    fn parse_id_invalid_and_partial() {
        assert!(matches!(parse_id(""), Err(VlcError::InvalidArg(_))));
        assert!(matches!(parse_id("abc"), Err(VlcError::InvalidArg(_))));
        assert!(matches!(parse_id(":10"), Err(VlcError::InvalidArg(_))));
        assert_eq!(parse_id("4:").unwrap(), (4, None));
        assert_eq!(parse_id("4:not_an_id").unwrap(), (4, None));
    }

    #[test]
    fn object_dynamic_id_formatting() {
        let obj = Object::new(1, -1, None, ObjectType::Item, ContainerKind::Item, false);
        assert_eq!(obj.dynamic_id(&None), "1");
        assert_eq!(
            obj.dynamic_id(&Some(ExtraIdData {
                ml_id: 43,
                parent: String::new(),
            })),
            "1:43"
        );
        assert_eq!(
            obj.dynamic_id(&Some(ExtraIdData {
                ml_id: 43,
                parent: "10:7".to_owned(),
            })),
            "1:43(10:7)"
        );
    }

    #[test]
    fn init_hierarchy_structure() {
        let ml = MediaLibraryContext::new(true);
        let hierarchy = init_hierarchy(&ml);

        assert_eq!(hierarchy.len(), 24);
        assert_eq!(hierarchy[0].name.as_deref(), Some("Home"));
        assert_eq!(hierarchy[0].parent_id, -1);
        assert!(hierarchy[0].is_container());
        assert!(hierarchy[0].share_private_media);

        assert!(hierarchy[1].is_item());
        assert_eq!(hierarchy[1].name, None);
        assert_eq!(hierarchy[1].parent_id, -1);

        let top_names: Vec<Option<&str>> = hierarchy[0]
            .children
            .iter()
            .map(|&idx| hierarchy[idx].name.as_deref())
            .collect();
        assert_eq!(
            top_names,
            vec![Some("Video"), Some("Music"), Some("Playlists"), Some("Folders")]
        );

        for &top_idx in &hierarchy[0].children {
            assert_eq!(hierarchy[top_idx].parent_id, 0);
        }

        // Every object's id must match its index in the hierarchy vector.
        for (idx, obj) in hierarchy.iter().enumerate() {
            assert_eq!(obj.id, idx as i64);
        }
    }
}
