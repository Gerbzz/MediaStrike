//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlevent.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/medialibrary/mlevent.hpp`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with upstream VLC medialibrary headers)
//!
//! Provides `MLEvent`, an owned and simplified representation of `vlc_ml_event_t`
//! that can be safely moved across threads (move-only, non-copyable, matching
//! upstream `MLEvent(MLEvent&&) = default` and `MLEvent(MLEvent const&) = delete`).

use std::fmt;

use crate::prelude::*;

/// Number of thumbnail size variants (`VLC_ML_THUMBNAIL_SIZE_COUNT`).
pub const VLC_ML_THUMBNAIL_SIZE_COUNT: usize = 2;

/// Upstream `vlc_ml_media_type_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcMlMediaType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
}

/// Upstream `vlc_ml_media_subtype_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcMlMediaSubtype {
    #[default]
    Unknown = 0,
    ShowEpisode = 1,
    Movie = 2,
    AlbumTrack = 3,
}

/// Upstream `vlc_ml_thumbnail_size_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum VlcMlThumbnailSize {
    #[default]
    Small = 0,
    Banner = 1,
}

impl VlcMlThumbnailSize {
    /// Returns the array index corresponding to this thumbnail size.
    pub const fn as_index(self) -> usize {
        self as usize
    }

    /// Converts a raw integer size into [`VlcMlThumbnailSize`], if valid.
    pub const fn from_raw(raw: usize) -> Option<Self> {
        match raw {
            0 => Some(Self::Small),
            1 => Some(Self::Banner),
            _ => None,
        }
    }
}

/// Upstream `vlc_ml_thumbnail_status_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcMlThumbnailStatus {
    #[default]
    Missing = 0,
    Available = 1,
    Failure = 2,
    PersistentFailure = 3,
    Crash = 4,
}

/// Upstream `enum vlc_ml_event_type` constants (`VLC_ML_EVENT_*`).
pub const VLC_ML_EVENT_MEDIA_ADDED: i32 = 0;
pub const VLC_ML_EVENT_MEDIA_UPDATED: i32 = 1;
pub const VLC_ML_EVENT_MEDIA_DELETED: i32 = 2;
pub const VLC_ML_EVENT_ARTIST_ADDED: i32 = 3;
pub const VLC_ML_EVENT_ARTIST_UPDATED: i32 = 4;
pub const VLC_ML_EVENT_ARTIST_DELETED: i32 = 5;
pub const VLC_ML_EVENT_ALBUM_ADDED: i32 = 6;
pub const VLC_ML_EVENT_ALBUM_UPDATED: i32 = 7;
pub const VLC_ML_EVENT_ALBUM_DELETED: i32 = 8;
pub const VLC_ML_EVENT_GROUP_ADDED: i32 = 9;
pub const VLC_ML_EVENT_GROUP_UPDATED: i32 = 10;
pub const VLC_ML_EVENT_GROUP_DELETED: i32 = 11;
pub const VLC_ML_EVENT_PLAYLIST_ADDED: i32 = 12;
pub const VLC_ML_EVENT_PLAYLIST_UPDATED: i32 = 13;
pub const VLC_ML_EVENT_PLAYLIST_DELETED: i32 = 14;
pub const VLC_ML_EVENT_GENRE_ADDED: i32 = 15;
pub const VLC_ML_EVENT_GENRE_UPDATED: i32 = 16;
pub const VLC_ML_EVENT_GENRE_DELETED: i32 = 17;
pub const VLC_ML_EVENT_BOOKMARKS_ADDED: i32 = 18;
pub const VLC_ML_EVENT_BOOKMARKS_UPDATED: i32 = 19;
pub const VLC_ML_EVENT_BOOKMARKS_DELETED: i32 = 20;
pub const VLC_ML_EVENT_FOLDER_ADDED: i32 = 21;
pub const VLC_ML_EVENT_FOLDER_UPDATED: i32 = 22;
pub const VLC_ML_EVENT_FOLDER_DELETED: i32 = 23;
pub const VLC_ML_EVENT_DISCOVERY_STARTED: i32 = 24;
pub const VLC_ML_EVENT_DISCOVERY_PROGRESS: i32 = 25;
pub const VLC_ML_EVENT_DISCOVERY_COMPLETED: i32 = 26;
pub const VLC_ML_EVENT_DISCOVERY_FAILED: i32 = 27;
pub const VLC_ML_EVENT_ENTRY_POINT_ADDED: i32 = 28;
pub const VLC_ML_EVENT_ENTRY_POINT_REMOVED: i32 = 29;
pub const VLC_ML_EVENT_ENTRY_POINT_BANNED: i32 = 30;
pub const VLC_ML_EVENT_ENTRY_POINT_UNBANNED: i32 = 31;
pub const VLC_ML_EVENT_BACKGROUND_IDLE_CHANGED: i32 = 32;
pub const VLC_ML_EVENT_PARSING_PROGRESS_UPDATED: i32 = 33;
pub const VLC_ML_EVENT_MEDIA_THUMBNAIL_GENERATED: i32 = 34;
pub const VLC_ML_EVENT_HISTORY_CHANGED: i32 = 35;
pub const VLC_ML_EVENT_RESCAN_STARTED: i32 = 36;
pub const VLC_ML_EVENT_FAVORITES_CHANGED: i32 = 37;

/// Upstream `enum vlc_ml_event_type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum VlcMlEventType {
    MediaAdded = VLC_ML_EVENT_MEDIA_ADDED,
    MediaUpdated = VLC_ML_EVENT_MEDIA_UPDATED,
    MediaDeleted = VLC_ML_EVENT_MEDIA_DELETED,
    ArtistAdded = VLC_ML_EVENT_ARTIST_ADDED,
    ArtistUpdated = VLC_ML_EVENT_ARTIST_UPDATED,
    ArtistDeleted = VLC_ML_EVENT_ARTIST_DELETED,
    AlbumAdded = VLC_ML_EVENT_ALBUM_ADDED,
    AlbumUpdated = VLC_ML_EVENT_ALBUM_UPDATED,
    AlbumDeleted = VLC_ML_EVENT_ALBUM_DELETED,
    GroupAdded = VLC_ML_EVENT_GROUP_ADDED,
    GroupUpdated = VLC_ML_EVENT_GROUP_UPDATED,
    GroupDeleted = VLC_ML_EVENT_GROUP_DELETED,
    PlaylistAdded = VLC_ML_EVENT_PLAYLIST_ADDED,
    PlaylistUpdated = VLC_ML_EVENT_PLAYLIST_UPDATED,
    PlaylistDeleted = VLC_ML_EVENT_PLAYLIST_DELETED,
    GenreAdded = VLC_ML_EVENT_GENRE_ADDED,
    GenreUpdated = VLC_ML_EVENT_GENRE_UPDATED,
    GenreDeleted = VLC_ML_EVENT_GENRE_DELETED,
    BookmarksAdded = VLC_ML_EVENT_BOOKMARKS_ADDED,
    BookmarksUpdated = VLC_ML_EVENT_BOOKMARKS_UPDATED,
    BookmarksDeleted = VLC_ML_EVENT_BOOKMARKS_DELETED,
    FolderAdded = VLC_ML_EVENT_FOLDER_ADDED,
    FolderUpdated = VLC_ML_EVENT_FOLDER_UPDATED,
    FolderDeleted = VLC_ML_EVENT_FOLDER_DELETED,
    DiscoveryStarted = VLC_ML_EVENT_DISCOVERY_STARTED,
    DiscoveryProgress = VLC_ML_EVENT_DISCOVERY_PROGRESS,
    DiscoveryCompleted = VLC_ML_EVENT_DISCOVERY_COMPLETED,
    DiscoveryFailed = VLC_ML_EVENT_DISCOVERY_FAILED,
    EntryPointAdded = VLC_ML_EVENT_ENTRY_POINT_ADDED,
    EntryPointRemoved = VLC_ML_EVENT_ENTRY_POINT_REMOVED,
    EntryPointBanned = VLC_ML_EVENT_ENTRY_POINT_BANNED,
    EntryPointUnbanned = VLC_ML_EVENT_ENTRY_POINT_UNBANNED,
    BackgroundIdleChanged = VLC_ML_EVENT_BACKGROUND_IDLE_CHANGED,
    ParsingProgressUpdated = VLC_ML_EVENT_PARSING_PROGRESS_UPDATED,
    MediaThumbnailGenerated = VLC_ML_EVENT_MEDIA_THUMBNAIL_GENERATED,
    HistoryChanged = VLC_ML_EVENT_HISTORY_CHANGED,
    RescanStarted = VLC_ML_EVENT_RESCAN_STARTED,
    FavoritesChanged = VLC_ML_EVENT_FAVORITES_CHANGED,
}

impl VlcMlEventType {
    /// Converts a raw `i32` event type into [`VlcMlEventType`].
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            VLC_ML_EVENT_MEDIA_ADDED => Some(Self::MediaAdded),
            VLC_ML_EVENT_MEDIA_UPDATED => Some(Self::MediaUpdated),
            VLC_ML_EVENT_MEDIA_DELETED => Some(Self::MediaDeleted),
            VLC_ML_EVENT_ARTIST_ADDED => Some(Self::ArtistAdded),
            VLC_ML_EVENT_ARTIST_UPDATED => Some(Self::ArtistUpdated),
            VLC_ML_EVENT_ARTIST_DELETED => Some(Self::ArtistDeleted),
            VLC_ML_EVENT_ALBUM_ADDED => Some(Self::AlbumAdded),
            VLC_ML_EVENT_ALBUM_UPDATED => Some(Self::AlbumUpdated),
            VLC_ML_EVENT_ALBUM_DELETED => Some(Self::AlbumDeleted),
            VLC_ML_EVENT_GROUP_ADDED => Some(Self::GroupAdded),
            VLC_ML_EVENT_GROUP_UPDATED => Some(Self::GroupUpdated),
            VLC_ML_EVENT_GROUP_DELETED => Some(Self::GroupDeleted),
            VLC_ML_EVENT_PLAYLIST_ADDED => Some(Self::PlaylistAdded),
            VLC_ML_EVENT_PLAYLIST_UPDATED => Some(Self::PlaylistUpdated),
            VLC_ML_EVENT_PLAYLIST_DELETED => Some(Self::PlaylistDeleted),
            VLC_ML_EVENT_GENRE_ADDED => Some(Self::GenreAdded),
            VLC_ML_EVENT_GENRE_UPDATED => Some(Self::GenreUpdated),
            VLC_ML_EVENT_GENRE_DELETED => Some(Self::GenreDeleted),
            VLC_ML_EVENT_BOOKMARKS_ADDED => Some(Self::BookmarksAdded),
            VLC_ML_EVENT_BOOKMARKS_UPDATED => Some(Self::BookmarksUpdated),
            VLC_ML_EVENT_BOOKMARKS_DELETED => Some(Self::BookmarksDeleted),
            VLC_ML_EVENT_FOLDER_ADDED => Some(Self::FolderAdded),
            VLC_ML_EVENT_FOLDER_UPDATED => Some(Self::FolderUpdated),
            VLC_ML_EVENT_FOLDER_DELETED => Some(Self::FolderDeleted),
            VLC_ML_EVENT_DISCOVERY_STARTED => Some(Self::DiscoveryStarted),
            VLC_ML_EVENT_DISCOVERY_PROGRESS => Some(Self::DiscoveryProgress),
            VLC_ML_EVENT_DISCOVERY_COMPLETED => Some(Self::DiscoveryCompleted),
            VLC_ML_EVENT_DISCOVERY_FAILED => Some(Self::DiscoveryFailed),
            VLC_ML_EVENT_ENTRY_POINT_ADDED => Some(Self::EntryPointAdded),
            VLC_ML_EVENT_ENTRY_POINT_REMOVED => Some(Self::EntryPointRemoved),
            VLC_ML_EVENT_ENTRY_POINT_BANNED => Some(Self::EntryPointBanned),
            VLC_ML_EVENT_ENTRY_POINT_UNBANNED => Some(Self::EntryPointUnbanned),
            VLC_ML_EVENT_BACKGROUND_IDLE_CHANGED => Some(Self::BackgroundIdleChanged),
            VLC_ML_EVENT_PARSING_PROGRESS_UPDATED => Some(Self::ParsingProgressUpdated),
            VLC_ML_EVENT_MEDIA_THUMBNAIL_GENERATED => Some(Self::MediaThumbnailGenerated),
            VLC_ML_EVENT_HISTORY_CHANGED => Some(Self::HistoryChanged),
            VLC_ML_EVENT_RESCAN_STARTED => Some(Self::RescanStarted),
            VLC_ML_EVENT_FAVORITES_CHANGED => Some(Self::FavoritesChanged),
            _ => None,
        }
    }

    /// Returns the numeric `enum vlc_ml_event_type` discriminant.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }
}

/// Safe representation of `vlc_ml_thumbnail_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlThumbnail {
    pub psz_mrl: Option<String>,
    pub i_status: VlcMlThumbnailStatus,
}

/// Safe representation of `vlc_ml_media_t` fields accessed by `MLEvent`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlMedia {
    pub i_id: i64,
    pub i_type: VlcMlMediaType,
    pub i_subtype: VlcMlMediaSubtype,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
}

/// Safe representation of `vlc_ml_artist_t` fields accessed by `MLEvent`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct VlcMlEntityRef {
    pub i_id: i64,
}

/// Safe representation of `vlc_ml_bookmark_t` fields accessed by `MLEvent`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct VlcMlBookmark {
    pub i_media_id: i64,
}

/// Safe representation of `vlc_ml_event_t` creation payload.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcMlCreation {
    Media(VlcMlMedia),
    Artist(VlcMlEntityRef),
    Album(VlcMlEntityRef),
    Group(VlcMlEntityRef),
    Playlist(VlcMlEntityRef),
    Genre(VlcMlEntityRef),
    Bookmark(VlcMlBookmark),
    Folder(VlcMlEntityRef),
}

/// Safe representation of upstream `vlc_ml_event_t` passed to `MLEvent::new`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMlEvent {
    pub i_type: VlcMlEventType,
    pub data: VlcMlEventData,
}

/// Variant data of [`VlcMlEvent`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcMlEventData {
    Creation(VlcMlCreation),
    Modification {
        i_entity_id: i64,
    },
    Deletion {
        i_entity_id: i64,
    },
    BackgroundIdleChanged {
        b_idle: bool,
    },
    MediaThumbnailGenerated {
        media: VlcMlMedia,
        i_size: VlcMlThumbnailSize,
        b_success: bool,
    },
    Other,
}

/// Media-specific details for `MLEvent::creation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MlCreationMedia {
    pub i_type: VlcMlMediaType,
    pub i_subtype: VlcMlMediaSubtype,
}

/// Owned creation payload inside [`MLEvent`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MlCreationEvent {
    pub i_entity_id: i64,
    pub media: Option<MlCreationMedia>,
}

/// Owned entity-id payload for modification/deletion inside [`MLEvent`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MlEntityIdEvent {
    pub i_entity_id: i64,
}

/// Owned background idle payload inside [`MLEvent`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MlBackgroundIdleChangedEvent {
    pub b_idle: bool,
}

/// Owned thumbnail-generation payload inside [`MLEvent`].
#[derive(Debug, Eq, PartialEq, Default)]
pub struct MlMediaThumbnailGeneratedEvent {
    pub i_media_id: i64,
    pub i_size: VlcMlThumbnailSize,
    pub b_success: bool,
    pub i_status: VlcMlThumbnailStatus,
    pub psz_mrl: Option<String>,
}

/// Tagged safe equivalent of the C++ anonymous union in `MLEvent`.
#[derive(Debug, Eq, PartialEq)]
pub enum MlEventPayload {
    Creation(MlCreationEvent),
    Modification(MlEntityIdEvent),
    Deletion(MlEntityIdEvent),
    BackgroundIdleChanged(MlBackgroundIdleChangedEvent),
    MediaThumbnailGenerated(MlMediaThumbnailGeneratedEvent),
    Empty,
}

/// Owned (and simplified) version of `vlc_ml_event_t`, which can be moved to
/// another thread (and intentionally forbids copying, matching C++ `MLEvent`).
#[derive(Eq, PartialEq)]
pub struct MLEvent {
    pub i_type: VlcMlEventType,
    pub payload: MlEventPayload,
}

impl fmt::Debug for MLEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MLEvent")
            .field("i_type", &self.i_type)
            .field("payload", &self.payload)
            .finish()
    }
}

impl MLEvent {
    /// Constructs an owned [`MLEvent`] from a [`VlcMlEvent`].
    ///
    /// Mirrors `explicit MLEvent(const vlc_ml_event_t *event)` from
    /// `modules/gui/qt/medialibrary/mlevent.hpp`.
    pub fn try_from_ml_event(event: &VlcMlEvent) -> VlcResult<Self> {
        let payload = match event.i_type {
            VlcMlEventType::MediaAdded => match &event.data {
                VlcMlEventData::Creation(VlcMlCreation::Media(media)) => {
                    MlEventPayload::Creation(MlCreationEvent {
                        i_entity_id: media.i_id,
                        media: Some(MlCreationMedia {
                            i_type: media.i_type,
                            i_subtype: media.i_subtype,
                        }),
                    })
                }
                _ => {
                    return Err(VlcError::InvalidArg(
                        "VLC_ML_EVENT_MEDIA_ADDED requires VlcMlCreation::Media".to_owned(),
                    ));
                }
            },
            VlcMlEventType::ArtistAdded => match &event.data {
                VlcMlEventData::Creation(VlcMlCreation::Artist(artist)) => {
                    MlEventPayload::Creation(MlCreationEvent {
                        i_entity_id: artist.i_id,
                        media: None,
                    })
                }
                _ => {
                    return Err(VlcError::InvalidArg(
                        "VLC_ML_EVENT_ARTIST_ADDED requires VlcMlCreation::Artist".to_owned(),
                    ));
                }
            },
            VlcMlEventType::AlbumAdded => match &event.data {
                VlcMlEventData::Creation(VlcMlCreation::Album(album)) => {
                    MlEventPayload::Creation(MlCreationEvent {
                        i_entity_id: album.i_id,
                        media: None,
                    })
                }
                _ => {
                    return Err(VlcError::InvalidArg(
                        "VLC_ML_EVENT_ALBUM_ADDED requires VlcMlCreation::Album".to_owned(),
                    ));
                }
            },
            VlcMlEventType::GroupAdded => match &event.data {
                VlcMlEventData::Creation(VlcMlCreation::Group(group)) => {
                    MlEventPayload::Creation(MlCreationEvent {
                        i_entity_id: group.i_id,
                        media: None,
                    })
                }
                _ => {
                    return Err(VlcError::InvalidArg(
                        "VLC_ML_EVENT_GROUP_ADDED requires VlcMlCreation::Group".to_owned(),
                    ));
                }
            },
            VlcMlEventType::PlaylistAdded => match &event.data {
                VlcMlEventData::Creation(VlcMlCreation::Playlist(playlist)) => {
                    MlEventPayload::Creation(MlCreationEvent {
                        i_entity_id: playlist.i_id,
                        media: None,
                    })
                }
                _ => {
                    return Err(VlcError::InvalidArg(
                        "VLC_ML_EVENT_PLAYLIST_ADDED requires VlcMlCreation::Playlist".to_owned(),
                    ));
                }
            },
            VlcMlEventType::GenreAdded => match &event.data {
                VlcMlEventData::Creation(VlcMlCreation::Genre(genre)) => {
                    MlEventPayload::Creation(MlCreationEvent {
                        i_entity_id: genre.i_id,
                        media: None,
                    })
                }
                _ => {
                    return Err(VlcError::InvalidArg(
                        "VLC_ML_EVENT_GENRE_ADDED requires VlcMlCreation::Genre".to_owned(),
                    ));
                }
            },
            VlcMlEventType::BookmarksAdded => match &event.data {
                VlcMlEventData::Creation(VlcMlCreation::Bookmark(bookmark)) => {
                    MlEventPayload::Creation(MlCreationEvent {
                        i_entity_id: bookmark.i_media_id,
                        media: None,
                    })
                }
                _ => {
                    return Err(VlcError::InvalidArg(
                        "VLC_ML_EVENT_BOOKMARKS_ADDED requires VlcMlCreation::Bookmark".to_owned(),
                    ));
                }
            },
            VlcMlEventType::MediaUpdated
            | VlcMlEventType::ArtistUpdated
            | VlcMlEventType::AlbumUpdated
            | VlcMlEventType::GroupUpdated
            | VlcMlEventType::PlaylistUpdated
            | VlcMlEventType::GenreUpdated
            | VlcMlEventType::BookmarksUpdated => match event.data {
                VlcMlEventData::Modification { i_entity_id } => {
                    MlEventPayload::Modification(MlEntityIdEvent { i_entity_id })
                }
                _ => {
                    return Err(VlcError::InvalidArg(
                        "updated event requires VlcMlEventData::Modification".to_owned(),
                    ));
                }
            },
            VlcMlEventType::MediaDeleted
            | VlcMlEventType::ArtistDeleted
            | VlcMlEventType::AlbumDeleted
            | VlcMlEventType::GroupDeleted
            | VlcMlEventType::PlaylistDeleted
            | VlcMlEventType::GenreDeleted
            | VlcMlEventType::BookmarksDeleted => match event.data {
                VlcMlEventData::Deletion { i_entity_id } => {
                    MlEventPayload::Deletion(MlEntityIdEvent { i_entity_id })
                }
                _ => {
                    return Err(VlcError::InvalidArg(
                        "deleted event requires VlcMlEventData::Deletion".to_owned(),
                    ));
                }
            },
            VlcMlEventType::BackgroundIdleChanged => match event.data {
                VlcMlEventData::BackgroundIdleChanged { b_idle } => {
                    MlEventPayload::BackgroundIdleChanged(MlBackgroundIdleChangedEvent { b_idle })
                }
                _ => {
                    return Err(VlcError::InvalidArg(
                        "VLC_ML_EVENT_BACKGROUND_IDLE_CHANGED requires BackgroundIdleChanged"
                            .to_owned(),
                    ));
                }
            },
            VlcMlEventType::MediaThumbnailGenerated => match &event.data {
                VlcMlEventData::MediaThumbnailGenerated {
                    media,
                    i_size,
                    b_success,
                } => {
                    let thumbnail = &media.thumbnails[i_size.as_index()];
                    let psz_mrl = if *b_success {
                        thumbnail.psz_mrl.clone()
                    } else {
                        None
                    };
                    MlEventPayload::MediaThumbnailGenerated(MlMediaThumbnailGeneratedEvent {
                        i_media_id: media.i_id,
                        i_size: *i_size,
                        b_success: *b_success,
                        i_status: thumbnail.i_status,
                        psz_mrl,
                    })
                }
                _ => {
                    return Err(VlcError::InvalidArg(
                        "VLC_ML_EVENT_MEDIA_THUMBNAIL_GENERATED requires MediaThumbnailGenerated"
                            .to_owned(),
                    ));
                }
            },
            _ => MlEventPayload::Empty,
        };

        Ok(Self {
            i_type: event.i_type,
            payload,
        })
    }

    /// Returns the numeric `enum vlc_ml_event_type` discriminant.
    pub const fn raw_type(&self) -> i32 {
        self.i_type.as_raw()
    }

    /// Returns the creation payload if this is a creation event.
    pub const fn creation(&self) -> Option<&MlCreationEvent> {
        match &self.payload {
            MlEventPayload::Creation(c) => Some(c),
            _ => None,
        }
    }

    /// Returns the modification payload if this is a modification event.
    pub const fn modification(&self) -> Option<&MlEntityIdEvent> {
        match &self.payload {
            MlEventPayload::Modification(m) => Some(m),
            _ => None,
        }
    }

    /// Returns the deletion payload if this is a deletion event.
    pub const fn deletion(&self) -> Option<&MlEntityIdEvent> {
        match &self.payload {
            MlEventPayload::Deletion(d) => Some(d),
            _ => None,
        }
    }

    /// Returns the background-idle payload if this is a `BackgroundIdleChanged` event.
    pub const fn background_idle_changed(&self) -> Option<&MlBackgroundIdleChangedEvent> {
        match &self.payload {
            MlEventPayload::BackgroundIdleChanged(b) => Some(b),
            _ => None,
        }
    }

    /// Returns the thumbnail-generated payload if this is a `MediaThumbnailGenerated` event.
    pub const fn media_thumbnail_generated(&self) -> Option<&MlMediaThumbnailGeneratedEvent> {
        match &self.payload {
            MlEventPayload::MediaThumbnailGenerated(t) => Some(t),
            _ => None,
        }
    }
}

impl TryFrom<&VlcMlEvent> for MLEvent {
    type Error = VlcError;

    fn try_from(event: &VlcMlEvent) -> Result<Self, Self::Error> {
        Self::try_from_ml_event(event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_added_copies_id_type_and_subtype() {
        let src = VlcMlEvent {
            i_type: VlcMlEventType::MediaAdded,
            data: VlcMlEventData::Creation(VlcMlCreation::Media(VlcMlMedia {
                i_id: 42,
                i_type: VlcMlMediaType::Video,
                i_subtype: VlcMlMediaSubtype::Movie,
                ..Default::default()
            })),
        };

        let ev = MLEvent::try_from_ml_event(&src).expect("media added event should convert");
        assert_eq!(ev.raw_type(), VLC_ML_EVENT_MEDIA_ADDED);
        let creation = ev.creation().expect("creation payload expected");
        assert_eq!(creation.i_entity_id, 42);
        assert_eq!(
            creation.media,
            Some(MlCreationMedia {
                i_type: VlcMlMediaType::Video,
                i_subtype: VlcMlMediaSubtype::Movie,
            })
        );
    }

    #[test]
    fn bookmarks_added_uses_media_id_and_updates_deletes_preserve_entity_id() {
        let bookmark_ev = MLEvent::try_from_ml_event(&VlcMlEvent {
            i_type: VlcMlEventType::BookmarksAdded,
            data: VlcMlEventData::Creation(VlcMlCreation::Bookmark(VlcMlBookmark {
                i_media_id: 9001,
            })),
        })
        .expect("bookmarks added should convert");
        assert_eq!(bookmark_ev.creation().unwrap().i_entity_id, 9001);
        assert_eq!(bookmark_ev.creation().unwrap().media, None);

        let updated_ev = MLEvent::try_from_ml_event(&VlcMlEvent {
            i_type: VlcMlEventType::PlaylistUpdated,
            data: VlcMlEventData::Modification { i_entity_id: 17 },
        })
        .expect("playlist updated should convert");
        assert_eq!(updated_ev.modification().unwrap().i_entity_id, 17);

        let deleted_ev = MLEvent::try_from_ml_event(&VlcMlEvent {
            i_type: VlcMlEventType::GenreDeleted,
            data: VlcMlEventData::Deletion { i_entity_id: 88 },
        })
        .expect("genre deleted should convert");
        assert_eq!(deleted_ev.deletion().unwrap().i_entity_id, 88);
    }

    #[test]
    fn thumbnail_generated_clones_mrl_only_on_success() {
        let mut media = VlcMlMedia {
            i_id: 77,
            ..Default::default()
        };
        media.thumbnails[VlcMlThumbnailSize::Banner.as_index()] = VlcMlThumbnail {
            psz_mrl: Some("file:///tmp/banner.jpg".to_owned()),
            i_status: VlcMlThumbnailStatus::Available,
        };

        let ok_ev = MLEvent::try_from_ml_event(&VlcMlEvent {
            i_type: VlcMlEventType::MediaThumbnailGenerated,
            data: VlcMlEventData::MediaThumbnailGenerated {
                media: media.clone(),
                i_size: VlcMlThumbnailSize::Banner,
                b_success: true,
            },
        })
        .expect("successful thumbnail event should convert");

        let ok_thumb = ok_ev.media_thumbnail_generated().unwrap();
        assert_eq!(ok_thumb.i_media_id, 77);
        assert_eq!(ok_thumb.i_size, VlcMlThumbnailSize::Banner);
        assert!(ok_thumb.b_success);
        assert_eq!(ok_thumb.i_status, VlcMlThumbnailStatus::Available);
        assert_eq!(ok_thumb.psz_mrl.as_deref(), Some("file:///tmp/banner.jpg"));

        let fail_ev = MLEvent::try_from_ml_event(&VlcMlEvent {
            i_type: VlcMlEventType::MediaThumbnailGenerated,
            data: VlcMlEventData::MediaThumbnailGenerated {
                media,
                i_size: VlcMlThumbnailSize::Banner,
                b_success: false,
            },
        })
        .expect("failed thumbnail event should convert");

        let fail_thumb = fail_ev.media_thumbnail_generated().unwrap();
        assert!(!fail_thumb.b_success);
        assert_eq!(fail_thumb.psz_mrl, None);
    }

    #[test]
    fn idle_other_and_mismatched_events_behave_faithfully() {
        let idle_ev = MLEvent::try_from_ml_event(&VlcMlEvent {
            i_type: VlcMlEventType::BackgroundIdleChanged,
            data: VlcMlEventData::BackgroundIdleChanged { b_idle: true },
        })
        .expect("idle changed should convert");
        assert!(idle_ev.background_idle_changed().unwrap().b_idle);

        let rescan_ev = MLEvent::try_from_ml_event(&VlcMlEvent {
            i_type: VlcMlEventType::RescanStarted,
            data: VlcMlEventData::Other,
        })
        .expect("unhandled upstream variant yields Empty payload");
        assert_eq!(rescan_ev.payload, MlEventPayload::Empty);

        let err = MLEvent::try_from_ml_event(&VlcMlEvent {
            i_type: VlcMlEventType::MediaAdded,
            data: VlcMlEventData::Other,
        })
        .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert_eq!(VlcMlEventType::from_raw(VLC_ML_EVENT_FAVORITES_CHANGED), Some(VlcMlEventType::FavoritesChanged));
        assert_eq!(VlcMlEventType::from_raw(999), None);
    }
}
