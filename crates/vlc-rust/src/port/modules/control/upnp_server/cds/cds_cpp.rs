//! Pure-Rust port of `videolan/vlc` `modules/control/upnp_server/cds/cds.cpp`
//! (and its public declarations in `modules/control/upnp_server/cds/cds.hpp`).
//!
//! Copyright © 2024 VLC authors and VideoLAN
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later, matching upstream `videolan/vlc`.

use crate::prelude::{VlcError, VlcResult};

/// Kind of CDS object in the UPnP ContentDirectory Service hierarchy.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ObjectType {
    Item,
    Container,
}

/// Extra medialibrary identity bound to a dynamic CDS object.
///
/// Matches `cds::Object::ExtraIdData` from `Object.hpp`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct ExtraIdData {
    pub ml_id: i64,
    pub parent: String,
}

/// Optional extra identity attached to a dynamic CDS object (`cds::Object::ExtraId`).
pub type ExtraId = Option<ExtraIdData>;

/// Media library context passed to `init_hierarchy` (`ml::MediaLibraryContext`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MediaLibraryContext {
    pub share_private_media: bool,
}

impl MediaLibraryContext {
    /// Creates a new `MediaLibraryContext`.
    pub const fn new(share_private_media: bool) -> Self {
        Self { share_private_media }
    }
}

/// MediaLibrary query helper tags instantiated inside `cds::init_hierarchy`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MlListKind {
    AllAudio,
    AllVideos,
    AllAlbums,
    AllEntryPoints,
    AllArtistsList,
    ArtistAlbumList,
    ArtistTracksList,
    AlbumTracksList,
    AllGenresList,
    GenreAlbumList,
    GenreTracksList,
    PlaylistsList,
    PlaylistMediaList,
}

/// Concrete node specialization in the static CDS object table.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum CdsObjectKind {
    /// Static container holding fixed child object indices (`FixedContainer`).
    FixedContainer { children: Vec<usize> },
    /// Dynamic medialibrary item template (`Item`).
    Item,
    /// Dynamic medialibrary list container (`MLContainer<MLHelper>`).
    MlContainer { helper: MlListKind, child_id: usize },
    /// Dynamic medialibrary folder container (`MLFolderContainer`).
    MlFolderContainer { child_id: usize },
}

/// A node in the UPnP ContentDirectory Service object hierarchy (`cds::Object`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CdsObject {
    pub id: i64,
    pub parent_id: i64,
    pub name: Option<&'static str>,
    pub object_type: ObjectType,
    pub kind: CdsObjectKind,
}

impl CdsObject {
    /// Builds an object ID string based on `extra_id`, matching `cds::Object::get_dynamic_id`.
    ///
    /// Format:
    /// - `"{id}"` when `extra_id` is `None`
    /// - `"{id}:{ml_id}"` when `extra_id.parent` is empty
    /// - `"{id}:{ml_id}({parent})"` when `extra_id.parent` is non-empty
    pub fn dynamic_id(&self, extra_id: &ExtraId) -> String {
        match extra_id {
            None => self.id.to_string(),
            Some(extra) if extra.parent.is_empty() => format!("{}:{}", self.id, extra.ml_id),
            Some(extra) => format!("{}:{}({})", self.id, extra.ml_id, extra.parent),
        }
    }

    /// Returns the child object indices if this object is a `FixedContainer`.
    pub fn fixed_children(&self) -> &[usize] {
        match &self.kind {
            CdsObjectKind::FixedContainer { children } => children.as_slice(),
            _ => &[],
        }
    }
}

struct StrStream<'a> {
    rest: &'a str,
    failed: bool,
}

impl<'a> StrStream<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            rest: input,
            failed: false,
        }
    }

    fn getline(&mut self, delim: Option<char>) -> Option<&'a str> {
        if self.failed || self.rest.is_empty() {
            self.failed = true;
            return None;
        }
        let target = delim.unwrap_or('\n');
        match self.rest.find(target) {
            Some(pos) => {
                let token = &self.rest[..pos];
                self.rest = &self.rest[pos + target.len_utf8()..];
                Some(token)
            }
            None => {
                let token = self.rest;
                self.rest = "";
                Some(token)
            }
        }
    }
}

fn parse_stoull_prefix(token: &str) -> VlcResult<Option<u64>> {
    let s = token.trim_start_matches(|c: char| matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c'));
    let (negative, digits_part) = if let Some(rest) = s.strip_prefix('+') {
        (false, rest)
    } else if let Some(rest) = s.strip_prefix('-') {
        (true, rest)
    } else {
        (false, s)
    };

    let digit_end = digits_part
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits_part.len());
    let digits = &digits_part[..digit_end];
    if digits.is_empty() {
        return Ok(None);
    }

    let mut acc: u64 = 0;
    for b in digits.bytes() {
        let d = (b - b'0') as u64;
        acc = acc
            .checked_mul(10)
            .and_then(|v| v.checked_add(d))
            .ok_or_else(|| VlcError::InvalidArg("Id value out of range".to_string()))?;
    }

    if negative {
        acc = acc.wrapping_neg();
    }
    Ok(Some(acc))
}

fn next_value(ss: &mut StrStream<'_>, delim: char) -> VlcResult<Option<u64>> {
    let Some(token) = ss.getline(Some(delim)) else {
        return Ok(None);
    };
    parse_stoull_prefix(token)
}

/// Splits a CDS object ID string into its object index and optional extra medialibrary ID.
///
/// Mirrors `cds::parse_id` from `modules/control/upnp_server/cds/cds.cpp`:
/// `"OBJ_ID:ML_ID(PARENT_ID)"` -> `(OBJ_ID, Some(ExtraIdData { ml_id, parent }))`
/// or `(OBJ_ID, None)` when `ML_ID` is absent or non-numeric.
pub fn parse_id(id: &str) -> VlcResult<(u32, ExtraId)> {
    let mut ss = StrStream::new(id);
    let parsed_id = next_value(&mut ss, ':')?
        .ok_or_else(|| VlcError::InvalidArg("Invalid id".to_string()))?;
    let parsed_ml_id = next_value(&mut ss, '(')?;

    let mut parent: Option<String> = None;
    if let Some(token) = ss.getline(None)
        && let Some(stripped) = token.strip_suffix(')')
    {
        parent = Some(stripped.to_string());
    }

    let obj_id = parsed_id as u32;
    if let Some(ml_id) = parsed_ml_id {
        Ok((
            obj_id,
            Some(ExtraIdData {
                ml_id: ml_id as i64,
                parent: parent.unwrap_or_default(),
            }),
        ))
    } else {
        Ok((obj_id, None))
    }
}

/// Initializes the UPnP ContentDirectory Service object hierarchy.
///
/// Mirrors `cds::init_hierarchy` from `modules/control/upnp_server/cds/cds.cpp`,
/// preserving the exact node creation order, IDs, parent links, names, and
/// MediaLibrary helper bindings.
pub fn init_hierarchy(_ml: &MediaLibraryContext) -> Vec<CdsObject> {
    let mut hierarchy = Vec::with_capacity(24);

    let add_fixed_container =
        |hierarchy: &mut Vec<CdsObject>, name: &'static str, children: Vec<usize>| -> usize {
            let id = hierarchy.len() as i64;
            for &child_idx in &children {
                hierarchy[child_idx].parent_id = id;
            }
            hierarchy.push(CdsObject {
                id,
                parent_id: -1,
                name: Some(name),
                object_type: ObjectType::Container,
                kind: CdsObjectKind::FixedContainer { children },
            });
            id as usize
        };

    let add_ml_container = |hierarchy: &mut Vec<CdsObject>,
                            helper: MlListKind,
                            name: Option<&'static str>,
                            child_idx: usize|
     -> usize {
        let id = hierarchy.len() as i64;
        hierarchy[child_idx].parent_id = id;
        hierarchy.push(CdsObject {
            id,
            parent_id: -1,
            name,
            object_type: ObjectType::Container,
            kind: CdsObjectKind::MlContainer {
                helper,
                child_id: child_idx,
            },
        });
        id as usize
    };

    // Index 0: Root "Home" fixed container.
    hierarchy.push(CdsObject {
        id: 0,
        parent_id: -1,
        name: Some("Home"),
        object_type: ObjectType::Container,
        kind: CdsObjectKind::FixedContainer {
            children: Vec::new(),
        },
    });

    // Index 1: Shared dynamic Item template.
    hierarchy.push(CdsObject {
        id: 1,
        parent_id: -1,
        name: None,
        object_type: ObjectType::Item,
        kind: CdsObjectKind::Item,
    });
    const ITEM_IDX: usize = 1;

    let add_ml_folder_container = |hierarchy: &mut Vec<CdsObject>| -> usize {
        let id = hierarchy.len() as i64;
        hierarchy.push(CdsObject {
            id,
            parent_id: -1,
            name: None,
            object_type: ObjectType::Container,
            kind: CdsObjectKind::MlFolderContainer { child_id: ITEM_IDX },
        });
        id as usize
    };

    let add_ml_media_container = |hierarchy: &mut Vec<CdsObject>,
                                  helper: MlListKind,
                                  name: Option<&'static str>|
     -> usize {
        let id = hierarchy.len() as i64;
        hierarchy.push(CdsObject {
            id,
            parent_id: -1,
            name,
            object_type: ObjectType::Container,
            kind: CdsObjectKind::MlContainer {
                helper,
                child_id: ITEM_IDX,
            },
        });
        id as usize
    };

    // Build children in exact C++17 left-to-right braced-init-list evaluation order.
    let all_videos = add_ml_media_container(&mut hierarchy, MlListKind::AllVideos, Some("All Video"));
    let video_node = add_fixed_container(&mut hierarchy, "Video", vec![all_videos]);

    let tracks_all = add_ml_media_container(&mut hierarchy, MlListKind::AllAudio, Some("All"));
    let artist_tracks = add_ml_media_container(&mut hierarchy, MlListKind::ArtistTracksList, None);
    let tracks_by_artist = add_ml_container(
        &mut hierarchy,
        MlListKind::AllArtistsList,
        Some("By Artist"),
        artist_tracks,
    );
    let genre_tracks = add_ml_media_container(&mut hierarchy, MlListKind::GenreTracksList, None);
    let tracks_by_genre = add_ml_container(
        &mut hierarchy,
        MlListKind::AllGenresList,
        Some("By Genre"),
        genre_tracks,
    );
    let tracks_node = add_fixed_container(
        &mut hierarchy,
        "Tracks",
        vec![tracks_all, tracks_by_artist, tracks_by_genre],
    );

    let album_tracks_1 = add_ml_media_container(&mut hierarchy, MlListKind::AlbumTracksList, None);
    let albums_all = add_ml_container(
        &mut hierarchy,
        MlListKind::AllAlbums,
        Some("All"),
        album_tracks_1,
    );

    let album_tracks_2 = add_ml_media_container(&mut hierarchy, MlListKind::AlbumTracksList, None);
    let artist_albums = add_ml_container(
        &mut hierarchy,
        MlListKind::ArtistAlbumList,
        None,
        album_tracks_2,
    );
    let albums_by_artist = add_ml_container(
        &mut hierarchy,
        MlListKind::AllArtistsList,
        Some("By Artist"),
        artist_albums,
    );

    let album_tracks_3 = add_ml_media_container(&mut hierarchy, MlListKind::AlbumTracksList, None);
    let genre_albums = add_ml_container(
        &mut hierarchy,
        MlListKind::GenreAlbumList,
        None,
        album_tracks_3,
    );
    let albums_by_genre = add_ml_container(
        &mut hierarchy,
        MlListKind::AllGenresList,
        Some("By Genre"),
        genre_albums,
    );

    let albums_node = add_fixed_container(
        &mut hierarchy,
        "Albums",
        vec![albums_all, albums_by_artist, albums_by_genre],
    );

    let music_node = add_fixed_container(&mut hierarchy, "Music", vec![tracks_node, albums_node]);

    let playlist_media =
        add_ml_media_container(&mut hierarchy, MlListKind::PlaylistMediaList, None);
    let playlists_node = add_ml_container(
        &mut hierarchy,
        MlListKind::PlaylistsList,
        Some("Playlists"),
        playlist_media,
    );

    let folder_container = add_ml_folder_container(&mut hierarchy);
    let folders_node = add_ml_container(
        &mut hierarchy,
        MlListKind::AllEntryPoints,
        Some("Folders"),
        folder_container,
    );

    let root_children = vec![video_node, music_node, playlists_node, folders_node];
    for &child_idx in &root_children {
        hierarchy[child_idx].parent_id = 0;
    }
    if let CdsObjectKind::FixedContainer { children } = &mut hierarchy[0].kind {
        *children = root_children;
    }

    hierarchy
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_id_variants() {
        assert_eq!(parse_id("0").unwrap(), (0, None));
        assert_eq!(parse_id("1:").unwrap(), (1, None));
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
            parse_id("12:99(6:7)").unwrap(),
            (
                12,
                Some(ExtraIdData {
                    ml_id: 99,
                    parent: "6:7".to_string(),
                })
            )
        );
        assert_eq!(
            parse_id("5:10()").unwrap(),
            (
                5,
                Some(ExtraIdData {
                    ml_id: 10,
                    parent: String::new(),
                })
            )
        );
        // Unclosed parenthetical drops parent, matching C++ `token.back() == ')'` check.
        assert_eq!(
            parse_id("5:10(3").unwrap(),
            (
                5,
                Some(ExtraIdData {
                    ml_id: 10,
                    parent: String::new(),
                })
            )
        );
        // Non-numeric ML ID yields None extra id.
        assert_eq!(parse_id("7:abc(3)").unwrap(), (7, None));
    }

    #[test]
    fn parse_id_invalid_and_dynamic_roundtrip() {
        assert!(matches!(parse_id(""), Err(VlcError::InvalidArg(_))));
        assert!(matches!(parse_id("abc"), Err(VlcError::InvalidArg(_))));
        assert!(matches!(parse_id(":12"), Err(VlcError::InvalidArg(_))));

        let obj = CdsObject {
            id: 10,
            parent_id: 11,
            name: None,
            object_type: ObjectType::Container,
            kind: CdsObjectKind::Item,
        };
        let extra = Some(ExtraIdData {
            ml_id: 55,
            parent: "11:4".to_string(),
        });
        let encoded = obj.dynamic_id(&extra);
        assert_eq!(encoded, "10:55(11:4)");
        assert_eq!(parse_id(&encoded).unwrap(), (10, extra));
    }

    #[test]
    fn hierarchy_structure_and_parent_links() {
        let ml = MediaLibraryContext::new(false);
        let h = init_hierarchy(&ml);

        assert_eq!(h.len(), 24);
        assert_eq!(h[0].name, Some("Home"));
        assert_eq!(h[0].parent_id, -1);
        assert_eq!(h[0].fixed_children(), &[3, 19, 21, 23]);

        assert_eq!(h[1].object_type, ObjectType::Item);
        assert_eq!(h[1].kind, CdsObjectKind::Item);
        assert_eq!(h[1].parent_id, -1);

        // Video branch
        assert_eq!(h[3].name, Some("Video"));
        assert_eq!(h[3].parent_id, 0);
        assert_eq!(h[3].fixed_children(), &[2]);
        assert_eq!(h[2].name, Some("All Video"));
        assert_eq!(h[2].parent_id, 3);
        assert_eq!(
            h[2].kind,
            CdsObjectKind::MlContainer {
                helper: MlListKind::AllVideos,
                child_id: 1,
            }
        );

        // Music branch
        assert_eq!(h[19].name, Some("Music"));
        assert_eq!(h[19].parent_id, 0);
        assert_eq!(h[19].fixed_children(), &[9, 18]);

        assert_eq!(h[9].name, Some("Tracks"));
        assert_eq!(h[9].parent_id, 19);
        assert_eq!(h[9].fixed_children(), &[4, 6, 8]);

        assert_eq!(h[18].name, Some("Albums"));
        assert_eq!(h[18].parent_id, 19);
        assert_eq!(h[18].fixed_children(), &[11, 14, 17]);

        // Playlists & Folders branches
        assert_eq!(h[21].name, Some("Playlists"));
        assert_eq!(h[21].parent_id, 0);
        assert_eq!(h[20].parent_id, 21);

        assert_eq!(h[23].name, Some("Folders"));
        assert_eq!(h[23].parent_id, 0);
        assert_eq!(h[22].parent_id, 23);
        assert_eq!(h[22].kind, CdsObjectKind::MlFolderContainer { child_id: 1 });

        // Every object's stored id matches its index in the hierarchy vector.
        for (idx, obj) in h.iter().enumerate() {
            assert_eq!(obj.id, idx as i64);
        }
    }
}
