//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/mediainfo/info_panels.hpp`.
//!
//! Original copyright and license provenance:
//! - Copyright (C) 2006-2007 the VideoLAN team
//! - Authors: Clément Stenac <zorglub@videolan.org>,
//!            Jean-Baptiste Kempf <jb@videolan.org>,
//!            Ilkka Ollakka <ileoo@videolan.org>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (see upstream `info_panels.hpp`).
//!
//! Declares and models the four panels used in the Qt Media Information dialogs:
//! - [`MetaPanel`]: editable standard metadata fields, cover art, URI signal, and fingerprinting.
//! - [`ExtraMetaPanel`]: non-editable table of extended metadata key/value pairs.
//! - [`InputStatsPanel`]: live input/demux/video/audio statistics tree and bitrate history view.
//! - [`InfoPanel`]: hierarchical stream/codec information tree.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Header guard constant mirroring `#define VLC_QT_INFO_PANELS_HPP_`.
pub const VLC_QT_INFO_PANELS_HPP_: bool = true;

/// Standard VLC metadata field keys mirrored from `<vlc_meta.h>`.
pub const VLC_META_TITLE: &str = "Title";
pub const VLC_META_ARTIST: &str = "Artist";
pub const VLC_META_GENRE: &str = "Genre";
pub const VLC_META_COPYRIGHT: &str = "Copyright";
pub const VLC_META_ALBUM: &str = "Album";
pub const VLC_META_TRACK_NUMBER: &str = "Track number";
pub const VLC_META_TRACK_TOTAL: &str = "Track total";
pub const VLC_META_DESCRIPTION: &str = "Description";
pub const VLC_META_DATE: &str = "Date";
pub const VLC_META_LANGUAGE: &str = "Language";
pub const VLC_META_NOW_PLAYING: &str = "Now playing";
pub const VLC_META_PUBLISHER: &str = "Publisher";
pub const VLC_META_ENCODED_BY: &str = "Encoded by";
pub const VLC_META_ART_URL: &str = "Artwork URL";
pub const VLC_META_DISC_NUMBER: &str = "Disc number";
pub const VLC_META_URL: &str = "URL";

/// Minimal Qt interface context handle mirroring `qt_intf_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QtIntf {
    pub object_name: String,
    pub allow_meta_write: bool,
    pub chromaprint_supported_schemes: Vec<String>,
}

impl Default for QtIntf {
    fn default() -> Self {
        Self {
            object_name: String::from("qt"),
            allow_meta_write: true,
            chromaprint_supported_schemes: vec![
                String::from("file"),
                String::from("http"),
                String::from("https"),
            ],
        }
    }
}

impl QtIntf {
    /// Checks whether audio fingerprinting is supported for a given media URI.
    pub fn is_chromaprint_supported(&self, uri: &str) -> bool {
        if uri.is_empty() {
            return false;
        }
        match uri.split_once("://") {
            Some((scheme, _)) => self
                .chromaprint_supported_schemes
                .iter()
                .any(|s| s.eq_ignore_ascii_case(scheme)),
            None => true,
        }
    }
}

/// Single key/value entry within an [`InfoCategory`] (`info_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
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

/// Stream/codec information category (`info_category_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InfoCategory {
    pub name: String,
    pub hidden: bool,
    pub infos: Vec<InfoEntry>,
}

impl InfoCategory {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            hidden: false,
            infos: Vec::new(),
        }
    }

    pub fn add_info(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.infos.push(InfoEntry::new(name, value));
    }

    pub const fn is_hidden(&self) -> bool {
        self.hidden
    }
}

/// Input media item descriptor mirroring `input_item_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
    pub extra_meta: BTreeMap<String, String>,
    pub now_playing_es: String,
    pub categories: Vec<InfoCategory>,
}

impl InputItem {
    /// Creates a new `InputItem` with a URI and fallback display name.
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
            extra_meta: BTreeMap::new(),
            now_playing_es: String::new(),
            categories: Vec::new(),
        }
    }

    /// Returns the `Title` metadata if non-empty, falling back to `name`.
    pub fn title_fb_name(&self) -> &str {
        match self.meta.get(VLC_META_TITLE) {
            Some(title) if !title.is_empty() => title,
            _ => &self.name,
        }
    }

    /// Returns `NowPlaying` metadata, falling back to elementary-stream `now_playing_es`.
    pub fn now_playing_fb(&self) -> &str {
        match self.meta.get(VLC_META_NOW_PLAYING) {
            Some(np) if !np.is_empty() => np,
            _ => &self.now_playing_es,
        }
    }

    /// Returns a standard metadata field if present.
    pub fn get_meta(&self, key: &str) -> Option<&str> {
        self.meta.get(key)
    }

    /// Sets a standard metadata field.
    pub fn set_meta(&mut self, key: impl Into<String>, val: impl Into<String>) {
        self.meta.set(key, val);
    }

    /// Sets an extra (non-standard) metadata property.
    pub fn set_extra_meta(&mut self, key: impl Into<String>, val: impl Into<String>) {
        self.extra_meta.insert(key.into(), val.into());
    }
}

/// Ref-counted shared handle mirroring `SharedInputItem`.
#[derive(Debug, Clone, Default)]
pub struct SharedInputItem {
    inner: Option<Arc<Mutex<InputItem>>>,
}

impl SharedInputItem {
    /// Creates an empty/null `SharedInputItem`.
    pub const fn null() -> Self {
        Self { inner: None }
    }

    /// Wraps an [`InputItem`] in a shared thread-safe handle.
    pub fn new(item: InputItem) -> Self {
        Self {
            inner: Some(Arc::new(Mutex::new(item))),
        }
    }

    /// Returns `true` if no underlying `input_item_t` is attached.
    pub const fn is_null(&self) -> bool {
        self.inner.is_none()
    }

    /// Runs a read-only closure on the underlying item if present.
    pub fn with_item<R>(&self, f: impl FnOnce(&InputItem) -> R) -> Option<R> {
        let arc = self.inner.as_ref()?;
        let guard = arc.lock().ok()?;
        Some(f(&guard))
    }

    /// Runs a mutating closure on the underlying item if present.
    pub fn with_item_mut<R>(&self, f: impl FnOnce(&mut InputItem) -> R) -> Option<R> {
        let arc = self.inner.as_ref()?;
        let mut guard = arc.lock().ok()?;
        Some(f(&mut guard))
    }
}

/// Input and playback statistics snapshot mirroring `input_stats_t`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct InputStats {
    pub i_read_bytes: u64,
    pub f_input_bitrate: f32,
    pub i_demux_read_bytes: u64,
    pub f_demux_bitrate: f32,
    pub i_demux_corrupted: u64,
    pub i_demux_discontinuity: u64,
    pub i_decoded_video: u64,
    pub i_displayed_pictures: u64,
    pub i_late_pictures: u64,
    pub i_lost_pictures: u64,
    pub f_displayed_fps: f32,
    pub i_decoded_audio: u64,
    pub i_played_abuffers: u64,
    pub i_lost_abuffers: u64,
}

/// Text alignment flags mirroring `Qt::AlignmentFlag`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QtAlignment {
    #[default]
    Left,
    Right,
    Center,
}

/// Single-line text editor model mirroring `QLineEdit`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QLineEdit {
    text: String,
    pub read_only: bool,
    pub input_mask: Option<String>,
    pub maximum_width: Option<u32>,
    pub alignment: QtAlignment,
}

impl QLineEdit {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }

    pub fn clear(&mut self) {
        self.text.clear();
    }
}

/// Multi-line text editor model mirroring `QTextEdit`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QTextEdit {
    plain_text: String,
    pub accept_rich_text: bool,
}

impl QTextEdit {
    pub fn new() -> Self {
        Self {
            plain_text: String::new(),
            accept_rich_text: false,
        }
    }

    pub fn to_plain_text(&self) -> &str {
        &self.plain_text
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.plain_text = text.into();
    }

    pub fn clear(&mut self) {
        self.plain_text.clear();
    }
}

/// Label widget model mirroring `QLabel`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QLabel {
    pub text: String,
    pub word_wrap: bool,
}

impl QLabel {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            word_wrap: false,
        }
    }
}

/// Push button widget model mirroring `QPushButton`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QPushButton {
    pub text: String,
    pub tooltip: String,
    pub enabled: bool,
    pub minimum_width: u32,
}

impl QPushButton {
    pub fn new(text: impl Into<String>, tooltip: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            tooltip: tooltip.into(),
            enabled: true,
            minimum_width: 0,
        }
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub const fn is_enabled(&self) -> bool {
        self.enabled
    }
}

/// Cover art display widget model mirroring `CoverArtLabel`.
#[derive(Debug, Clone, Default)]
pub struct CoverArtLabel {
    item: SharedInputItem,
    art_url: String,
    pub minimum_width: u32,
}

impl CoverArtLabel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_item(&mut self, item: &SharedInputItem) {
        self.item = item.clone();
        self.art_url = item
            .with_item(|it| it.get_meta(VLC_META_ART_URL).unwrap_or("").to_owned())
            .unwrap_or_default();
    }

    pub fn art_url(&self) -> &str {
        &self.art_url
    }

    pub const fn item(&self) -> &SharedInputItem {
        &self.item
    }

    pub fn clear(&mut self) {
        self.item = SharedInputItem::null();
        self.art_url.clear();
    }
}

/// Table cell item mirroring `QTableWidgetItem`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QTableWidgetItem {
    pub text: String,
    pub alignment: QtAlignment,
    pub selectable: bool,
}

impl QTableWidgetItem {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            alignment: QtAlignment::Left,
            selectable: true,
        }
    }
}

/// Table widget model mirroring `QTableWidget`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QTableWidget {
    pub column_count: usize,
    pub horizontal_headers: Vec<String>,
    pub alternating_row_colors: bool,
    pub rows: Vec<Vec<QTableWidgetItem>>,
}

impl QTableWidget {
    pub fn new(column_count: usize) -> Self {
        Self {
            column_count,
            horizontal_headers: Vec::new(),
            alternating_row_colors: false,
            rows: Vec::new(),
        }
    }

    pub fn set_row_count(&mut self, count: usize) {
        self.rows.truncate(count);
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    pub fn push_row(&mut self, cells: Vec<QTableWidgetItem>) {
        self.rows.push(cells);
    }

    pub fn clear(&mut self) {
        self.rows.clear();
    }
}

/// Tree item model mirroring `QTreeWidgetItem`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QTreeWidgetItem {
    pub columns: Vec<String>,
    pub expanded: bool,
    pub alignment_col1: QtAlignment,
    pub children: Vec<QTreeWidgetItem>,
}

impl QTreeWidgetItem {
    pub fn new(columns: Vec<String>) -> Self {
        Self {
            columns,
            expanded: false,
            alignment_col1: QtAlignment::Left,
            children: Vec::new(),
        }
    }

    pub fn text(&self, column: usize) -> &str {
        self.columns.get(column).map(String::as_str).unwrap_or("")
    }

    pub fn set_text(&mut self, column: usize, value: impl Into<String>) {
        if column >= self.columns.len() {
            self.columns.resize(column + 1, String::new());
        }
        self.columns[column] = value.into();
    }

    pub fn add_child(&mut self, child: QTreeWidgetItem) {
        self.children.push(child);
    }
}

/// Tree widget model mirroring `QTreeWidget`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QTreeWidget {
    pub column_count: usize,
    pub header_hidden: bool,
    pub top_level_items: Vec<QTreeWidgetItem>,
}

impl QTreeWidget {
    pub fn new(column_count: usize) -> Self {
        Self {
            column_count,
            header_hidden: false,
            top_level_items: Vec::new(),
        }
    }

    pub fn add_top_level_item(&mut self, item: QTreeWidgetItem) {
        self.top_level_items.push(item);
    }

    pub fn clear(&mut self) {
        self.top_level_items.clear();
    }
}

/// Rolling bitrate graph model mirroring `VLCStatsView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCStatsView {
    samples: Vec<f64>,
    max_samples: usize,
}

impl Default for VLCStatsView {
    fn default() -> Self {
        Self::new(60)
    }
}

impl VLCStatsView {
    pub fn new(max_samples: usize) -> Self {
        Self {
            samples: Vec::new(),
            max_samples: max_samples.max(1),
        }
    }

    pub fn add_value(&mut self, value: f64) {
        if self.samples.len() == self.max_samples {
            self.samples.remove(0);
        }
        self.samples.push(value);
    }

    pub fn reset(&mut self) {
        self.samples.clear();
    }

    pub fn samples(&self) -> &[f64] {
        &self.samples
    }
}

/// Pure-Rust model of `class MetaPanel : public QWidget`
/// from `modules/gui/qt/dialogs/mediainfo/info_panels.hpp`.
#[derive(Debug, Clone)]
pub struct MetaPanel {
    p_input: SharedInputItem,
    p_intf: QtIntf,
    b_in_edit_mode: bool,

    pub title_text: QLineEdit,
    pub artist_text: QLineEdit,
    pub genre_text: QLineEdit,
    pub copyright_text: QLineEdit,
    pub collection_text: QLineEdit,
    pub seqnum_text: QLineEdit,
    pub seqtot_text: QLineEdit,

    pub description_text: QTextEdit,
    pub date_text: QLineEdit,
    pub language_text: QLineEdit,
    pub nowplaying_text: QLineEdit,
    pub publisher_text: QLineEdit,
    pub encodedby_text: QLineEdit,
    pub art_cover: CoverArtLabel,

    current_url: String,
    pub fingerprint_button: QPushButton,

    emitted_uris: Vec<String>,
    editing_signal_count: u64,
    fingerprint_requested_count: u64,
}

impl Default for MetaPanel {
    fn default() -> Self {
        Self::new(QtIntf::default())
    }
}

impl MetaPanel {
    /// Constructs a new `MetaPanel` (`MetaPanel::MetaPanel(QWidget *, qt_intf_t *)`).
    pub fn new(intf: QtIntf) -> Self {
        let mut date_text = QLineEdit::new();
        date_text.alignment = QtAlignment::Right;
        date_text.input_mask = Some(String::from("0000"));
        date_text.maximum_width = Some(140);

        let mut seqnum_text = QLineEdit::new();
        seqnum_text.alignment = QtAlignment::Right;
        seqnum_text.maximum_width = Some(64);

        let mut seqtot_text = QLineEdit::new();
        seqtot_text.alignment = QtAlignment::Right;
        seqtot_text.maximum_width = Some(64);

        let mut nowplaying_text = QLineEdit::new();
        nowplaying_text.read_only = true;

        let mut fingerprint_button = QPushButton::new(
            "&Fingerprint",
            "Find meta data using audio fingerprinting",
        );
        fingerprint_button.set_enabled(false);

        Self {
            p_input: SharedInputItem::null(),
            p_intf: intf,
            b_in_edit_mode: false,
            title_text: QLineEdit::new(),
            artist_text: QLineEdit::new(),
            genre_text: QLineEdit::new(),
            copyright_text: QLineEdit::new(),
            collection_text: QLineEdit::new(),
            seqnum_text,
            seqtot_text,
            description_text: QTextEdit::new(),
            date_text,
            language_text: QLineEdit::new(),
            nowplaying_text,
            publisher_text: QLineEdit::new(),
            encodedby_text: QLineEdit::new(),
            art_cover: CoverArtLabel::new(),
            current_url: String::new(),
            fingerprint_button,
            emitted_uris: Vec::new(),
            editing_signal_count: 0,
            fingerprint_requested_count: 0,
        }
    }

    /// Saves edited metadata back to the attached [`SharedInputItem`] (`MetaPanel::saveMeta`).
    pub fn save_meta(&mut self) -> bool {
        self.try_save_meta().is_ok()
    }

    /// Checked variant of [`Self::save_meta`] returning a [`VlcResult`].
    pub fn try_save_meta(&mut self) -> VlcResult<()> {
        if self.p_input.is_null() {
            return Err(VlcError::NoObj);
        }
        if !self.p_intf.allow_meta_write {
            return Err(VlcError::Generic(String::from("metadata writing disabled")));
        }

        let title = self.title_text.text().to_owned();
        let artist = self.artist_text.text().to_owned();
        let album = self.collection_text.text().to_owned();
        let genre = self.genre_text.text().to_owned();
        let track_num = self.seqnum_text.text().to_owned();
        let track_total = self.seqtot_text.text().to_owned();
        let date = self.date_text.text().to_owned();
        let language = self.language_text.text().to_owned();
        let copyright = self.copyright_text.text().to_owned();
        let publisher = self.publisher_text.text().to_owned();
        let encoded_by = self.encodedby_text.text().to_owned();
        let description = self.description_text.to_plain_text().to_owned();
        let art_url = self.current_url.clone();

        let wrote = self
            .p_input
            .with_item_mut(|item| {
                item.set_meta(VLC_META_TITLE, title);
                item.set_meta(VLC_META_ARTIST, artist);
                item.set_meta(VLC_META_ALBUM, album);
                item.set_meta(VLC_META_GENRE, genre);
                item.set_meta(VLC_META_TRACK_NUMBER, track_num);
                item.set_meta(VLC_META_TRACK_TOTAL, track_total);
                item.set_meta(VLC_META_DATE, date);
                item.set_meta(VLC_META_LANGUAGE, language);
                item.set_meta(VLC_META_COPYRIGHT, copyright);
                item.set_meta(VLC_META_PUBLISHER, publisher);
                item.set_meta(VLC_META_ENCODED_BY, encoded_by);
                item.set_meta(VLC_META_DESCRIPTION, description);
                if !art_url.is_empty() {
                    item.set_meta(VLC_META_ART_URL, art_url);
                }
            })
            .is_some();

        if !wrote {
            return Err(VlcError::NoObj);
        }

        self.b_in_edit_mode = false;
        let input_clone = self.p_input.clone();
        self.art_cover.set_item(&input_clone);
        Ok(())
    }

    /// Returns whether the panel currently has unsaved user edits (`MetaPanel::isInEditMode`).
    pub const fn is_in_edit_mode(&self) -> bool {
        self.b_in_edit_mode
    }

    /// Sets edit mode and emits the `editing` signal when entering edit mode (`MetaPanel::setEditMode`).
    pub fn set_edit_mode(&mut self, editing: bool) {
        self.b_in_edit_mode = editing;
        if editing {
            self.editing_signal_count = self.editing_signal_count.saturating_add(1);
        }
    }

    /// Internal slot invoked when any editable metadata field changes (`MetaPanel::enterEditMode`).
    fn enter_edit_mode(&mut self) {
        self.set_edit_mode(true);
    }

    /// User-edit helper for the title field that enters edit mode (`QLineEdit::textEdited`).
    pub fn edit_title(&mut self, text: impl Into<String>) {
        self.title_text.set_text(text);
        self.enter_edit_mode();
    }

    /// User-edit helper for the artist field that enters edit mode.
    pub fn edit_artist(&mut self, text: impl Into<String>) {
        self.artist_text.set_text(text);
        self.enter_edit_mode();
    }

    /// User-edit helper for the artwork URL that enters edit mode.
    pub fn select_art_url(&mut self, url: impl Into<String>) {
        self.current_url = url.into();
        self.enter_edit_mode();
    }

    /// Slot `update(const SharedInputItem &)`: refreshes widgets unless in edit mode.
    pub fn update(&mut self, item: &SharedInputItem) {
        if item.is_null() {
            self.clear();
            return;
        }

        if self.b_in_edit_mode {
            return;
        }

        self.p_input = item.clone();
        let snapshot = item.with_item(|it| {
            (
                it.title_fb_name().to_owned(),
                it.uri.clone(),
                it.get_meta(VLC_META_ARTIST).unwrap_or("").to_owned(),
                it.get_meta(VLC_META_GENRE).unwrap_or("").to_owned(),
                it.get_meta(VLC_META_COPYRIGHT).unwrap_or("").to_owned(),
                it.get_meta(VLC_META_ALBUM).unwrap_or("").to_owned(),
                it.get_meta(VLC_META_DESCRIPTION).unwrap_or("").to_owned(),
                it.get_meta(VLC_META_LANGUAGE).unwrap_or("").to_owned(),
                it.get_meta(VLC_META_PUBLISHER).unwrap_or("").to_owned(),
                it.get_meta(VLC_META_ENCODED_BY).unwrap_or("").to_owned(),
                it.get_meta(VLC_META_DATE).unwrap_or("").to_owned(),
                it.get_meta(VLC_META_TRACK_NUMBER).unwrap_or("").to_owned(),
                it.get_meta(VLC_META_TRACK_TOTAL).unwrap_or("").to_owned(),
                it.now_playing_fb().to_owned(),
                it.get_meta(VLC_META_ART_URL).unwrap_or("").to_owned(),
            )
        });

        let Some((
            title,
            uri,
            artist,
            genre,
            copyright,
            album,
            description,
            language,
            publisher,
            encoded_by,
            date,
            seqnum,
            seqtot,
            now_playing,
            art_url,
        )) = snapshot
        else {
            self.clear();
            return;
        };

        self.title_text.set_text(title);
        if !uri.is_empty() {
            self.emitted_uris.push(uri.clone());
        }
        self.fingerprint_button
            .set_enabled(self.p_intf.is_chromaprint_supported(&uri));

        self.artist_text.set_text(artist);
        self.genre_text.set_text(genre);
        self.copyright_text.set_text(copyright);
        self.collection_text.set_text(album);
        self.description_text.set_text(description);
        self.language_text.set_text(language);
        self.publisher_text.set_text(publisher);
        self.encodedby_text.set_text(encoded_by);
        self.date_text.set_text(date);
        self.seqnum_text.set_text(seqnum);
        self.seqtot_text.set_text(seqtot);
        if !now_playing.is_empty() {
            self.nowplaying_text.set_text(now_playing);
        }

        self.art_cover.set_item(item);
        self.current_url = art_url;
    }

    /// Slot `clear()`: resets all metadata widgets and exits edit mode.
    pub fn clear(&mut self) {
        self.p_input = SharedInputItem::null();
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
        self.fingerprint_button.set_enabled(false);

        self.set_edit_mode(false);
        self.emitted_uris.push(String::new());
    }

    /// Slot `fingerprint()`: triggers audio fingerprint lookup when enabled and attached.
    pub fn fingerprint(&mut self) -> bool {
        if self.p_input.is_null() || !self.fingerprint_button.is_enabled() {
            return false;
        }
        self.fingerprint_requested_count = self.fingerprint_requested_count.saturating_add(1);
        true
    }

    /// Slot `fingerprintUpdate(const SharedInputItem &)`: applies fingerprinted metadata and marks edited.
    pub fn fingerprint_update(&mut self, item: &SharedInputItem) {
        self.update(item);
        self.set_edit_mode(true);
    }

    pub fn current_url(&self) -> &str {
        &self.current_url
    }

    pub fn emitted_uris(&self) -> &[String] {
        &self.emitted_uris
    }

    pub const fn editing_signal_count(&self) -> u64 {
        self.editing_signal_count
    }

    pub const fn fingerprint_requested_count(&self) -> u64 {
        self.fingerprint_requested_count
    }
}

/// Pure-Rust model of `class ExtraMetaPanel : public QWidget`
/// from `modules/gui/qt/dialogs/mediainfo/info_panels.hpp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraMetaPanel {
    extra_meta: QTableWidget,
    visible: bool,
    width: u32,
    height: u32,
    resize_rows_count: u64,
}

impl Default for ExtraMetaPanel {
    fn default() -> Self {
        Self::new()
    }
}

impl ExtraMetaPanel {
    /// Constructs a new `ExtraMetaPanel` (`ExtraMetaPanel::ExtraMetaPanel(QWidget *)`).
    pub fn new() -> Self {
        let mut extra_meta = QTableWidget::new(2);
        extra_meta.alternating_row_colors = true;
        extra_meta.horizontal_headers = vec![String::from("Property"), String::from("Value")];
        Self {
            extra_meta,
            visible: false,
            width: 0,
            height: 0,
            resize_rows_count: 0,
        }
    }

    /// Protected override `showEvent(QShowEvent *)`.
    pub fn show_event(&mut self) {
        self.visible = true;
        self.resize_rows_count = self.resize_rows_count.saturating_add(1);
    }

    /// Protected override `resizeEvent(QResizeEvent *)`.
    pub fn resize_event(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;
        self.resize_rows_count = self.resize_rows_count.saturating_add(1);
    }

    fn add_row(&mut self, key: &str, value: &str) {
        let mut key_item = QTableWidgetItem::new(key);
        key_item.alignment = QtAlignment::Right;
        key_item.selectable = false;
        let val_item = QTableWidgetItem::new(value);
        self.extra_meta.push_row(vec![key_item, val_item]);
    }

    /// Slot `update(input_item_t *)`: populates DiscNumber, URL, and extra metadata rows.
    pub fn update(&mut self, item: Option<&InputItem>) {
        self.extra_meta.set_row_count(0);
        let Some(item) = item else {
            return;
        };

        if let Some(disc) = item.get_meta(VLC_META_DISC_NUMBER) {
            self.add_row(VLC_META_DISC_NUMBER, disc);
        }
        if let Some(url) = item.get_meta(VLC_META_URL) {
            self.add_row(VLC_META_URL, url);
        }
        for (k, v) in &item.extra_meta {
            self.add_row(k, v);
        }
    }

    /// Slot `clear()`: clears all rows from the extra metadata table.
    pub fn clear(&mut self) {
        self.extra_meta.clear();
    }

    pub const fn table(&self) -> &QTableWidget {
        &self.extra_meta
    }

    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    pub const fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub const fn resize_rows_count(&self) -> u64 {
        self.resize_rows_count
    }
}

/// Pure-Rust model of `class InputStatsPanel : public QWidget`
/// from `modules/gui/qt/dialogs/mediainfo/info_panels.hpp`.
#[derive(Debug, Clone, PartialEq)]
pub struct InputStatsPanel {
    visible: bool,
    stats_tree: QTreeWidget,
    stats_view: VLCStatsView,
}

impl Default for InputStatsPanel {
    fn default() -> Self {
        Self::new()
    }
}

impl InputStatsPanel {
    const AUDIO_CAT_IDX: usize = 0;
    const VIDEO_CAT_IDX: usize = 1;
    const INPUT_CAT_IDX: usize = 2;

    const INPUT_READ_MEDIA_IDX: usize = 0;
    const INPUT_BITRATE_IDX: usize = 1;
    const INPUT_DEMUXED_IDX: usize = 2;
    const INPUT_STREAM_BITRATE_IDX: usize = 3;
    const INPUT_CORRUPTED_IDX: usize = 4;
    const INPUT_DISCONTINUITY_IDX: usize = 5;

    const VIDEO_DECODED_IDX: usize = 0;
    const VIDEO_DISPLAYED_IDX: usize = 1;
    const VIDEO_LATE_IDX: usize = 2;
    const VIDEO_LOST_IDX: usize = 3;
    const VIDEO_FPS_IDX: usize = 4;

    const AUDIO_DECODED_IDX: usize = 0;
    const AUDIO_PLAYED_IDX: usize = 1;
    const AUDIO_LOST_IDX: usize = 2;

    fn create_tree_item(text: &str, value: &str, unit: &str) -> QTreeWidgetItem {
        let mut item = QTreeWidgetItem::new(vec![
            text.to_owned(),
            value.to_owned(),
            unit.to_owned(),
        ]);
        item.alignment_col1 = QtAlignment::Right;
        item
    }

    /// Constructs a new `InputStatsPanel` (`InputStatsPanel::InputStatsPanel(QWidget *)`).
    pub fn new() -> Self {
        let mut stats_tree = QTreeWidget::new(3);
        stats_tree.header_hidden = true;

        let mut audio = Self::create_tree_item("Audio", "", "");
        audio.expanded = true;
        audio.add_child(Self::create_tree_item("Decoded", "0", "blocks"));
        audio.add_child(Self::create_tree_item("Played", "0", "buffers"));
        audio.add_child(Self::create_tree_item("Lost", "0", "buffers"));

        let mut video = Self::create_tree_item("Video", "", "");
        video.expanded = true;
        video.add_child(Self::create_tree_item("Decoded", "0", "blocks"));
        video.add_child(Self::create_tree_item("Displayed", "0", "frames"));
        video.add_child(Self::create_tree_item("Late", "0", "frames"));
        video.add_child(Self::create_tree_item("Lost", "0", "frames"));
        video.add_child(Self::create_tree_item("Frame rate", "0", "fps"));

        let mut input = Self::create_tree_item("Input/Read", "", "");
        input.expanded = true;
        input.add_child(Self::create_tree_item("Media data size", "0", "KiB"));
        let mut bitrate_item = Self::create_tree_item("Input bitrate", "0", "kb/s");
        bitrate_item.add_child(QTreeWidgetItem::new(vec![
            String::from("Last 60 seconds / Overall"),
        ]));
        input.add_child(bitrate_item);
        input.add_child(Self::create_tree_item("Demuxed data size", "0", "KiB"));
        input.add_child(Self::create_tree_item("Content bitrate", "0", "kb/s"));
        input.add_child(Self::create_tree_item("Discarded (corrupted)", "0", ""));
        input.add_child(Self::create_tree_item("Dropped (discontinued)", "0", ""));

        stats_tree.add_top_level_item(audio);
        stats_tree.add_top_level_item(video);
        stats_tree.add_top_level_item(input);

        Self {
            visible: true,
            stats_tree,
            stats_view: VLCStatsView::default(),
        }
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Protected override `hideEvent(QHideEvent *)`: resets graph samples and marks hidden.
    pub fn hide_event(&mut self) {
        self.stats_view.reset();
        self.visible = false;
    }

    /// Slot `update(const input_stats_t &stats)`: refreshes stat counters when visible.
    pub fn update(&mut self, stats: &InputStats) {
        if !self.visible {
            return;
        }

        let input_bitrate_kbps = (stats.f_input_bitrate as f64) * 8000.0;
        let stream_bitrate_kbps = (stats.f_demux_bitrate as f64) * 8000.0;

        {
            let input_cat = &mut self.stats_tree.top_level_items[Self::INPUT_CAT_IDX];
            input_cat.children[Self::INPUT_READ_MEDIA_IDX]
                .set_text(1, (stats.i_read_bytes / 1024).to_string());
            input_cat.children[Self::INPUT_BITRATE_IDX]
                .set_text(1, format!("{input_bitrate_kbps:.0}"));
            input_cat.children[Self::INPUT_DEMUXED_IDX]
                .set_text(1, (stats.i_demux_read_bytes / 1024).to_string());
            input_cat.children[Self::INPUT_STREAM_BITRATE_IDX]
                .set_text(1, format!("{stream_bitrate_kbps:.0}"));
            input_cat.children[Self::INPUT_CORRUPTED_IDX]
                .set_text(1, stats.i_demux_corrupted.to_string());
            input_cat.children[Self::INPUT_DISCONTINUITY_IDX]
                .set_text(1, stats.i_demux_discontinuity.to_string());
        }

        self.stats_view.add_value(input_bitrate_kbps);

        {
            let video_cat = &mut self.stats_tree.top_level_items[Self::VIDEO_CAT_IDX];
            video_cat.children[Self::VIDEO_DECODED_IDX]
                .set_text(1, stats.i_decoded_video.to_string());
            video_cat.children[Self::VIDEO_DISPLAYED_IDX]
                .set_text(1, stats.i_displayed_pictures.to_string());
            video_cat.children[Self::VIDEO_LATE_IDX]
                .set_text(1, stats.i_late_pictures.to_string());
            video_cat.children[Self::VIDEO_LOST_IDX]
                .set_text(1, stats.i_lost_pictures.to_string());
            video_cat.children[Self::VIDEO_FPS_IDX]
                .set_text(1, format!("{:.2}", stats.f_displayed_fps));
        }

        {
            let audio_cat = &mut self.stats_tree.top_level_items[Self::AUDIO_CAT_IDX];
            audio_cat.children[Self::AUDIO_DECODED_IDX]
                .set_text(1, stats.i_decoded_audio.to_string());
            audio_cat.children[Self::AUDIO_PLAYED_IDX]
                .set_text(1, stats.i_played_abuffers.to_string());
            audio_cat.children[Self::AUDIO_LOST_IDX]
                .set_text(1, stats.i_lost_abuffers.to_string());
        }
    }

    /// Slot `clear()`: resets all counters to `"0"` and clears bitrate history.
    pub fn clear(&mut self) {
        for cat in &mut self.stats_tree.top_level_items {
            for child in &mut cat.children {
                child.set_text(1, "0");
            }
        }
        self.stats_view.reset();
    }

    pub const fn stats_tree(&self) -> &QTreeWidget {
        &self.stats_tree
    }

    pub const fn stats_view(&self) -> &VLCStatsView {
        &self.stats_view
    }

    pub fn read_media_stat(&self) -> &QTreeWidgetItem {
        &self.stats_tree.top_level_items[Self::INPUT_CAT_IDX].children[Self::INPUT_READ_MEDIA_IDX]
    }

    pub fn input_bitrate_stat(&self) -> &QTreeWidgetItem {
        &self.stats_tree.top_level_items[Self::INPUT_CAT_IDX].children[Self::INPUT_BITRATE_IDX]
    }

    pub fn vdecoded_stat(&self) -> &QTreeWidgetItem {
        &self.stats_tree.top_level_items[Self::VIDEO_CAT_IDX].children[Self::VIDEO_DECODED_IDX]
    }

    pub fn adecoded_stat(&self) -> &QTreeWidgetItem {
        &self.stats_tree.top_level_items[Self::AUDIO_CAT_IDX].children[Self::AUDIO_DECODED_IDX]
    }
}

/// Pure-Rust model of `class InfoPanel : public QWidget`
/// from `modules/gui/qt/dialogs/mediainfo/info_panels.hpp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InfoPanel {
    info_tree: QTreeWidget,
}

impl Default for InfoPanel {
    fn default() -> Self {
        Self::new()
    }
}

impl InfoPanel {
    /// Constructs a new `InfoPanel` (`InfoPanel::InfoPanel(QWidget *)`).
    pub fn new() -> Self {
        let mut info_tree = QTreeWidget::new(1);
        info_tree.header_hidden = true;
        Self { info_tree }
    }

    /// Slot `update(input_item_t *)`: populates stream and codec categories from `item`.
    pub fn update(&mut self, item: Option<&InputItem>) {
        let Some(item) = item else {
            self.clear();
            return;
        };

        self.info_tree.clear();
        for cat in &item.categories {
            if cat.is_hidden() {
                continue;
            }
            let mut top = QTreeWidgetItem::new(vec![cat.name.clone()]);
            top.expanded = true;
            for info in &cat.infos {
                let child = QTreeWidgetItem::new(vec![format!("{}: {}", info.name, info.value)]);
                top.add_child(child);
            }
            self.info_tree.add_top_level_item(top);
        }
    }

    /// Slot `clear()`: clears the codec/stream information tree.
    pub fn clear(&mut self) {
        self.info_tree.clear();
    }

    pub const fn info_tree(&self) -> &QTreeWidget {
        &self.info_tree
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meta_panel_update_edit_mode_and_save_meta_roundtrip() {
        let mut item = InputItem::new("file:///media/song.flac", "Fallback");
        item.set_meta(VLC_META_TITLE, "Original Title");
        item.set_meta(VLC_META_ARTIST, "Original Artist");
        item.set_meta(VLC_META_ART_URL, "file:///media/cover.jpg");
        let shared = SharedInputItem::new(item);

        let mut panel = MetaPanel::new(QtIntf::default());
        assert!(VLC_QT_INFO_PANELS_HPP_);
        assert!(!panel.is_in_edit_mode());

        panel.update(&shared);
        assert_eq!(panel.title_text.text(), "Original Title");
        assert_eq!(panel.artist_text.text(), "Original Artist");
        assert!(panel.fingerprint_button.is_enabled());
        assert_eq!(panel.current_url(), "file:///media/cover.jpg");
        assert_eq!(panel.emitted_uris(), &["file:///media/song.flac"]);

        panel.edit_title("Edited Title");
        assert!(panel.is_in_edit_mode());
        assert_eq!(panel.editing_signal_count(), 1);

        // External update while editing must not overwrite user edits.
        let other = SharedInputItem::new(InputItem::new("file:///other.mp3", "Other"));
        panel.update(&other);
        assert_eq!(panel.title_text.text(), "Edited Title");

        assert!(panel.save_meta());
        assert!(!panel.is_in_edit_mode());
        let saved_title = shared
            .with_item(|it| it.get_meta(VLC_META_TITLE).unwrap_or("").to_owned())
            .unwrap();
        assert_eq!(saved_title, "Edited Title");
    }

    #[test]
    fn meta_panel_clear_and_null_save_behavior() {
        let mut panel = MetaPanel::new(QtIntf::default());
        assert!(!panel.save_meta());
        assert!(matches!(panel.try_save_meta(), Err(VlcError::NoObj)));

        let shared = SharedInputItem::new(InputItem::new("rtsp://example.com/stream", "Live"));
        panel.update(&shared);
        assert!(!panel.fingerprint_button.is_enabled());
        assert!(!panel.fingerprint());

        panel.clear();
        assert_eq!(panel.title_text.text(), "");
        assert!(!panel.is_in_edit_mode());
        assert_eq!(panel.emitted_uris().last().map(String::as_str), Some(""));
    }

    #[test]
    fn extra_meta_panel_and_info_panel_filter_and_populate() {
        let mut item = InputItem::new("file:///movie.mkv", "Movie");
        item.set_meta(VLC_META_DISC_NUMBER, "1");
        item.set_meta(VLC_META_URL, "https://videolan.org");
        item.set_extra_meta("Encoder", "x265");

        let mut visible_cat = InfoCategory::new("Stream 0");
        visible_cat.add_info("Codec", "HEVC");
        visible_cat.add_info("Resolution", "1920x1080");
        let mut hidden_cat = InfoCategory::new("Hidden");
        hidden_cat.hidden = true;
        hidden_cat.add_info("Secret", "Ignored");
        item.categories = vec![visible_cat, hidden_cat];

        let mut extra_panel = ExtraMetaPanel::new();
        extra_panel.show_event();
        extra_panel.resize_event(640, 480);
        assert!(extra_panel.is_visible());
        assert_eq!(extra_panel.resize_rows_count(), 2);

        extra_panel.update(Some(&item));
        assert_eq!(extra_panel.table().row_count(), 3);
        assert_eq!(extra_panel.table().rows[0][0].text, VLC_META_DISC_NUMBER);
        assert_eq!(extra_panel.table().rows[2][1].text, "x265");

        let mut info_panel = InfoPanel::new();
        info_panel.update(Some(&item));
        assert_eq!(info_panel.info_tree().top_level_items.len(), 1);
        assert_eq!(
            info_panel.info_tree().top_level_items[0].children[0].text(0),
            "Codec: HEVC"
        );

        info_panel.clear();
        assert!(info_panel.info_tree().top_level_items.is_empty());
    }

    #[test]
    fn input_stats_panel_updates_only_when_visible_and_resets_on_hide() {
        let mut stats_panel = InputStatsPanel::new();
        let stats = InputStats {
            i_read_bytes: 2048 * 1024,
            f_input_bitrate: 0.5,
            i_demux_read_bytes: 1024 * 1024,
            f_demux_bitrate: 0.25,
            i_demux_corrupted: 1,
            i_demux_discontinuity: 2,
            i_decoded_video: 120,
            i_displayed_pictures: 118,
            i_late_pictures: 1,
            i_lost_pictures: 2,
            f_displayed_fps: 23.98,
            i_decoded_audio: 240,
            i_played_abuffers: 239,
            i_lost_abuffers: 1,
        };

        stats_panel.update(&stats);
        assert_eq!(stats_panel.read_media_stat().text(1), "2048");
        assert_eq!(stats_panel.input_bitrate_stat().text(1), "4000");
        assert_eq!(stats_panel.vdecoded_stat().text(1), "120");
        assert_eq!(stats_panel.adecoded_stat().text(1), "240");
        assert_eq!(stats_panel.stats_view().samples(), &[4000.0]);

        stats_panel.hide_event();
        assert!(!stats_panel.is_visible());
        assert!(stats_panel.stats_view().samples().is_empty());

        // Hidden panel ignores updates.
        stats_panel.update(&stats);
        assert!(stats_panel.stats_view().samples().is_empty());

        stats_panel.clear();
        assert_eq!(stats_panel.read_media_stat().text(1), "0");
    }
}
