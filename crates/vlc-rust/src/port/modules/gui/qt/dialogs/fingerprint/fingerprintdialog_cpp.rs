//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/fingerprint/fingerprintdialog.cpp`.
//!
//! Copyright (C) 2012 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::collections::VecDeque;
use std::fmt;

use crate::prelude::*;

/// Dialog window title defined in `fingerprintdialog.ui`.
pub const DIALOG_WINDOW_TITLE: &str = "Audio Fingerprinting";

/// Wait-page status text defined in `fingerprintdialog.ui`.
pub const WAIT_STATUS_TEXT: &str = "Fingerprinting track...";

/// Error-page status text defined in `fingerprintdialog.ui`.
pub const ERROR_STATUS_TEXT: &str = "No fingerprint has been found";

/// Results-page header text defined in `fingerprintdialog.ui`.
pub const RESULTS_HEADER_TEXT: &str = "Select a matching identity";

/// Button text on the error page (`ui->buttonBox`, `RejectRole`).
pub const BUTTON_CLOSE_LABEL: &str = "&Close";

/// Accept button text on the results page (`ui->buttonsBox`, `AcceptRole`).
pub const BUTTON_APPLY_IDENTITY_LABEL: &str = "&Apply this identity to the file";

/// Reject button text on the results page (`ui->buttonsBox`, `RejectRole`).
pub const BUTTON_DISCARD_IDENTITIES_LABEL: &str = "&Discard all identities";

/// Base URL used to build clickable MusicBrainz recording links in result items.
pub const MUSICBRAINZ_RECORDING_URL_PREFIX: &str = "https://mb.videolan.org/recording/";

/// Extra metadata key carrying the MusicBrainz recording UUID (`vlc_meta_GetExtra`).
pub const META_EXTRA_MUSICBRAINZ_ID: &str = "musicbrainz-id";

/// Canonical metadata key for track title (`vlc_meta_Title`).
pub const META_KEY_TITLE: &str = "title";

/// Canonical metadata key for track artist (`vlc_meta_Artist`).
pub const META_KEY_ARTIST: &str = "artist";

/// Active page in `ui->stackedWidget`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DialogPage {
    /// Initial progress page while Chromaprint computes and queries the fingerprint.
    #[default]
    Wait,
    /// Results page listing candidate MusicBrainz identities.
    Results,
    /// Error page shown when no request result or zero candidate identities are returned.
    Error,
}

/// Logical button box identifier matching `fingerprintdialog.ui`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ButtonBoxId {
    /// `ui->buttonBox` located on the `error` page.
    ErrorButtonBox,
    /// `ui->buttonsBox` located on the `results` page.
    ResultsButtonsBox,
}

/// Equivalent of `QDialogButtonBox::ButtonRole` used in `FingerprintDialog`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ButtonRole {
    /// `QDialogButtonBox::AcceptRole`
    AcceptRole,
    /// `QDialogButtonBox::RejectRole`
    RejectRole,
}

/// Button entry registered in one of the dialog's button boxes.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DialogButton {
    pub box_id: ButtonBoxId,
    pub label: String,
    pub role: ButtonRole,
}

/// Final disposition of the dialog after closing.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DialogOutcome {
    /// User accepted and applied a candidate identity.
    Accepted,
    /// User closed the dialog or discarded all identities.
    Rejected,
}

/// Pure-Rust representation of `input_item_t` / `SharedInputItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FingerprintInputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl FingerprintInputItem {
    /// Creates a new input item with default `VLC_TICK_INVALID` duration.
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }

    /// Sets the track duration (`vlc_tick_t`).
    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }

    /// Sets initial metadata.
    pub fn with_meta(mut self, meta: VlcMeta) -> Self {
        self.meta = meta;
        self
    }
}

/// Results payload inside `fingerprint_request_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FingerprintResults {
    /// Encoded Chromaprint fingerprint string (`psz_fingerprint`), if computed.
    pub fingerprint: Option<String>,
    /// Candidate metadata records (`metas_array`).
    pub metas: Vec<VlcMeta>,
}

/// Pure-Rust equivalent of `fingerprint_request_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FingerprintRequest {
    /// Target media item (`p_item`).
    pub item: FingerprintInputItem,
    /// Track length hint in seconds (`i_duration`), `0` if unknown.
    pub duration_sec: u32,
    /// Fingerprint lookup results (`results`).
    pub results: FingerprintResults,
}

impl FingerprintRequest {
    /// Mirrors `fingerprint_request_New(p_item)` and `Chromaprint::enqueue` duration hint logic.
    pub fn for_item(item: FingerprintInputItem) -> Self {
        let duration_sec = if item.duration > VLC_TICK_INVALID {
            let secs = sec_from_vlc_tick(item.duration);
            if secs > 0 {
                u32::try_from(secs).unwrap_or(u32::MAX)
            } else {
                0
            }
        } else {
            0
        };

        Self {
            item,
            duration_sec,
            results: FingerprintResults::default(),
        }
    }
}

/// Rendered item inside `ui->recordsList` (`QListWidgetItem` + `QLabel`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FingerprintRecordItem {
    /// Value from `vlc_meta_GetExtra(p_meta, "musicbrainz-id")`.
    pub musicbrainz_id: String,
    /// Clickable MusicBrainz URL `https://mb.videolan.org/recording/<id>`.
    pub recording_url: String,
    /// Track title (`vlc_meta_Title`).
    pub title: String,
    /// Track artist (`vlc_meta_Artist`).
    pub artist: String,
    /// Rich HTML label text matching `FingerprintDialog::handleResults`.
    pub label_html: String,
    /// Mirrors `label->setOpenExternalLinks(true)`.
    pub open_external_links: bool,
    /// Underlying metadata record from `results.metas`.
    pub meta: VlcMeta,
}

impl FingerprintRecordItem {
    /// Builds a record row from a `VlcMeta` entry using the exact Qt label HTML format.
    pub fn from_meta(meta: &VlcMeta) -> Self {
        let musicbrainz_id = meta_get_musicbrainz_id(meta).unwrap_or("").to_owned();
        let title = meta_get_title(meta).unwrap_or("").to_owned();
        let artist = meta_get_artist(meta).unwrap_or("").to_owned();
        let recording_url = format_musicbrainz_recording_url(&musicbrainz_id);
        let label_html = format_record_label_html(&recording_url, &title, &artist);

        Self {
            musicbrainz_id,
            recording_url,
            title,
            artist,
            label_html,
            open_external_links: true,
            meta: meta.clone(),
        }
    }
}

/// Abstraction over the `Chromaprint` helper consumed by `FingerprintDialog`.
pub trait FingerprinterBackend {
    /// Enqueues a fingerprint request (`Chromaprint::enqueue`).
    fn enqueue(&mut self, request: FingerprintRequest) -> VlcResult<()>;

    /// Fetches the next completed request (`Chromaprint::fetchResults`).
    fn fetch_results(&mut self) -> Option<FingerprintRequest>;

    /// Applies the candidate metadata at `index` to `request.item` (`Chromaprint::apply`).
    fn apply(&mut self, request: &mut FingerprintRequest, index: usize) -> VlcResult<()>;
}

/// Pure-Rust in-memory `Chromaprint` backend for deterministic dialog operation and testing.
#[derive(Debug, Default)]
pub struct ChromaprintController {
    available: bool,
    pending: VecDeque<FingerprintRequest>,
    completed: VecDeque<FingerprintRequest>,
    applied_indices: Vec<usize>,
}

impl ChromaprintController {
    /// Creates an active controller.
    pub fn new() -> Self {
        Self {
            available: true,
            pending: VecDeque::new(),
            completed: VecDeque::new(),
            applied_indices: Vec::new(),
        }
    }

    /// Creates a controller simulating an unavailable fingerprinter module.
    pub fn unavailable() -> Self {
        Self {
            available: false,
            pending: VecDeque::new(),
            completed: VecDeque::new(),
            applied_indices: Vec::new(),
        }
    }

    /// Returns whether the fingerprinter backend is available.
    pub fn is_available(&self) -> bool {
        self.available
    }

    /// Returns the number of enqueued requests waiting for completion.
    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    /// Pops the oldest pending request so a caller or test can attach results and complete it.
    pub fn pop_pending(&mut self) -> Option<FingerprintRequest> {
        self.pending.pop_front()
    }

    /// Pushes a completed request (or `None` via `push_empty_completion`) into the results queue.
    pub fn push_completed(&mut self, request: FingerprintRequest) {
        self.completed.push_back(request);
    }

    /// Returns all indices passed to `apply` in call order.
    pub fn applied_indices(&self) -> &[usize] {
        &self.applied_indices
    }
}

impl FingerprinterBackend for ChromaprintController {
    fn enqueue(&mut self, request: FingerprintRequest) -> VlcResult<()> {
        if !self.available {
            return Err(VlcError::NoObj);
        }
        self.pending.push_back(request);
        Ok(())
    }

    fn fetch_results(&mut self) -> Option<FingerprintRequest> {
        self.completed.pop_front()
    }

    fn apply(&mut self, request: &mut FingerprintRequest, index: usize) -> VlcResult<()> {
        let selected = request
            .results
            .metas
            .get(index)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid result index {index}")))?;

        for (key, value) in &selected.fields {
            request.item.meta.set(key.clone(), value.clone());
        }
        self.applied_indices.push(index);
        Ok(())
    }
}

/// Callback type emitted when `applyIdentity` applies metadata (`metaApplied`).
pub type MetaAppliedCallback = Box<dyn FnMut(&FingerprintInputItem)>;

/// Pure-Rust port of `FingerprintDialog` from `fingerprintdialog.cpp`.
pub struct FingerprintDialog<B: FingerprinterBackend = ChromaprintController> {
    current_page: DialogPage,
    is_open: bool,
    outcome: Option<DialogOutcome>,
    buttons: Vec<DialogButton>,
    records_list: Vec<FingerprintRecordItem>,
    current_row: Option<usize>,
    backend: Option<B>,
    request: Option<FingerprintRequest>,
    enqueue_error: Option<VlcError>,
    applied_items: Vec<FingerprintInputItem>,
    meta_applied_cb: Option<MetaAppliedCallback>,
}

impl<B: FingerprinterBackend + fmt::Debug> fmt::Debug for FingerprintDialog<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FingerprintDialog")
            .field("current_page", &self.current_page)
            .field("is_open", &self.is_open)
            .field("outcome", &self.outcome)
            .field("buttons", &self.buttons)
            .field("records_list", &self.records_list)
            .field("current_row", &self.current_row)
            .field("backend", &self.backend)
            .field("request", &self.request)
            .field("enqueue_error", &self.enqueue_error)
            .field("applied_items", &self.applied_items)
            .field("has_meta_applied_cb", &self.meta_applied_cb.is_some())
            .finish()
    }
}

impl<B: FingerprinterBackend> FingerprintDialog<B> {
    /// Mirrors `FingerprintDialog::FingerprintDialog(parent, p_intf, p_item)`:
    /// sets the initial page to `Wait`, configures the 3 dialog buttons,
    /// and enqueues `item` onto `backend` if present.
    pub fn new(item: FingerprintInputItem, backend: Option<B>) -> Self {
        let buttons = vec![
            DialogButton {
                box_id: ButtonBoxId::ErrorButtonBox,
                label: BUTTON_CLOSE_LABEL.to_owned(),
                role: ButtonRole::RejectRole,
            },
            DialogButton {
                box_id: ButtonBoxId::ResultsButtonsBox,
                label: BUTTON_APPLY_IDENTITY_LABEL.to_owned(),
                role: ButtonRole::AcceptRole,
            },
            DialogButton {
                box_id: ButtonBoxId::ResultsButtonsBox,
                label: BUTTON_DISCARD_IDENTITIES_LABEL.to_owned(),
                role: ButtonRole::RejectRole,
            },
        ];

        let mut dialog = Self {
            current_page: DialogPage::Wait,
            is_open: true,
            outcome: None,
            buttons,
            records_list: Vec::new(),
            current_row: None,
            backend,
            request: None,
            enqueue_error: None,
            applied_items: Vec::new(),
            meta_applied_cb: None,
        };

        if let Some(ref mut be) = dialog.backend {
            let req = FingerprintRequest::for_item(item);
            if let Err(err) = be.enqueue(req) {
                dialog.enqueue_error = Some(err);
            }
        }

        dialog
    }

    /// Registers a listener for the `metaApplied(const SharedInputItem&)` signal.
    pub fn set_on_meta_applied(&mut self, callback: MetaAppliedCallback) {
        self.meta_applied_cb = Some(callback);
    }

    /// Returns the currently visible `stackedWidget` page.
    pub fn current_page(&self) -> DialogPage {
        self.current_page
    }

    /// Returns whether the dialog is still open.
    pub fn is_open(&self) -> bool {
        self.is_open
    }

    /// Returns the final outcome once the dialog has closed.
    pub fn outcome(&self) -> Option<DialogOutcome> {
        self.outcome
    }

    /// Returns the registered buttons across `buttonBox` and `buttonsBox`.
    pub fn buttons(&self) -> &[DialogButton] {
        &self.buttons
    }

    /// Returns the populated candidate rows in `ui->recordsList`.
    pub fn records(&self) -> &[FingerprintRecordItem] {
        &self.records_list
    }

    /// Returns the currently selected row index in `ui->recordsList`.
    pub fn current_row(&self) -> Option<usize> {
        self.current_row
    }

    /// Updates the selected row in `ui->recordsList` if `row` is within bounds.
    pub fn set_current_row(&mut self, row: usize) -> bool {
        if row < self.records_list.len() {
            self.current_row = Some(row);
            true
        } else {
            false
        }
    }

    /// Returns any error encountered while enqueuing the initial request.
    pub fn enqueue_error(&self) -> Option<&VlcError> {
        self.enqueue_error.as_ref()
    }

    /// Provides mutable access to the underlying `Chromaprint` backend.
    pub fn backend_mut(&mut self) -> Option<&mut B> {
        self.backend.as_mut()
    }

    /// Provides shared access to the active `fingerprint_request_t`, if any.
    pub fn request(&self) -> Option<&FingerprintRequest> {
        self.request.as_ref()
    }

    /// Returns every item emitted via `metaApplied`.
    pub fn applied_items(&self) -> &[FingerprintInputItem] {
        &self.applied_items
    }

    /// Mirrors `FingerprintDialog::handleResults()`.
    ///
    /// Fetches the completed request from the backend, switches to `Error` when
    /// no request or zero metadata entries are returned, or switches to `Results`
    /// and populates `recordsList` with formatted MusicBrainz items, selecting row `0`.
    pub fn handle_results(&mut self) {
        self.records_list.clear();
        self.current_row = None;

        let fetched = self.backend.as_mut().and_then(|be| be.fetch_results());
        let Some(req) = fetched else {
            self.request = None;
            self.current_page = DialogPage::Error;
            return;
        };

        if req.results.metas.is_empty() {
            self.request = None;
            self.current_page = DialogPage::Error;
            return;
        }

        self.current_page = DialogPage::Results;
        for meta in &req.results.metas {
            self.records_list.push(FingerprintRecordItem::from_meta(meta));
        }
        self.request = Some(req);
        self.current_row = Some(0);
    }

    /// Mirrors `FingerprintDialog::applyIdentity()`.
    ///
    /// Requires a loaded `FingerprintRequest` (`Q_ASSERT(p_r)` in upstream C++),
    /// applies the currently selected record via the backend if valid, emits
    /// `metaApplied`, and closes the dialog.
    pub fn apply_identity(&mut self) -> VlcResult<()> {
        let req = self
            .request
            .as_mut()
            .ok_or_else(|| VlcError::InvalidArg("fingerprint request is not loaded".to_owned()))?;

        if let Some(row) = self.current_row {
            if row < req.results.metas.len() {
                if let Some(ref mut be) = self.backend {
                    be.apply(req, row)?;
                }
            }
        }

        let applied_item = req.item.clone();
        self.applied_items.push(applied_item.clone());
        if let Some(ref mut cb) = self.meta_applied_cb {
            cb(&applied_item);
        }

        self.close_with_outcome(DialogOutcome::Accepted);
        Ok(())
    }

    /// Dispatches a click on one of the configured dialog button boxes
    /// according to the signal-slot connections in `FingerprintDialog`'s constructor.
    pub fn trigger_button(&mut self, box_id: ButtonBoxId, role: ButtonRole) -> VlcResult<()> {
        let exists = self
            .buttons
            .iter()
            .any(|b| b.box_id == box_id && b.role == role);
        if !exists {
            return Err(VlcError::NotFound(format!(
                "no button configured for {box_id:?} with role {role:?}"
            )));
        }

        match (box_id, role) {
            (ButtonBoxId::ResultsButtonsBox, ButtonRole::AcceptRole) => self.apply_identity(),
            (ButtonBoxId::ErrorButtonBox, ButtonRole::RejectRole)
            | (ButtonBoxId::ResultsButtonsBox, ButtonRole::RejectRole) => {
                self.close();
                Ok(())
            }
            (ButtonBoxId::ErrorButtonBox, ButtonRole::AcceptRole) => {
                self.close_with_outcome(DialogOutcome::Accepted);
                Ok(())
            }
        }
    }

    /// Mirrors `QDialog::close()` connected to both `RejectRole` button boxes.
    pub fn close(&mut self) {
        self.close_with_outcome(DialogOutcome::Rejected);
    }

    fn close_with_outcome(&mut self, outcome: DialogOutcome) {
        self.is_open = false;
        if self.outcome.is_none() {
            self.outcome = Some(outcome);
        }
    }
}

/// Formats `https://mb.videolan.org/recording/<mb_id>`.
pub fn format_musicbrainz_recording_url(musicbrainz_id: &str) -> String {
    format!("{MUSICBRAINZ_RECORDING_URL_PREFIX}{musicbrainz_id}")
}

/// Formats the `QLabel` HTML string used for each item in `ui->recordsList`.
pub fn format_record_label_html(recording_url: &str, title: &str, artist: &str) -> String {
    format!(
        "<h3 style=\"margin: 0\"><a style=\"text-decoration:none\" href=\"{recording_url}\">{title}</a></h3><span style=\"padding-left:20px\">{artist}</span>"
    )
}

/// Reads the MusicBrainz ID extra metadata key from `VlcMeta`.
pub fn meta_get_musicbrainz_id(meta: &VlcMeta) -> Option<&str> {
    meta.get(META_EXTRA_MUSICBRAINZ_ID)
}

/// Reads the track title from `VlcMeta`, checking lowercase `"title"` then `"Title"`.
pub fn meta_get_title(meta: &VlcMeta) -> Option<&str> {
    meta.get(META_KEY_TITLE).or_else(|| meta.get("Title"))
}

/// Reads the track artist from `VlcMeta`, checking lowercase `"artist"` then `"Artist"`.
pub fn meta_get_artist(meta: &VlcMeta) -> Option<&str> {
    meta.get(META_KEY_ARTIST).or_else(|| meta.get("Artist"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_candidate_meta(mb_id: &str, title: &str, artist: &str) -> VlcMeta {
        let mut meta = VlcMeta::new();
        meta.set(META_EXTRA_MUSICBRAINZ_ID, mb_id);
        meta.set(META_KEY_TITLE, title);
        meta.set(META_KEY_ARTIST, artist);
        meta
    }

    #[test]
    fn constructor_sets_wait_page_buttons_and_enqueues_duration() {
        let item = FingerprintInputItem::new("file:///music/track.flac", "track.flac")
            .with_duration(vlc_tick_from_sec(215));
        let dialog = FingerprintDialog::new(item, Some(ChromaprintController::new()));

        assert_eq!(dialog.current_page(), DialogPage::Wait);
        assert!(dialog.is_open());
        assert_eq!(dialog.buttons().len(), 3);
        assert_eq!(dialog.buttons()[0].label, BUTTON_CLOSE_LABEL);
        assert_eq!(dialog.buttons()[1].label, BUTTON_APPLY_IDENTITY_LABEL);
        assert_eq!(dialog.buttons()[2].label, BUTTON_DISCARD_IDENTITIES_LABEL);
        assert!(dialog.enqueue_error().is_none());

        let mut controller = ChromaprintController::new();
        let req = FingerprintRequest::for_item(
            FingerprintInputItem::new("file:///music/track.flac", "track.flac")
                .with_duration(vlc_tick_from_sec(215)),
        );
        assert_eq!(req.duration_sec, 215);
        controller.enqueue(req).unwrap();
        assert_eq!(controller.pending_count(), 1);
    }

    #[test]
    fn handle_results_transitions_to_error_on_none_or_empty_metas() {
        let item = FingerprintInputItem::new("file:///music/unknown.mp3", "unknown.mp3");
        let mut dialog = FingerprintDialog::new(item, Some(ChromaprintController::new()));

        // No completed request available -> Error page
        dialog.handle_results();
        assert_eq!(dialog.current_page(), DialogPage::Error);
        assert!(dialog.request().is_none());
        assert!(dialog.records().is_empty());

        // Completed request with empty metas -> Error page and request dropped
        let empty_req = {
            let be = dialog.backend_mut().unwrap();
            be.pop_pending().unwrap()
        };
        dialog.backend_mut().unwrap().push_completed(empty_req);
        dialog.handle_results();
        assert_eq!(dialog.current_page(), DialogPage::Error);
        assert!(dialog.request().is_none());

        // Clicking "&Close" on error page closes dialog with Rejected outcome
        dialog
            .trigger_button(ButtonBoxId::ErrorButtonBox, ButtonRole::RejectRole)
            .unwrap();
        assert!(!dialog.is_open());
        assert_eq!(dialog.outcome(), Some(DialogOutcome::Rejected));
    }

    #[test]
    fn handle_results_populates_records_and_apply_identity_emits_meta() {
        use std::cell::RefCell;
        use std::rc::Rc;

        let item = FingerprintInputItem::new("file:///music/song.ogg", "song.ogg")
            .with_duration(vlc_tick_from_sec(180));
        let mut dialog = FingerprintDialog::new(item, Some(ChromaprintController::new()));

        let emitted_titles: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
        let emitted_sink = Rc::clone(&emitted_titles);
        dialog.set_on_meta_applied(Box::new(move |applied| {
            if let Some(title) = meta_get_title(&applied.meta) {
                emitted_sink.borrow_mut().push(title.to_owned());
            }
        }));

        let mut req = dialog.backend_mut().unwrap().pop_pending().unwrap();
        req.results.fingerprint = Some("AQADtNQ".to_owned());
        req.results.metas = vec![
            make_candidate_meta("mb-111", "First Title", "First Artist"),
            make_candidate_meta("mb-222", "Second Title", "Second Artist"),
        ];
        dialog.backend_mut().unwrap().push_completed(req);

        dialog.handle_results();
        assert_eq!(dialog.current_page(), DialogPage::Results);
        assert_eq!(dialog.current_row(), Some(0));
        assert_eq!(dialog.records().len(), 2);
        assert_eq!(
            dialog.records()[1].recording_url,
            "https://mb.videolan.org/recording/mb-222"
        );
        assert_eq!(
            dialog.records()[1].label_html,
            "<h3 style=\"margin: 0\"><a style=\"text-decoration:none\" href=\"https://mb.videolan.org/recording/mb-222\">Second Title</a></h3><span style=\"padding-left:20px\">Second Artist</span>"
        );
        assert!(dialog.records()[1].open_external_links);

        assert!(dialog.set_current_row(1));
        assert!(!dialog.set_current_row(99));

        dialog
            .trigger_button(ButtonBoxId::ResultsButtonsBox, ButtonRole::AcceptRole)
            .unwrap();
        assert!(!dialog.is_open());
        assert_eq!(dialog.outcome(), Some(DialogOutcome::Accepted));
        assert_eq!(dialog.applied_items().len(), 1);
        assert_eq!(
            meta_get_title(&dialog.applied_items()[0].meta),
            Some("Second Title")
        );
        assert_eq!(
            meta_get_artist(&dialog.applied_items()[0].meta),
            Some("Second Artist")
        );
        assert_eq!(
            meta_get_musicbrainz_id(&dialog.applied_items()[0].meta),
            Some("mb-222")
        );
        assert_eq!(emitted_titles.borrow().as_slice(), &["Second Title"]);
    }

    #[test]
    fn apply_identity_without_loaded_request_returns_error_and_discard_closes() {
        let item = FingerprintInputItem::new("file:///music/none.wav", "none.wav");
        let mut dialog = FingerprintDialog::new(item, Some(ChromaprintController::unavailable()));

        assert_eq!(dialog.enqueue_error(), Some(&VlcError::NoObj));
        assert!(dialog.apply_identity().is_err());

        dialog
            .trigger_button(ButtonBoxId::ResultsButtonsBox, ButtonRole::RejectRole)
            .unwrap();
        assert!(!dialog.is_open());
        assert_eq!(dialog.outcome(), Some(DialogOutcome::Rejected));
    }
}
