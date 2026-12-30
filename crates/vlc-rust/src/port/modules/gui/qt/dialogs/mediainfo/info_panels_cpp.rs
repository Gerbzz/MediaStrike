//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/mediainfo/info_panels.cpp`
//! (and its paired declarations in `info_panels.hpp`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/dialogs/mediainfo/info_panels.cpp` (~685 LOC)
//! - Copyright (C) 2006-2007 the VideoLAN team
//! - Authors: Clément Stenac, Jean-Baptiste Kempf, Ilkka Ollakka
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (see upstream headers and crate license).
//!
//! Implements the four MediaInfo Qt dialog panels in pure, self-contained safe Rust:
//! 1. [`MetaPanel`] — editable standard metadata fields, cover art state, edit-mode tracking,
//!    and audio fingerprinting trigger.
//! 2. [`ExtraMetaPanel`] — read-only two-column property/value table for `DiscNumber`, `URL`,
//!    and `vlc_meta_CopyExtraNames` entries.
//! 3. [`InfoPanel`] — read-only stream/codec category tree (skipping hidden `.`-prefixed
//!    categories per `info_category_IsHidden`).
//! 4. [`InputStatsPanel`] — read/demux/video/audio statistics tree with KiB and `kb/s`
//!    formatting plus rolling 60-sample bitrate history ([`VlcStatsViewState`]).

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Standard VLC metadata key constants corresponding to `VLC_META_*` in `vlc_meta.h`.
pub const VLC_META_TITLE: &str = "Title";
pub const VLC_META_ARTIST: &str = "Artist";
pub const VLC_META_GENRE: &str = "Genre";
pub const VLC_META_COPYRIGHT: &str = "Copyright";
pub const VLC_META_ALBUM: &str = "Album";
pub const VLC_META_TRACK_NUMBER: &str = "Track Number";
pub const VLC_META_TRACK_TOTAL: &str = "Track Total";
pub const VLC_META_DESCRIPTION: &str = "Description";
pub const VLC_META_DATE: &str = "Date";
pub const VLC_META_URL: &str = "URL";
pub const VLC_META_LANGUAGE: &str = "Language";
pub const VLC_META_NOW_PLAYING: &str = "Now Playing";
pub const VLC_META_ES_NOW_PLAYING: &str = "ES Now Playing";
pub const VLC_META_PUBLISHER: &str = "Publisher";
pub const VLC_META_ENCODED_BY: &str = "Encoded by";
pub const VLC_META_ART_URL: &str = "Artwork URL";
pub const VLC_META_DISCNUMBER: &str = "Disc Number";

/// UI layout constants used in `MetaPanel` and `InputStatsPanel`.
pub const DATE_INPUT_MASK: &str = "0000";
pub const DATE_MAX_WIDTH: u32 = 140;
pub const SEQ_MAX_WIDTH: u32 = 64;
pub const STATS_GRAPH_HEIGHT: u32 = 100;
pub const STATS_VALUE_COL_WIDTH: u32 = 200;
pub const STATS_GRAPH_COLOR_HEX: &str = "#ff8c00";
pub const STATS_HISTORY_LENGTH: usize = 60;
pub const BYTES_PER_KIB: u64 = 1024;
pub const BITRATE_BYTES_TO_KBPS: f64 = 8000.0;

/// Single key/value information entry (`struct info_t` in `vlc_input_item.h`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InfoEntry {
    pub name: String,
    pub value: String,
}

impl InfoEntry {
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
        }
    }
}

/// Information category (`struct info_category_t` in `vlc_input_item.h`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InfoCategory {
    pub name: String,
    pub infos: Vec<InfoEntry>,
}

impl InfoCategory {
    pub fn new(name: impl Into<String>, infos: Vec<InfoEntry>) -> Self {
        Self {
            name: name.into(),
            infos,
        }
    }

    /// Mirrors `info_category_IsHidden(info_category_t *cat)`:
    /// categories whose name begins with `'.'` (e.g. `".stat"`) are hidden from UI panels.
    pub fn is_hidden(&self) -> bool {
        self.name.starts_with('.')
    }
}

/// Input/demux/decoder/output statistics (`struct input_stats_t` in `vlc_input_item.h`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct InputStats {
    pub read_packets: u64,
    pub read_bytes: u64,
    pub input_bitrate: f32,

    pub demux_read_packets: u64,
    pub demux_read_bytes: u64,
    pub demux_bitrate: f32,
    pub demux_corrupted: u64,
    pub demux_discontinuity: u64,

    pub decoded_audio: u64,
    pub decoded_video: u64,

    pub displayed_pictures: u64,
    pub late_pictures: u64,
    pub lost_pictures: u64,

    pub played_abuffers: u64,
    pub lost_abuffers: u64,
}

/// Pure-Rust representation of `input_item_t` fields accessed by MediaInfo panels.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputItemData {
    pub name: String,
    pub uri: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
    pub extra_meta: Vec<(String, String)>,
    pub categories: Vec<InfoCategory>,
}

impl InputItemData {
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            uri: uri.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
            extra_meta: Vec::new(),
            categories: Vec::new(),
        }
    }

    /// Mirrors `input_item_GetTitleFbName`: returns `Title` metadata if non-empty,
    /// otherwise falls back to the item's `name`.
    pub fn title_fb_name(&self) -> &str {
        match self.meta.get(VLC_META_TITLE) {
            Some(title) if !title.is_empty() => title,
            _ => &self.name,
        }
    }

    /// Mirrors `input_item_GetNowPlayingFb`: returns `Now Playing` if non-empty,
    /// otherwise falls back to `ES Now Playing`.
    pub fn now_playing_fb(&self) -> Option<&str> {
        self.meta
            .get(VLC_META_NOW_PLAYING)
            .filter(|s| !s.is_empty())
            .or_else(|| {
                self.meta
                    .get(VLC_META_ES_NOW_PLAYING)
                    .filter(|s| !s.is_empty())
            })
    }

    pub fn set_meta(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.meta.set(key, value);
    }

    pub fn get_meta_non_empty(&self, key: &str) -> &str {
        self.meta.get(key).filter(|s| !s.is_empty()).unwrap_or("")
    }

    pub fn set_extra_meta(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let key = key.into();
        let value = value.into();
        if let Some(entry) = self.extra_meta.iter_mut().find(|(k, _)| k == &key) {
            entry.1 = value;
        } else {
            self.extra_meta.push((key, value));
        }
    }
}

/// Shared handle mirroring Qt's `SharedInputItem`.
pub type SharedInputItem = Arc<Mutex<InputItemData>>;

/// Checks `Chromaprint::isSupported(uri)` semantics from `chromaprint.cpp`.
pub fn is_chromaprint_supported(uri: &str, chromaprint_module_available: bool) -> bool {
    if !chromaprint_module_available {
        return false;
    }
    uri.starts_with("file://") || uri.starts_with('/')
}

/// Backend writer trait modeling `input_item_WriteMeta` and `THEMIM->refreshMediaMeta`.
pub trait MetaWriter {
    fn write_meta(&mut self, item: &InputItemData) -> VlcResult<()>;
    fn refresh_media_meta(&mut self, _item: &InputItemData) {}
}

/// Grid placement descriptor for a field inside [`MetaPanel`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetaGridField {
    pub label: String,
    pub row: u32,
    pub col: u32,
    pub row_span: u32,
    pub col_span: i32,
    pub read_only: bool,
    pub align_right: bool,
    pub max_width: Option<u32>,
    pub input_mask: Option<String>,
}

/// Cover art widget state (`CoverArtLabel` in `info_panels.cpp`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CoverArtState {
    pub item_uri: Option<String>,
    pub art_url: String,
}

impl CoverArtState {
    pub fn set_item(&mut self, item: &InputItemData) {
        self.item_uri = Some(item.uri.clone());
        self.art_url = item.get_meta_non_empty(VLC_META_ART_URL).to_string();
    }

    pub fn clear(&mut self) {
        self.item_uri = None;
        self.art_url.clear();
    }
}

/// Events / Qt signals emitted by [`MetaPanel`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetaPanelEvent {
    UriSet(String),
    Editing,
    Warning { title: String, message: String },
    FingerprintRequested { uri: String },
    MediaMetaRefreshed { uri: String },
}

/// First Panel - Meta Info (`MetaPanel` in `info_panels.cpp`).
///
/// Displays editable standard metadata fields, cover art, edit-mode state,
/// and Chromaprint audio fingerprinting availability.
#[derive(Debug, Clone)]
pub struct MetaPanel {
    input: Option<SharedInputItem>,
    in_edit_mode: bool,
    chromaprint_available: bool,

    pub title_text: String,
    pub artist_text: String,
    pub genre_text: String,
    pub copyright_text: String,
    pub collection_text: String,
    pub seqnum_text: String,
    pub seqtot_text: String,

    pub description_text: String,
    pub date_text: String,
    pub language_text: String,
    pub nowplaying_text: String,
    pub publisher_text: String,
    pub encodedby_text: String,
    pub art_cover: CoverArtState,

    pub current_url: String,
    pub fingerprint_enabled: bool,
    pub layout: Vec<MetaGridField>,
    pub events: Vec<MetaPanelEvent>,
}

impl Default for MetaPanel {
    fn default() -> Self {
        Self::new(true)
    }
}

impl MetaPanel {
    /// Constructs a new `MetaPanel` with the exact grid layout from `MetaPanel::MetaPanel`.
    pub fn new(chromaprint_available: bool) -> Self {
        let mut layout = Vec::new();
        let mut line: u32 = 0;

        fn push_meta(
            layout: &mut Vec<MetaGridField>,
            line: &mut u32,
            label: &str,
            col: u32,
            colspan: i32,
            read_only: bool,
        ) {
            layout.push(MetaGridField {
                label: label.to_string(),
                row: *line + 1,
                col,
                row_span: 1,
                col_span: colspan,
                read_only,
                align_right: false,
                max_width: None,
                input_mask: None,
            });
            *line += 1;
        }

        // Title, artist, album
        push_meta(&mut layout, &mut line, VLC_META_TITLE, 0, 10, false);
        line += 1;
        push_meta(&mut layout, &mut line, VLC_META_ARTIST, 0, 10, false);
        line += 1;
        push_meta(&mut layout, &mut line, VLC_META_ALBUM, 0, 7, false);

        // Date (column 7, span -1, right aligned, 0000 mask, max width 140)
        layout.push(MetaGridField {
            label: VLC_META_DATE.to_string(),
            row: line,
            col: 7,
            row_span: 1,
            col_span: -1,
            read_only: false,
            align_right: true,
            max_width: Some(DATE_MAX_WIDTH),
            input_mask: Some(DATE_INPUT_MASK.to_string()),
        });
        line += 1;

        // Genre & Track number / total
        push_meta(&mut layout, &mut line, VLC_META_GENRE, 0, 7, false);
        layout.push(MetaGridField {
            label: VLC_META_TRACK_NUMBER.to_string(),
            row: line,
            col: 7,
            row_span: 1,
            col_span: 1,
            read_only: false,
            align_right: true,
            max_width: Some(SEQ_MAX_WIDTH),
            input_mask: None,
        });
        layout.push(MetaGridField {
            label: "/".to_string(),
            row: line,
            col: 9,
            row_span: 1,
            col_span: 1,
            read_only: false,
            align_right: true,
            max_width: Some(SEQ_MAX_WIDTH),
            input_mask: None,
        });
        line += 1;

        // Now Playing (read-only) & Language on the same line
        push_meta(&mut layout, &mut line, VLC_META_NOW_PLAYING, 0, 7, true);
        line -= 1;
        push_meta(&mut layout, &mut line, VLC_META_LANGUAGE, 7, -1, false);
        line += 1;

        // Publisher, Copyright, Encoded By, Comments
        push_meta(&mut layout, &mut line, VLC_META_PUBLISHER, 0, 7, false);
        line += 1;
        push_meta(&mut layout, &mut line, VLC_META_COPYRIGHT, 0, 7, false);
        line += 1;
        push_meta(&mut layout, &mut line, VLC_META_ENCODED_BY, 0, 7, false);
        line += 1;
        layout.push(MetaGridField {
            label: "Comments".to_string(),
            row: line + 1,
            col: 0,
            row_span: 1,
            col_span: 7,
            read_only: false,
            align_right: false,
            max_width: None,
            input_mask: None,
        });

        Self {
            input: None,
            in_edit_mode: false,
            chromaprint_available,
            title_text: String::new(),
            artist_text: String::new(),
            genre_text: String::new(),
            copyright_text: String::new(),
            collection_text: String::new(),
            seqnum_text: String::new(),
            seqtot_text: String::new(),
            description_text: String::new(),
            date_text: String::new(),
            language_text: String::new(),
            nowplaying_text: String::new(),
            publisher_text: String::new(),
            encodedby_text: String::new(),
            art_cover: CoverArtState::default(),
            current_url: String::new(),
            fingerprint_enabled: false,
            layout,
            events: Vec::new(),
        }
    }

    /// Mirrors `MetaPanel::update(const SharedInputItem&)`.
    pub fn update(&mut self, item: Option<SharedInputItem>) {
        let Some(item_arc) = item else {
            self.clear();
            return;
        };

        // Don't update if currently in edit mode.
        if self.in_edit_mode {
            return;
        }

        let guard = match item_arc.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };

        self.title_text = guard.title_fb_name().to_string();

        if !guard.uri.is_empty() {
            self.events.push(MetaPanelEvent::UriSet(guard.uri.clone()));
        }
        self.fingerprint_enabled =
            is_chromaprint_supported(&guard.uri, self.chromaprint_available);

        self.artist_text = guard.get_meta_non_empty(VLC_META_ARTIST).to_string();
        self.genre_text = guard.get_meta_non_empty(VLC_META_GENRE).to_string();
        self.copyright_text = guard.get_meta_non_empty(VLC_META_COPYRIGHT).to_string();
        self.collection_text = guard.get_meta_non_empty(VLC_META_ALBUM).to_string();
        // Description update suppresses textChanged -> enterEditMode.
        self.description_text = guard.get_meta_non_empty(VLC_META_DESCRIPTION).to_string();
        self.language_text = guard.get_meta_non_empty(VLC_META_LANGUAGE).to_string();
        self.publisher_text = guard.get_meta_non_empty(VLC_META_PUBLISHER).to_string();
        self.encodedby_text = guard.get_meta_non_empty(VLC_META_ENCODED_BY).to_string();

        self.date_text = guard.get_meta_non_empty(VLC_META_DATE).to_string();
        self.seqnum_text = guard.get_meta_non_empty(VLC_META_TRACK_NUMBER).to_string();
        self.seqtot_text = guard.get_meta_non_empty(VLC_META_TRACK_TOTAL).to_string();

        if let Some(np) = guard.now_playing_fb() {
            self.nowplaying_text = np.to_string();
        }

        self.art_cover.set_item(&guard);
        self.current_url = guard.get_meta_non_empty(VLC_META_ART_URL).to_string();

        drop(guard);
        self.input = Some(item_arc);
    }

    /// Mirrors `MetaPanel::saveMeta()`.
    pub fn save_meta(&mut self, writer: Option<&mut dyn MetaWriter>) -> bool {
        let Some(item_arc) = self.input.as_ref() else {
            self.events.push(MetaPanelEvent::Warning {
                title: "Metadata".to_string(),
                message: "Not editing a file".to_string(),
            });
            return false;
        };

        let snapshot = {
            let mut guard = match item_arc.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };

            guard.set_meta(VLC_META_TITLE, self.title_text.clone());
            guard.set_meta(VLC_META_ARTIST, self.artist_text.clone());
            guard.set_meta(VLC_META_ALBUM, self.collection_text.clone());
            guard.set_meta(VLC_META_GENRE, self.genre_text.clone());
            guard.set_meta(VLC_META_TRACK_NUMBER, self.seqnum_text.clone());
            guard.set_meta(VLC_META_TRACK_TOTAL, self.seqtot_text.clone());
            guard.set_meta(VLC_META_DATE, self.date_text.clone());
            guard.set_meta(VLC_META_LANGUAGE, self.language_text.clone());
            guard.set_meta(VLC_META_COPYRIGHT, self.copyright_text.clone());
            guard.set_meta(VLC_META_PUBLISHER, self.publisher_text.clone());
            guard.set_meta(VLC_META_DESCRIPTION, self.description_text.clone());
            if !self.current_url.is_empty() {
                guard.set_meta(VLC_META_ART_URL, self.current_url.clone());
            }
            guard.clone()
        };

        // Reset edit mode before writing, matching upstream comment.
        self.in_edit_mode = false;

        if let Some(w) = writer {
            if w.write_meta(&snapshot).is_err() {
                self.events.push(MetaPanelEvent::Warning {
                    title: "Metadata".to_string(),
                    message: "Failed to save metadata".to_string(),
                });
                return false;
            }
            w.refresh_media_meta(&snapshot);
        }

        self.art_cover.set_item(&snapshot);
        self.events.push(MetaPanelEvent::MediaMetaRefreshed {
            uri: snapshot.uri,
        });
        true
    }

    pub fn is_in_edit_mode(&self) -> bool {
        self.in_edit_mode
    }

    pub fn enter_edit_mode(&mut self) {
        self.set_edit_mode(true);
    }

    pub fn set_edit_mode(&mut self, editing: bool) {
        self.in_edit_mode = editing;
        if editing {
            self.events.push(MetaPanelEvent::Editing);
        }
    }

    /// Simulates editing any user-editable text field (`textEdited` / `textChanged`).
    pub fn set_title_edited(&mut self, text: impl Into<String>) {
        self.title_text = text.into();
        self.enter_edit_mode();
    }

    pub fn set_artist_edited(&mut self, text: impl Into<String>) {
        self.artist_text = text.into();
        self.enter_edit_mode();
    }

    pub fn set_album_edited(&mut self, text: impl Into<String>) {
        self.collection_text = text.into();
        self.enter_edit_mode();
    }

    pub fn set_description_edited(&mut self, text: impl Into<String>) {
        self.description_text = text.into();
        self.enter_edit_mode();
    }

    pub fn select_art(&mut self, url: impl Into<String>) {
        self.current_url = url.into();
        self.enter_edit_mode();
    }

    /// Mirrors `MetaPanel::clear()`.
    pub fn clear(&mut self) {
        self.title_text.clear();
        self.artist_text.clear();
        self.genre_text.clear();
        self.copyright_text.clear();
        self.collection_text.clear();
        self.seqnum_text.clear();
        self.seqtot_text.clear();
        self.description_text.clear();
        self.date_text.clear();
        self.language_text.clear();
        self.nowplaying_text.clear();
        self.publisher_text.clear();
        self.encodedby_text.clear();
        self.art_cover.clear();
        self.current_url.clear();
        self.fingerprint_enabled = false;

        self.set_edit_mode(false);
        self.events.push(MetaPanelEvent::UriSet(String::new()));
    }

    /// Mirrors `MetaPanel::fingerprint()`.
    pub fn fingerprint(&mut self) -> bool {
        let Some(item_arc) = self.input.as_ref() else {
            return false;
        };
        let uri = {
            let guard = match item_arc.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard.uri.clone()
        };
        self.events
            .push(MetaPanelEvent::FingerprintRequested { uri });
        true
    }

    /// Mirrors `MetaPanel::fingerprintUpdate(const SharedInputItem&)`.
    pub fn fingerprint_update(&mut self, item: SharedInputItem) {
        self.update(Some(item));
        self.set_edit_mode(true);
    }

    pub fn drain_events(&mut self) -> Vec<MetaPanelEvent> {
        std::mem::take(&mut self.events)
    }
}

/// Single row in [`ExtraMetaPanel`] (`QTableWidget` row).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraMetaRow {
    pub property: String,
    pub value: String,
    pub key_align_right: bool,
    pub key_selectable: bool,
}

/// Second Panel - Extra Meta (`ExtraMetaPanel` in `info_panels.cpp`).
///
/// Displays `DiscNumber`, `URL`, and extra metadata entries in a non-editable two-column table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraMetaPanel {
    pub description: String,
    pub headers: [String; 2],
    rows: Vec<ExtraMetaRow>,
    pub alternating_row_colors: bool,
    pub single_row_selection: bool,
}

impl Default for ExtraMetaPanel {
    fn default() -> Self {
        Self::new()
    }
}

impl ExtraMetaPanel {
    pub fn new() -> Self {
        Self {
            description: "Extra metadata and other information are shown in this panel.\n"
                .to_string(),
            headers: ["Property".to_string(), "Value".to_string()],
            rows: Vec::new(),
            alternating_row_colors: true,
            single_row_selection: true,
        }
    }

    fn add_row(&mut self, key: &str, value: &str) {
        self.rows.push(ExtraMetaRow {
            property: key.to_string(),
            value: value.to_string(),
            key_align_right: true,
            key_selectable: false,
        });
    }

    /// Mirrors `ExtraMetaPanel::update(input_item_t *)`.
    pub fn update(&mut self, item: Option<&InputItemData>) {
        self.rows.clear();

        let Some(p_item) = item else {
            return;
        };

        if let Some(disc) = p_item.meta.get(VLC_META_DISCNUMBER) {
            self.add_row(VLC_META_DISCNUMBER, disc);
        }

        if let Some(url) = p_item.meta.get(VLC_META_URL) {
            self.add_row(VLC_META_URL, url);
        }

        for (key, value) in &p_item.extra_meta {
            self.add_row(key, value);
        }
    }

    /// Mirrors `ExtraMetaPanel::clear()`.
    pub fn clear(&mut self) {
        self.rows.clear();
    }

    pub fn rows(&self) -> &[ExtraMetaRow] {
        &self.rows
    }
}

/// Top-level category node in [`InfoPanel`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InfoTreeNode {
    pub name: String,
    pub expanded: bool,
    pub children: Vec<String>,
}

/// Third Panel - Stream / Codec Info (`InfoPanel` in `info_panels.cpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InfoPanel {
    pub description: String,
    categories: Vec<InfoTreeNode>,
}

impl Default for InfoPanel {
    fn default() -> Self {
        Self::new()
    }
}

impl InfoPanel {
    pub fn new() -> Self {
        Self {
            description: "Information about what your media or stream is made of.\n\
                Muxer, Audio and Video Codecs, Subtitles are shown."
                .to_string(),
            categories: Vec::new(),
        }
    }

    /// Mirrors `InfoPanel::update(input_item_t *)`.
    pub fn update(&mut self, item: Option<&InputItemData>) {
        let Some(p_item) = item else {
            self.clear();
            return;
        };

        self.categories.clear();
        for cat in &p_item.categories {
            if cat.is_hidden() {
                continue;
            }
            let children = cat
                .infos
                .iter()
                .map(|info| format!("{}: {}", info.name, info.value))
                .collect();
            self.categories.push(InfoTreeNode {
                name: cat.name.clone(),
                expanded: true,
                children,
            });
        }
    }

    /// Mirrors `InfoPanel::clear()`.
    pub fn clear(&mut self) {
        self.categories.clear();
    }

    pub fn categories(&self) -> &[InfoTreeNode] {
        &self.categories
    }
}

/// Rolling bitrate graph state corresponding to `VLCStatsView` used inside `InputStatsPanel`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcStatsViewState {
    pub recent_samples: Vec<f32>,
    pub history_samples: Vec<f32>,
    pub history_merge_pointer: usize,
    pub block_size: usize,
    pub values_accumulator: f32,
    pub values_accumulator_count: usize,
}

impl Default for VlcStatsViewState {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcStatsViewState {
    pub fn new() -> Self {
        let mut s = Self {
            recent_samples: Vec::new(),
            history_samples: Vec::new(),
            history_merge_pointer: 0,
            block_size: 4,
            values_accumulator: 0.0,
            values_accumulator_count: 0,
        };
        s.reset();
        s
    }

    /// Mirrors `VLCStatsView::reset()`.
    pub fn reset(&mut self) {
        self.history_merge_pointer = 0;
        self.block_size = 4;
        self.values_accumulator = 0.0;
        self.values_accumulator_count = 0;
        self.recent_samples.clear();
        self.history_samples.clear();
    }

    /// Mirrors `VLCStatsView::addValue(float value)` (scales bit/s to kb/s by `/ 1000`).
    pub fn add_value(&mut self, value: f32) {
        let scaled = value / 1000.0;
        if self.recent_samples.len() >= STATS_HISTORY_LENGTH {
            self.recent_samples.remove(0);
        }
        self.recent_samples.push(scaled);
        self.add_history_value(scaled);
    }

    fn add_history_value(&mut self, scaled: f32) {
        let mut next_block_size = self.block_size;
        self.values_accumulator += scaled / (self.block_size as f32);
        self.values_accumulator_count += 1;

        if self.values_accumulator_count == self.block_size {
            self.values_accumulator = 0.0;
            self.values_accumulator_count = 0;

            if self.history_samples.len() >= STATS_HISTORY_LENGTH {
                let idx = self.history_merge_pointer;
                if idx + 1 < self.history_samples.len() {
                    let merged =
                        (self.history_samples[idx] + self.history_samples[idx + 1]) / 2.0;
                    self.history_samples.remove(idx + 1);
                    self.history_samples[idx] = merged;
                }
                self.history_merge_pointer += 1;
                if self.history_merge_pointer > STATS_HISTORY_LENGTH - 1 {
                    self.history_merge_pointer = 0;
                    next_block_size = self.block_size.saturating_shl_or_double();
                }
            }
            self.history_samples.push(scaled);
        }

        self.block_size = next_block_size;
    }
}

trait DoubleBlock {
    fn saturating_shl_or_double(self) -> Self;
}

impl DoubleBlock for usize {
    fn saturating_shl_or_double(self) -> Self {
        self.saturating_mul(2)
    }
}

/// Single stat row in [`InputStatsPanel`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatRow {
    pub label: String,
    pub value: String,
    pub unit: String,
}

impl StatRow {
    pub fn new(label: &str, value: &str, unit: &str) -> Self {
        Self {
            label: label.to_string(),
            value: value.to_string(),
            unit: unit.to_string(),
        }
    }
}

/// Formats a floating-point stat matching `QString().setNum(calc, 'f', 0).leftJustified(6)`.
fn format_stat_float(value: f32) -> String {
    let rounded = value.round();
    let normalized = if rounded == 0.0 { 0.0 } else { rounded };
    format!("{:<6}", format!("{normalized:.0}"))
}

/// Fourth Panel - Input / Video / Audio Statistics (`InputStatsPanel` in `info_panels.cpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputStatsPanel {
    pub description: String,
    pub visible: bool,
    pub audio_expanded: bool,
    pub video_expanded: bool,
    pub input_expanded: bool,

    // Input/Read rows
    pub read_media_stat: StatRow,
    pub input_bitrate_stat: StatRow,
    pub demuxed_stat: StatRow,
    pub stream_bitrate_stat: StatRow,
    pub corrupted_stat: StatRow,
    pub discontinuity_stat: StatRow,

    // Video rows
    pub vdecoded_stat: StatRow,
    pub vdisplayed_stat: StatRow,
    pub vlate_stat: StatRow,
    pub vlost_frames_stat: StatRow,

    // Audio rows
    pub adecoded_stat: StatRow,
    pub aplayed_stat: StatRow,
    pub alost_stat: StatRow,

    pub graph_label: String,
    pub stats_view: VlcStatsViewState,
}

impl Default for InputStatsPanel {
    fn default() -> Self {
        Self::new()
    }
}

impl InputStatsPanel {
    pub fn new() -> Self {
        Self {
            description: "Current media / stream statistics".to_string(),
            visible: true,
            audio_expanded: true,
            video_expanded: true,
            input_expanded: true,
            read_media_stat: StatRow::new("Media data size", "0", "KiB"),
            input_bitrate_stat: StatRow::new("Input bitrate", "0", "kb/s"),
            demuxed_stat: StatRow::new("Demuxed data size", "0", "KiB"),
            stream_bitrate_stat: StatRow::new("Content bitrate", "0", "kb/s"),
            corrupted_stat: StatRow::new("Discarded (corrupted)", "0", ""),
            discontinuity_stat: StatRow::new("Dropped (discontinued)", "0", ""),
            vdecoded_stat: StatRow::new("Decoded", "0", "blocks"),
            vdisplayed_stat: StatRow::new("Displayed", "0", "frames"),
            vlate_stat: StatRow::new("Late", "0", "frames"),
            vlost_frames_stat: StatRow::new("Lost", "0", "frames"),
            adecoded_stat: StatRow::new("Decoded", "0", "blocks"),
            aplayed_stat: StatRow::new("Played", "0", "buffers"),
            alost_stat: StatRow::new("Lost", "0", "buffers"),
            graph_label: format!(
                "<font style=\"color:{STATS_GRAPH_COLOR_HEX}\">Last 60 seconds</font><br/>Overall"
            ),
            stats_view: VlcStatsViewState::new(),
        }
    }

    pub fn set_visible(&mut self, visible: bool) {
        if !visible {
            self.hide();
        } else {
            self.visible = true;
        }
    }

    /// Mirrors `InputStatsPanel::hideEvent(QHideEvent *)`: hides panel and resets `statsView`.
    pub fn hide(&mut self) {
        self.visible = false;
        self.stats_view.reset();
    }

    /// Mirrors `InputStatsPanel::update(const input_stats_t&)`.
    pub fn update(&mut self, stats: &InputStats) {
        if !self.visible {
            return;
        }

        self.read_media_stat.value = (stats.read_bytes / BYTES_PER_KIB).to_string();
        let input_kbps = (stats.input_bitrate as f64 * BITRATE_BYTES_TO_KBPS) as f32;
        self.input_bitrate_stat.value = format_stat_float(input_kbps);

        self.demuxed_stat.value = (stats.demux_read_bytes / BYTES_PER_KIB).to_string();
        let demux_kbps = (stats.demux_bitrate as f64 * BITRATE_BYTES_TO_KBPS) as f32;
        self.stream_bitrate_stat.value = format_stat_float(demux_kbps);

        self.corrupted_stat.value = stats.demux_corrupted.to_string();
        self.discontinuity_stat.value = stats.demux_discontinuity.to_string();

        self.stats_view.add_value(input_kbps);

        self.vdecoded_stat.value = stats.decoded_video.to_string();
        self.vdisplayed_stat.value = stats.displayed_pictures.to_string();
        self.vlate_stat.value = stats.late_pictures.to_string();
        self.vlost_frames_stat.value = stats.lost_pictures.to_string();

        self.adecoded_stat.value = stats.decoded_audio.to_string();
        self.aplayed_stat.value = stats.played_abuffers.to_string();
        self.alost_stat.value = stats.lost_abuffers.to_string();
    }

    /// Mirrors `InputStatsPanel::clear()` (intentionally empty in upstream).
    pub fn clear(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockMetaWriter {
        should_fail: bool,
        written: Option<InputItemData>,
        refreshed: bool,
    }

    impl MetaWriter for MockMetaWriter {
        fn write_meta(&mut self, item: &InputItemData) -> VlcResult<()> {
            if self.should_fail {
                return Err(VlcError::Generic("write failed".into()));
            }
            self.written = Some(item.clone());
            Ok(())
        }

        fn refresh_media_meta(&mut self, _item: &InputItemData) {
            self.refreshed = true;
        }
    }

    #[test]
    fn meta_panel_update_edit_guard_and_save() {
        let mut item = InputItemData::new("file:///music/track.flac", "fallback_name.flac");
        item.set_meta(VLC_META_ARTIST, "VideoLAN Artist");
        item.set_meta(VLC_META_ES_NOW_PLAYING, "Live ES Stream");
        let shared = Arc::new(Mutex::new(item));

        let mut panel = MetaPanel::new(true);
        panel.update(Some(Arc::clone(&shared)));

        assert_eq!(panel.title_text, "fallback_name.flac");
        assert_eq!(panel.artist_text, "VideoLAN Artist");
        assert_eq!(panel.nowplaying_text, "Live ES Stream");
        assert!(panel.fingerprint_enabled);
        assert!(!panel.is_in_edit_mode());

        // Enter edit mode; subsequent update() must not overwrite user edits.
        panel.set_title_edited("Edited Title");
        assert!(panel.is_in_edit_mode());
        shared.lock().unwrap().set_meta(VLC_META_TITLE, "External Update");
        panel.update(Some(Arc::clone(&shared)));
        assert_eq!(panel.title_text, "Edited Title");

        // Save succeeds and clears edit mode.
        let mut writer = MockMetaWriter {
            should_fail: false,
            written: None,
            refreshed: false,
        };
        assert!(panel.save_meta(Some(&mut writer)));
        assert!(!panel.is_in_edit_mode());
        assert!(writer.refreshed);
        assert_eq!(
            writer.written.as_ref().unwrap().meta.get(VLC_META_TITLE),
            Some("Edited Title")
        );

        // Saving with no item warns and returns false.
        let mut empty_panel = MetaPanel::new(false);
        assert!(!empty_panel.save_meta(None));
        assert!(matches!(
            empty_panel.drain_events().last(),
            Some(MetaPanelEvent::Warning { message, .. }) if message == "Not editing a file"
        ));
    }

    #[test]
    fn extra_meta_panel_lists_disc_url_and_extras() {
        let mut item = InputItemData::new("https://example.org/stream", "Stream");
        item.set_meta(VLC_META_DISCNUMBER, "2");
        item.set_meta(VLC_META_URL, "https://example.org/info");
        item.set_extra_meta("ReplayGain", "-3.2 dB");
        item.set_extra_meta("Encoder", "Lavf60");

        let mut panel = ExtraMetaPanel::new();
        panel.update(Some(&item));

        let rows = panel.rows();
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0].property, VLC_META_DISCNUMBER);
        assert_eq!(rows[0].value, "2");
        assert!(rows[0].key_align_right);
        assert!(!rows[0].key_selectable);
        assert_eq!(rows[1].property, VLC_META_URL);
        assert_eq!(rows[2].property, "ReplayGain");
        assert_eq!(rows[3].value, "Lavf60");

        panel.update(None);
        assert!(panel.rows().is_empty());
    }

    #[test]
    fn info_panel_skips_hidden_categories_and_formats_children() {
        let mut item = InputItemData::new("file:///video.mkv", "video.mkv");
        item.categories.push(InfoCategory::new(
            ".stat",
            vec![InfoEntry::new("read_bytes", "1024")],
        ));
        item.categories.push(InfoCategory::new(
            "Stream 0",
            vec![
                InfoEntry::new("Codec", "H264 - MPEG-4 AVC"),
                InfoEntry::new("Type", "Video"),
            ],
        ));

        let mut panel = InfoPanel::new();
        panel.update(Some(&item));

        assert_eq!(panel.categories().len(), 1);
        assert_eq!(panel.categories()[0].name, "Stream 0");
        assert!(panel.categories()[0].expanded);
        assert_eq!(
            panel.categories()[0].children,
            vec!["Codec: H264 - MPEG-4 AVC", "Type: Video"]
        );

        panel.update(None);
        assert!(panel.categories().is_empty());
    }

    #[test]
    fn input_stats_panel_updates_formats_and_resets_on_hide() {
        let mut panel = InputStatsPanel::new();
        let stats = InputStats {
            read_bytes: 2048,
            input_bitrate: 1.5, // 1.5 * 8000 = 12000 kb/s
            demux_read_bytes: 1024,
            demux_bitrate: 0.25, // 0.25 * 8000 = 2000 kb/s
            demux_corrupted: 3,
            demux_discontinuity: 1,
            decoded_video: 120,
            displayed_pictures: 118,
            late_pictures: 2,
            lost_pictures: 0,
            decoded_audio: 240,
            played_abuffers: 239,
            lost_abuffers: 1,
            ..InputStats::default()
        };

        panel.update(&stats);
        assert_eq!(panel.read_media_stat.value, "2");
        assert_eq!(panel.input_bitrate_stat.value, "12000 ");
        assert_eq!(panel.demuxed_stat.value, "1");
        assert_eq!(panel.stream_bitrate_stat.value, "2000  ");
        assert_eq!(panel.corrupted_stat.value, "3");
        assert_eq!(panel.discontinuity_stat.value, "1");
        assert_eq!(panel.vdecoded_stat.value, "120");
        assert_eq!(panel.vdisplayed_stat.value, "118");
        assert_eq!(panel.vlate_stat.value, "2");
        assert_eq!(panel.vlost_frames_stat.value, "0");
        assert_eq!(panel.adecoded_stat.value, "240");
        assert_eq!(panel.aplayed_stat.value, "239");
        assert_eq!(panel.alost_stat.value, "1");
        assert_eq!(panel.stats_view.recent_samples.len(), 1);

        // Hiding resets stats_view and ignores updates while hidden.
        panel.hide();
        assert!(!panel.visible);
        assert!(panel.stats_view.recent_samples.is_empty());

        let ignored = InputStats {
            read_bytes: 999_999,
            ..InputStats::default()
        };
        panel.update(&ignored);
        assert_eq!(panel.read_media_stat.value, "2");
    }
}
