//! Pure-Rust port of `modules/gui/macosx/tests/VLCLibraryModelTest.m` from `videolan/vlc`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/macosx/tests/VLCLibraryModelTest.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   compatible with VLC dual-licensed LGPL-2.1-or-later / GPL-2.0-or-later components.
//!
//! Models the `VLCLibraryModel`, `VLCLibraryModelChangeDelegate`,
//! `VLCLibraryModelTestTitleReadGate`, query parameter construction, cache
//! invalidation notifications, and generation-tracked title reference counting
//! tested by `VLCLibraryModelTest` and `VLCLibraryModelTitlesTest`.

use std::collections::{HashMap, VecDeque};

use crate::prelude::*;

/// Notification name emitted when all cached library model lists are dropped.
pub const VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED: &str = "VLCLibraryModelAllCachesDropped";

/// Notification `userInfo` key carrying the model item index.
pub const VLC_LIBRARY_MODEL_INDEX_KEY: &str = "index";

/// Sorting criteria mirroring `vlc_ml_sorting_criteria_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlSortingCriteria {
    #[default]
    Default,
    Alpha,
    Duration,
    InsertionDate,
    LastModificationDate,
    ReleaseDate,
    FileSize,
    Artist,
    PlayCount,
    Album,
    Filename,
    TrackNumber,
}

/// Media item type mirroring `vlc_ml_media_type_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
    Stream,
}

/// Query parameters mirroring `vlc_ml_query_params_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlQueryParams {
    pub pattern: Option<String>,
    pub sort: VlcMlSortingCriteria,
    pub desc: bool,
}

/// Lightweight media item representation mirroring `VLCMediaLibraryMediaItem`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct MediaLibraryMediaItem {
    pub id: i64,
    pub media_type: VlcMlMediaType,
    pub title: String,
}

impl MediaLibraryMediaItem {
    /// Creates a test media item with the given type, id, and title.
    pub fn new(media_type: VlcMlMediaType, id: i64, title: impl Into<String>) -> Self {
        Self {
            id,
            media_type,
            title: title.into(),
        }
    }
}

/// Placeholder representation of `VLCMediaLibraryAlbum`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MediaLibraryAlbum {
    pub id: i64,
    pub title: String,
}

/// Placeholder representation of `VLCMediaLibraryArtist`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MediaLibraryArtist {
    pub id: i64,
    pub name: String,
}

/// Placeholder representation of `VLCMediaLibraryGenre`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MediaLibraryGenre {
    pub id: i64,
    pub name: String,
}

/// Placeholder representation of `VLCMediaLibraryShow`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MediaLibraryShow {
    pub id: i64,
    pub name: String,
}

/// Placeholder representation of `VLCMediaLibraryMovie`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MediaLibraryMovie {
    pub id: i64,
    pub title: String,
}

/// Placeholder representation of `VLCMediaLibraryEntryPoint`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MediaLibraryEntryPoint {
    pub mrl: String,
}

/// Notification payload mirroring `NSNotification` for library model events.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelNotification {
    pub name: String,
    pub user_info: HashMap<String, VlcValue>,
}

impl ModelNotification {
    /// Creates a notification with an empty `user_info` map.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            user_info: HashMap::new(),
        }
    }

    /// Creates a notification carrying `user_info` entries.
    pub fn with_user_info(
        name: impl Into<String>,
        user_info: HashMap<String, VlcValue>,
    ) -> Self {
        Self {
            name: name.into(),
            user_info,
        }
    }
}

/// Change delegate mirroring `VLCLibraryModelChangeDelegate`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryModelChangeDelegate {
    pub throttle_interval: f64,
    pub notifications: Vec<ModelNotification>,
}

impl Default for VlcLibraryModelChangeDelegate {
    fn default() -> Self {
        Self {
            throttle_interval: 0.0,
            notifications: Vec::new(),
        }
    }
}

impl VlcLibraryModelChangeDelegate {
    /// Records a posted notification.
    pub fn post(&mut self, notification: ModelNotification) {
        self.notifications.push(notification);
    }

    /// Returns the number of posted notifications matching `name`.
    pub fn count_named(&self, name: &str) -> usize {
        self.notifications
            .iter()
            .filter(|n| n.name == name)
            .count()
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum TitleSourceKind {
    Audio,
    Video,
}

#[derive(Debug, Clone, Eq, PartialEq)]
enum TitleQueueOp {
    Drop {
        generation: u64,
    },
    UpdateSource {
        source: TitleSourceKind,
        generation: u64,
        titles: Vec<String>,
    },
}

/// Pure-Rust model and title-read gate mirroring `VLCLibraryModel` and
/// `VLCLibraryModelTestTitleReadGate`.
#[derive(Debug, Clone)]
pub struct VlcLibraryModel {
    filter_string: String,
    sort_criteria: VlcMlSortingCriteria,
    sort_descending: bool,
    pub change_delegate: VlcLibraryModelChangeDelegate,

    pub cached_audio_media: Option<Vec<MediaLibraryMediaItem>>,
    pub cached_video_media: Option<Vec<MediaLibraryMediaItem>>,
    pub cached_albums: Option<Vec<MediaLibraryAlbum>>,
    pub cached_artists: Option<Vec<MediaLibraryArtist>>,
    pub cached_genres: Option<Vec<MediaLibraryGenre>>,
    pub cached_list_of_shows: Option<Vec<MediaLibraryShow>>,
    pub cached_list_of_movies: Option<Vec<MediaLibraryMovie>>,
    pub cached_recent_media: Option<Vec<MediaLibraryMediaItem>>,
    pub cached_recent_audio_media: Option<Vec<MediaLibraryMediaItem>>,
    pub cached_history_media: Option<Vec<MediaLibraryMediaItem>>,
    pub cached_list_of_monitored_folders: Option<Vec<MediaLibraryEntryPoint>>,
    pub cached_media_titles: Option<Vec<String>>,

    title_ref_counts: HashMap<String, usize>,
    committed_audio_titles: Vec<String>,
    committed_video_titles: Vec<String>,
    drop_generation: u64,
    hold_next_title_read: bool,
    title_read_held: bool,
    pending_title_ops: VecDeque<TitleQueueOp>,
    pending_drop_notification: bool,
}

impl Default for VlcLibraryModel {
    fn default() -> Self {
        Self::new_without_media_library()
    }
}

impl VlcLibraryModel {
    /// Initializes a `VlcLibraryModel` without an active media library backend.
    pub fn new_without_media_library() -> Self {
        Self {
            filter_string: String::new(),
            sort_criteria: VlcMlSortingCriteria::Default,
            sort_descending: false,
            change_delegate: VlcLibraryModelChangeDelegate::default(),
            cached_audio_media: None,
            cached_video_media: None,
            cached_albums: None,
            cached_artists: None,
            cached_genres: None,
            cached_list_of_shows: None,
            cached_list_of_movies: None,
            cached_recent_media: None,
            cached_recent_audio_media: None,
            cached_history_media: None,
            cached_list_of_monitored_folders: None,
            cached_media_titles: None,
            title_ref_counts: HashMap::new(),
            committed_audio_titles: Vec::new(),
            committed_video_titles: Vec::new(),
            drop_generation: 0,
            hold_next_title_read: false,
            title_read_held: false,
            pending_title_ops: VecDeque::new(),
            pending_drop_notification: false,
        }
    }

    /// Extracts the unsigned model index from a model-item notification's `user_info`.
    pub fn model_index_from_notification(notification: &ModelNotification) -> VlcResult<usize> {
        match notification.user_info.get(VLC_LIBRARY_MODEL_INDEX_KEY) {
            Some(VlcValue::Int(idx)) if *idx >= 0 => usize::try_from(*idx)
                .map_err(|_| VlcError::InvalidArg("index out of usize range".into())),
            Some(_) => Err(VlcError::BadVar),
            None => Err(VlcError::NoVar),
        }
    }

    /// Returns the current filter string.
    pub fn filter_string(&self) -> &str {
        &self.filter_string
    }

    /// Updates `filter_string`; drops all caches and posts `VLCLibraryModelAllCachesDropped`
    /// only when the value actually changes.
    pub fn set_filter_string(&mut self, new_filter: impl Into<String>) {
        let next = new_filter.into();
        if self.filter_string == next {
            return;
        }
        self.filter_string = next;
        self.drop_caches();
    }

    /// Returns the current sort criteria and descending flag.
    pub fn sort_state(&self) -> (VlcMlSortingCriteria, bool) {
        (self.sort_criteria, self.sort_descending)
    }

    /// Updates sort criteria and direction; drops all caches and posts
    /// `VLCLibraryModelAllCachesDropped` only when either changes.
    pub fn sort_by_criteria(&mut self, criteria: VlcMlSortingCriteria, descending: bool) {
        if self.sort_criteria == criteria && self.sort_descending == descending {
            return;
        }
        self.sort_criteria = criteria;
        self.sort_descending = descending;
        self.drop_caches();
    }

    /// Builds `VlcMlQueryParams` reflecting the active filter pattern and sort state.
    /// Empty filter strings map to `pattern: None` (`NULL` in C).
    pub fn query_params(&self) -> VlcMlQueryParams {
        VlcMlQueryParams {
            pattern: if self.filter_string.is_empty() {
                None
            } else {
                Some(self.filter_string.clone())
            },
            sort: self.sort_criteria,
            desc: self.sort_descending,
        }
    }

    /// Arms the read gate so the next call to `list_of_media_titles` holds
    /// subsequent title queue updates until `release_title_read` is called.
    pub fn hold_next_title_read(&mut self) {
        self.hold_next_title_read = true;
    }

    /// Returns whether the title queue is currently held.
    pub fn is_title_read_held(&self) -> bool {
        self.title_read_held
    }

    /// Releases the title read gate and drains all queued title-count updates
    /// and coalesced cache-drop notifications.
    pub fn release_title_read(&mut self) {
        self.hold_next_title_read = false;
        self.title_read_held = false;
        self.flush_pending_title_ops();
    }

    /// Replaces `cached_audio_media` and updates audio title reference counts.
    /// Never blocks on a held title queue.
    pub fn set_cached_audio_media(&mut self, media: Option<Vec<MediaLibraryMediaItem>>) {
        let titles = media
            .as_ref()
            .map(|items| items.iter().map(|m| m.title.clone()).collect())
            .unwrap_or_default();
        self.cached_audio_media = media;
        self.enqueue_title_op(TitleQueueOp::UpdateSource {
            source: TitleSourceKind::Audio,
            generation: self.drop_generation,
            titles,
        });
    }

    /// Replaces `cached_video_media` and updates video title reference counts.
    /// Never blocks on a held title queue.
    pub fn set_cached_video_media(&mut self, media: Option<Vec<MediaLibraryMediaItem>>) {
        let titles = media
            .as_ref()
            .map(|items| items.iter().map(|m| m.title.clone()).collect())
            .unwrap_or_default();
        self.cached_video_media = media;
        self.enqueue_title_op(TitleQueueOp::UpdateSource {
            source: TitleSourceKind::Video,
            generation: self.drop_generation,
            titles,
        });
    }

    /// Replaces `cached_recent_audio_media` (history/recent items do not affect title references).
    pub fn set_cached_recent_audio_media(&mut self, media: Option<Vec<MediaLibraryMediaItem>>) {
        self.cached_recent_audio_media = media;
    }

    /// Seeds both audio and video media caches and ensures title updates are submitted.
    pub fn seed_media(
        &mut self,
        audio: Vec<MediaLibraryMediaItem>,
        video: Vec<MediaLibraryMediaItem>,
    ) {
        self.set_cached_audio_media(Some(audio));
        self.set_cached_video_media(Some(video));
    }

    /// Drops all cached collections and schedules/posts `VLCLibraryModelAllCachesDropped`.
    pub fn drop_caches(&mut self) {
        self.cached_audio_media = None;
        self.cached_video_media = None;
        self.cached_albums = None;
        self.cached_artists = None;
        self.cached_genres = None;
        self.cached_list_of_shows = None;
        self.cached_list_of_movies = None;
        self.cached_recent_media = None;
        self.cached_recent_audio_media = None;
        self.cached_history_media = None;
        self.cached_list_of_monitored_folders = None;
        self.cached_media_titles = None;

        self.drop_generation = self.drop_generation.saturating_add(1);
        self.pending_drop_notification = true;
        self.enqueue_title_op(TitleQueueOp::Drop {
            generation: self.drop_generation,
        });
    }

    /// Returns the sorted, deduplicated union of titles from audio and video sources.
    /// If `hold_next_title_read` was armed, engages the read gate after reading.
    pub fn list_of_media_titles(&mut self) -> Vec<String> {
        if !self.title_read_held {
            self.flush_pending_title_ops();
        }
        let result = self.cached_media_titles.clone().unwrap_or_else(|| {
            let mut titles: Vec<String> = self.title_ref_counts.keys().cloned().collect();
            sort_titles_case_insensitive(&mut titles);
            titles
        });
        if self.hold_next_title_read {
            self.hold_next_title_read = false;
            self.title_read_held = true;
        }
        result
    }

    fn enqueue_title_op(&mut self, op: TitleQueueOp) {
        self.pending_title_ops.push_back(op);
        if !self.title_read_held {
            self.flush_pending_title_ops();
        }
    }

    fn flush_pending_title_ops(&mut self) {
        while let Some(op) = self.pending_title_ops.pop_front() {
            match op {
                TitleQueueOp::Drop { generation } => {
                    // Only the latest drop clears state; any earlier drop/rebuild
                    // generation is superseded by subsequent drops.
                    if generation == self.drop_generation {
                        self.title_ref_counts.clear();
                        self.committed_audio_titles.clear();
                        self.committed_video_titles.clear();
                        self.cached_media_titles = None;
                    }
                }
                TitleQueueOp::UpdateSource {
                    source,
                    generation,
                    titles,
                } => {
                    if generation < self.drop_generation {
                        continue;
                    }
                    self.apply_source_title_update(source, titles);
                }
            }
        }

        if self.pending_drop_notification {
            self.pending_drop_notification = false;
            self.change_delegate
                .post(ModelNotification::new(VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED));
        }
    }

    fn apply_source_title_update(&mut self, source: TitleSourceKind, new_titles: Vec<String>) {
        let previous = match source {
            TitleSourceKind::Audio => std::mem::replace(&mut self.committed_audio_titles, new_titles.clone()),
            TitleSourceKind::Video => std::mem::replace(&mut self.committed_video_titles, new_titles.clone()),
        };

        for old_title in previous {
            if let Some(count) = self.title_ref_counts.get_mut(&old_title) {
                if *count <= 1 {
                    self.title_ref_counts.remove(&old_title);
                } else {
                    *count -= 1;
                }
            }
        }

        for title in new_titles {
            *self.title_ref_counts.entry(title).or_insert(0) += 1;
        }

        let mut sorted: Vec<String> = self.title_ref_counts.keys().cloned().collect();
        sort_titles_case_insensitive(&mut sorted);
        self.cached_media_titles = Some(sorted);
    }
}

fn sort_titles_case_insensitive(titles: &mut [String]) {
    titles.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b)));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn audio_item(id: i64, title: &str) -> MediaLibraryMediaItem {
        MediaLibraryMediaItem::new(VlcMlMediaType::Audio, id, title)
    }

    fn video_item(id: i64, title: &str) -> MediaLibraryMediaItem {
        MediaLibraryMediaItem::new(VlcMlMediaType::Video, id, title)
    }

    #[test]
    fn test_notification_index_filter_sort_and_query_params() {
        let mut info = HashMap::new();
        info.insert(VLC_LIBRARY_MODEL_INDEX_KEY.to_string(), VlcValue::Int(17));
        let notif = ModelNotification::with_user_info("test", info);
        assert_eq!(
            VlcLibraryModel::model_index_from_notification(&notif),
            Ok(17)
        );

        let mut model = VlcLibraryModel::new_without_media_library();
        assert_eq!(
            model.query_params(),
            VlcMlQueryParams {
                pattern: None,
                sort: VlcMlSortingCriteria::Default,
                desc: false,
            }
        );

        // Unchanged empty filter must not post a drop notification.
        model.set_filter_string("");
        assert_eq!(
            model
                .change_delegate
                .count_named(VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED),
            0
        );

        // Populating all caches and changing filter drops everything and notifies once.
        model.cached_audio_media = Some(vec![audio_item(1, "A")]);
        model.cached_video_media = Some(vec![video_item(2, "V")]);
        model.cached_albums = Some(vec![MediaLibraryAlbum::default()]);
        model.cached_artists = Some(vec![MediaLibraryArtist::default()]);
        model.cached_genres = Some(vec![MediaLibraryGenre::default()]);
        model.cached_list_of_shows = Some(vec![MediaLibraryShow::default()]);
        model.cached_list_of_movies = Some(vec![MediaLibraryMovie::default()]);
        model.cached_recent_media = Some(vec![audio_item(3, "R")]);
        model.cached_recent_audio_media = Some(vec![audio_item(4, "RA")]);
        model.cached_history_media = Some(vec![audio_item(5, "H")]);
        model.cached_list_of_monitored_folders = Some(vec![MediaLibraryEntryPoint::default()]);
        model.cached_media_titles = Some(vec!["title".to_string()]);

        model.set_filter_string("Beyoncé");
        assert_eq!(model.filter_string(), "Beyoncé");
        assert!(model.cached_audio_media.is_none());
        assert!(model.cached_video_media.is_none());
        assert!(model.cached_albums.is_none());
        assert!(model.cached_artists.is_none());
        assert!(model.cached_genres.is_none());
        assert!(model.cached_list_of_shows.is_none());
        assert!(model.cached_list_of_movies.is_none());
        assert!(model.cached_recent_media.is_none());
        assert!(model.cached_recent_audio_media.is_none());
        assert!(model.cached_history_media.is_none());
        assert!(model.cached_list_of_monitored_folders.is_none());
        assert!(model.cached_media_titles.is_none());
        assert_eq!(
            model
                .change_delegate
                .count_named(VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED),
            1
        );

        // Repeating the same filter does not notify; changing sort criteria/direction does.
        model.set_filter_string("Beyoncé");
        assert_eq!(
            model
                .change_delegate
                .count_named(VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED),
            1
        );

        model.sort_by_criteria(VlcMlSortingCriteria::Duration, true);
        assert_eq!(
            model.query_params(),
            VlcMlQueryParams {
                pattern: Some("Beyoncé".to_string()),
                sort: VlcMlSortingCriteria::Duration,
                desc: true,
            }
        );
        assert_eq!(
            model
                .change_delegate
                .count_named(VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED),
            2
        );

        // Repeating identical sort does not notify; toggling direction or clearing filter does.
        model.sort_by_criteria(VlcMlSortingCriteria::Duration, true);
        assert_eq!(
            model
                .change_delegate
                .count_named(VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED),
            2
        );
        model.sort_by_criteria(VlcMlSortingCriteria::Duration, false);
        model.set_filter_string("");
        assert_eq!(
            model
                .change_delegate
                .count_named(VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED),
            4
        );
        assert_eq!(model.query_params().pattern, None);
    }

    #[test]
    fn test_title_reference_counting_dedup_replacement_and_clearing() {
        let mut model = VlcLibraryModel::new_without_media_library();
        model.seed_media(
            vec![audio_item(1, "Zulu"), audio_item(2, "alpha")],
            vec![video_item(3, "Bravo")],
        );
        assert_eq!(
            model.list_of_media_titles(),
            vec!["alpha", "Bravo", "Zulu"]
        );

        // Shared title across audio + video is deduplicated and preserved when one side changes.
        model.seed_media(
            vec![audio_item(1, "Audio only"), audio_item(2, "Shared")],
            vec![video_item(3, "Shared")],
        );
        model.set_cached_audio_media(Some(vec![audio_item(4, "Replacement")]));
        assert_eq!(
            model.list_of_media_titles(),
            vec!["Replacement", "Shared"]
        );

        // Repeated replacement of the same item does not accumulate duplicate refcounts.
        let single_audio = vec![audio_item(10, "Audio")];
        model.seed_media(single_audio.clone(), vec![video_item(11, "Video")]);
        model.set_cached_audio_media(Some(single_audio.clone()));
        model.set_cached_audio_media(Some(single_audio));
        model.set_cached_audio_media(Some(vec![audio_item(12, "Replacement")]));
        assert_eq!(
            model.list_of_media_titles(),
            vec!["Replacement", "Video"]
        );

        // Recent audio does not add title references.
        model.set_cached_recent_audio_media(Some(vec![audio_item(13, "History only")]));
        assert_eq!(
            model.list_of_media_titles(),
            vec!["Replacement", "Video"]
        );

        // Clearing audio preserves only video title references in cached_media_titles.
        model.seed_media(
            vec![audio_item(1, "Audio only"), audio_item(2, "Shared")],
            vec![video_item(3, "Shared")],
        );
        model.set_cached_audio_media(None);
        assert!(model.cached_audio_media.is_none());
        assert_eq!(model.cached_media_titles, Some(vec!["Shared".to_string()]));
    }

    #[test]
    fn test_delayed_title_updates_do_not_block_audio_replacement() {
        let mut model = VlcLibraryModel::new_without_media_library();
        model.seed_media(
            vec![audio_item(1, "Original")],
            vec![video_item(2, "Video")],
        );
        model.hold_next_title_read();
        assert_eq!(
            model.list_of_media_titles(),
            vec!["Original", "Video"]
        );
        assert!(model.is_title_read_held());

        let replacement = vec![audio_item(3, "Replacement")];
        model.set_cached_audio_media(Some(replacement.clone()));
        assert_eq!(model.cached_audio_media, Some(replacement));
        // Still showing pre-release titles while the title queue is held.
        assert_eq!(
            model.list_of_media_titles(),
            vec!["Original", "Video"]
        );

        model.release_title_read();
        assert!(!model.is_title_read_held());
        assert_eq!(
            model.list_of_media_titles(),
            vec!["Replacement", "Video"]
        );
    }

    #[test]
    fn test_overlapping_and_consecutive_drops_preserve_only_final_titles() {
        // Single drop followed by rebuild while held must not erase rebuilt titles
        // or leak dropped references.
        let mut model = VlcLibraryModel::new_without_media_library();
        let first_audio = audio_item(4, "Shared");
        let second_audio = audio_item(5, "Shared");
        let shared_video = video_item(6, "Shared");
        let other_video = video_item(7, "Video only");

        model.seed_media(
            vec![audio_item(1, "Shared"), audio_item(2, "Old audio")],
            vec![video_item(3, "Shared")],
        );
        model.hold_next_title_read();
        assert_eq!(
            model.list_of_media_titles(),
            vec!["Old audio", "Shared"]
        );

        model.drop_caches();
        model.seed_media(
            vec![first_audio, second_audio.clone()],
            vec![shared_video, other_video.clone()],
        );
        model.release_title_read();
        assert_eq!(
            model
                .change_delegate
                .count_named(VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED),
            1
        );
        assert_eq!(
            model.list_of_media_titles(),
            vec!["Shared", "Video only"]
        );

        model.set_cached_audio_media(Some(vec![second_audio]));
        model.set_cached_audio_media(Some(Vec::new()));
        model.set_cached_video_media(Some(vec![other_video]));
        assert_eq!(model.list_of_media_titles(), vec!["Video only"]);

        // Consecutive overlapping drops keep only the final source titles.
        model.seed_media(
            vec![audio_item(1, "Old audio")],
            vec![video_item(2, "Old video")],
        );
        model.hold_next_title_read();
        let _ = model.list_of_media_titles();
        model.drop_caches();
        model.seed_media(
            vec![audio_item(3, "Intermediate audio")],
            vec![video_item(4, "Intermediate video")],
        );
        model.drop_caches();
        model.seed_media(
            vec![audio_item(5, "Final audio")],
            vec![video_item(6, "Final video")],
        );
        model.release_title_read();

        assert_eq!(
            model.list_of_media_titles(),
            vec!["Final audio", "Final video"]
        );
        model.set_cached_audio_media(Some(Vec::new()));
        assert_eq!(model.list_of_media_titles(), vec!["Final video"]);
        model.set_cached_video_media(Some(Vec::new()));
        assert!(model.list_of_media_titles().is_empty());
    }
}
