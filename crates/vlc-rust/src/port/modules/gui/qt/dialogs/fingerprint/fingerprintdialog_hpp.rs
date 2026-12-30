//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/fingerprint/fingerprintdialog.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/dialogs/fingerprint/fingerprintdialog.hpp`
//! - Copyright (C) 2012 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Defines the Qt Fingerprinter Dialog interface (`FingerprintDialog`), its UI page/model
//! representation (`FingerprintDialogUi`), the forward-declared `FingerprintRequest`
//! (`fingerprint_request_t`) and `Chromaprint` controller contracts, and the
//! `SharedInputItem` handle used by the `metaApplied` signal.

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// MusicBrainz recording base URL used when rendering identity links in the dialog.
pub const MUSICBRAINZ_RECORDING_URL_PREFIX: &str = "https://mb.videolan.org/recording/";

/// Metadata key for track title (`vlc_meta_Title`).
pub const META_TITLE: &str = "title";

/// Metadata key for track artist (`vlc_meta_Artist`).
pub const META_ARTIST: &str = "artist";

/// Extra metadata key for the MusicBrainz recording identifier (`"musicbrainz-id"`).
pub const META_MUSICBRAINZ_ID: &str = "musicbrainz-id";

/// Lightweight Qt interface handle corresponding to upstream `qt_intf_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QtIntf {
    pub instance_name: String,
}

impl QtIntf {
    /// Creates a new Qt interface descriptor.
    pub fn new(instance_name: impl Into<String>) -> Self {
        Self {
            instance_name: instance_name.into(),
        }
    }
}

/// Inner state of an input item (`input_item_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItemData {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

/// Ref-counted shared handle to an `input_item_t` (`SharedInputItem` from `shared_input_item.hpp`).
///
/// Mirrors `vlc::vlc_shared_data_ptr<input_item_t, &input_item_Hold, &input_item_Release>`.
#[derive(Clone, Debug)]
pub struct SharedInputItem {
    inner: Arc<Mutex<InputItemData>>,
}

impl SharedInputItem {
    /// Creates a new shared input item with empty metadata and invalid duration.
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            inner: Arc::new(Mutex::new(InputItemData {
                uri: uri.into(),
                name: name.into(),
                duration: VLC_TICK_INVALID,
                meta: VlcMeta::new(),
            })),
        }
    }

    /// Creates a new shared input item with explicit duration and initial metadata.
    pub fn with_details(
        uri: impl Into<String>,
        name: impl Into<String>,
        duration: VlcTick,
        meta: VlcMeta,
    ) -> Self {
        Self {
            inner: Arc::new(Mutex::new(InputItemData {
                uri: uri.into(),
                name: name.into(),
                duration,
                meta,
            })),
        }
    }

    /// Returns the item URI.
    pub fn uri(&self) -> String {
        self.inner
            .lock()
            .map(|g| g.uri.clone())
            .unwrap_or_default()
    }

    /// Returns the display name.
    pub fn name(&self) -> String {
        self.inner
            .lock()
            .map(|g| g.name.clone())
            .unwrap_or_default()
    }

    /// Returns the duration in `VlcTick`.
    pub fn duration(&self) -> VlcTick {
        self.inner
            .lock()
            .map(|g| g.duration)
            .unwrap_or(VLC_TICK_INVALID)
    }

    /// Returns a cloned snapshot of the item's metadata.
    pub fn meta_snapshot(&self) -> VlcMeta {
        self.inner
            .lock()
            .map(|g| g.meta.clone())
            .unwrap_or_default()
    }

    /// Reads a single metadata field by key.
    pub fn get_meta(&self, key: &str) -> Option<String> {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.meta.get(key).map(str::to_owned))
    }

    /// Updates a single metadata field on the shared input item.
    pub fn set_meta(&self, key: impl Into<String>, value: impl Into<String>) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("input item lock poisoned".to_string()))?;
        guard.meta.set(key, value);
        Ok(())
    }

    /// Replaces or merges metadata fields from a chosen fingerprint result.
    pub fn apply_meta(&self, source: &VlcMeta) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("input item lock poisoned".to_string()))?;
        for (k, v) in &source.fields {
            guard.meta.set(k.clone(), v.clone());
        }
        Ok(())
    }

    /// Returns the current reference count (analogous to `input_item_Hold` count).
    pub fn ref_count(&self) -> usize {
        Arc::strong_count(&self.inner)
    }

    /// Returns true if two `SharedInputItem` handles point to the same underlying item.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

/// Fingerprinting result payload (`fingerprint_request_t::results`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FingerprintResults {
    /// Raw Chromaprint fingerprint string (`psz_fingerprint`).
    pub fingerprint: Option<String>,
    /// Candidate metadata records returned by the fingerprinter (`metas_array`).
    pub metas: Vec<VlcMeta>,
}

/// Fingerprint lookup request (`struct fingerprint_request_t` in `vlc_fingerprinter.h`).
#[derive(Debug, Clone)]
pub struct FingerprintRequest {
    /// Target input item (`p_item`).
    pub item: SharedInputItem,
    /// Track length hint in seconds (`i_duration`, 0 if unknown).
    pub duration_sec: u32,
    /// Output results populated by the fingerprinter thread.
    pub results: FingerprintResults,
}

impl FingerprintRequest {
    /// Allocates a new request holding a reference to `item` (`fingerprint_request_New`).
    pub fn new(item: SharedInputItem) -> Self {
        let duration_ticks = item.duration();
        let duration_sec = if duration_ticks > 0 {
            u32::try_from(sec_from_vlc_tick(duration_ticks)).unwrap_or(u32::MAX)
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

/// Chromaprint fingerprinter controller (`class Chromaprint` forward-declared in `fingerprintdialog.hpp`).
#[derive(Debug, Default)]
pub struct Chromaprint {
    intf: Option<QtIntf>,
    pending_items: VecDeque<SharedInputItem>,
    completed_requests: VecDeque<FingerprintRequest>,
}

impl Chromaprint {
    /// Creates a new `Chromaprint` helper bound to an optional `QtIntf`.
    pub fn new(intf: Option<QtIntf>) -> Self {
        Self {
            intf,
            pending_items: VecDeque::new(),
            completed_requests: VecDeque::new(),
        }
    }

    /// Returns the associated `QtIntf`, if any.
    pub fn intf(&self) -> Option<&QtIntf> {
        self.intf.as_ref()
    }

    /// Checks whether a media URI uses a supported scheme for audio fingerprinting.
    pub fn is_supported(uri: &str) -> bool {
        let lower = uri.trim().to_ascii_lowercase();
        lower.starts_with("file://")
            || lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower.starts_with("smb://")
            || lower.starts_with("ftp://")
            || (!lower.contains("://") && !lower.is_empty())
    }

    /// Enqueues an input item for fingerprinting (`Chromaprint::enqueue`).
    pub fn enqueue(&mut self, item: &SharedInputItem) -> VlcResult<()> {
        let uri = item.uri();
        if !Self::is_supported(&uri) {
            return Err(VlcError::Unsupported(format!(
                "unsupported URI for fingerprinting: {uri}"
            )));
        }
        self.pending_items.push_back(item.clone());
        Ok(())
    }

    /// Returns the number of items currently queued and awaiting processing.
    pub fn pending_count(&self) -> usize {
        self.pending_items.len()
    }

    /// Drains the next pending item and records a completed `FingerprintRequest`.
    pub fn complete_next_with(
        &mut self,
        fingerprint: Option<String>,
        metas: Vec<VlcMeta>,
    ) -> VlcResult<()> {
        let item = self
            .pending_items
            .pop_front()
            .ok_or_else(|| VlcError::NotFound("no pending item to complete".to_string()))?;
        let mut req = FingerprintRequest::new(item);
        req.results.fingerprint = fingerprint;
        req.results.metas = metas;
        self.completed_requests.push_back(req);
        Ok(())
    }

    /// Pushes a pre-built completed request directly into the results queue.
    pub fn push_completed_request(&mut self, request: FingerprintRequest) {
        self.completed_requests.push_back(request);
    }

    /// Fetches the next completed fingerprint request (`Chromaprint::fetchResults`).
    pub fn fetch_results(&mut self) -> Option<FingerprintRequest> {
        self.completed_requests.pop_front()
    }

    /// Applies the candidate metadata at `result_id` to `request.item` (`Chromaprint::apply`).
    pub fn apply(&self, request: &FingerprintRequest, result_id: usize) -> VlcResult<()> {
        let chosen = request.results.metas.get(result_id).ok_or_else(|| {
            VlcError::InvalidArg(format!("fingerprint result index out of range: {result_id}"))
        })?;
        request.item.apply_meta(chosen)
    }
}

/// Active page in `Ui::FingerprintDialog::stackedWidget`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FingerprintDialogPage {
    #[default]
    Wait,
    Results,
    Error,
}

/// Button role matching `QDialogButtonBox` actions configured in `FingerprintDialog`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DialogButtonRole {
    Close,
    ApplyIdentity,
    DiscardIdentities,
}

/// Single rendered identity row inside `Ui::FingerprintDialog::recordsList`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FingerprintRecordItem {
    pub musicbrainz_id: String,
    pub recording_url: String,
    pub title: String,
    pub artist: String,
}

impl FingerprintRecordItem {
    /// Builds a record item from a candidate `VlcMeta` entry.
    pub fn from_meta(meta: &VlcMeta) -> Self {
        let musicbrainz_id = meta.get(META_MUSICBRAINZ_ID).unwrap_or("").to_string();
        let recording_url = format!("{MUSICBRAINZ_RECORDING_URL_PREFIX}{musicbrainz_id}");
        let title = meta.get(META_TITLE).unwrap_or("").to_string();
        let artist = meta.get(META_ARTIST).unwrap_or("").to_string();
        Self {
            musicbrainz_id,
            recording_url,
            title,
            artist,
        }
    }

    /// Formats the rich label text corresponding to the Qt `QLabel` markup.
    pub fn formatted_label(&self) -> String {
        format!(
            "<h3 style=\"margin: 0\"><a style=\"text-decoration:none\" href=\"{}\">{}</a></h3><span style=\"padding-left:20px\">{}</span>",
            self.recording_url, self.title, self.artist
        )
    }
}

/// Pure-Rust representation of `Ui::FingerprintDialog`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FingerprintDialogUi {
    pub current_page: FingerprintDialogPage,
    pub records: Vec<FingerprintRecordItem>,
    pub current_index: Option<usize>,
    pub open: bool,
}

impl Default for FingerprintDialogUi {
    fn default() -> Self {
        Self {
            current_page: FingerprintDialogPage::Wait,
            records: Vec::new(),
            current_index: None,
            open: true,
        }
    }
}

impl FingerprintDialogUi {
    /// Initializes UI state in the waiting page with an open dialog (`setupUi`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears any populated records and resets selection.
    pub fn clear_records(&mut self) {
        self.records.clear();
        self.current_index = None;
    }

    /// Selects a row in `recordsList` if within bounds.
    pub fn set_current_index(&mut self, index: usize) -> VlcResult<()> {
        if index >= self.records.len() {
            return Err(VlcError::InvalidArg(format!(
                "record index {index} out of bounds (len={})",
                self.records.len()
            )));
        }
        self.current_index = Some(index);
        Ok(())
    }
}

/// Signal callback type for `FingerprintDialog::metaApplied(const SharedInputItem&)`.
pub type MetaAppliedCallback = Box<dyn FnMut(&SharedInputItem) + Send>;

/// Fingerprinter dialog (`class FingerprintDialog : public QDialog`).
pub struct FingerprintDialog {
    ui: FingerprintDialogUi,
    chromaprint: Chromaprint,
    request: Option<FingerprintRequest>,
    emitted_meta_applied: Vec<SharedInputItem>,
    meta_applied_listeners: Vec<MetaAppliedCallback>,
}

impl fmt::Debug for FingerprintDialog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FingerprintDialog")
            .field("ui", &self.ui)
            .field("chromaprint", &self.chromaprint)
            .field("has_request", &self.request.is_some())
            .field("emitted_count", &self.emitted_meta_applied.len())
            .field("listener_count", &self.meta_applied_listeners.len())
            .finish()
    }
}

impl FingerprintDialog {
    /// Constructs the dialog, sets up the UI in the wait state, creates `Chromaprint`,
    /// and enqueues `item` for acoustic fingerprinting.
    pub fn new(intf: Option<QtIntf>, item: &SharedInputItem) -> VlcResult<Self> {
        let mut chromaprint = Chromaprint::new(intf);
        chromaprint.enqueue(item)?;
        Ok(Self {
            ui: FingerprintDialogUi::new(),
            chromaprint,
            request: None,
            emitted_meta_applied: Vec::new(),
            meta_applied_listeners: Vec::new(),
        })
    }

    /// Constructs the dialog with an externally configured `Chromaprint` controller.
    /// Does not enqueue automatically if the caller already queued or populated results.
    pub fn with_chromaprint(chromaprint: Chromaprint) -> Self {
        Self {
            ui: FingerprintDialogUi::new(),
            chromaprint,
            request: None,
            emitted_meta_applied: Vec::new(),
            meta_applied_listeners: Vec::new(),
        }
    }

    /// Returns a reference to the UI state (`Ui::FingerprintDialog *ui`).
    pub fn ui(&self) -> &FingerprintDialogUi {
        &self.ui
    }

    /// Returns a mutable reference to the UI state.
    pub fn ui_mut(&mut self) -> &mut FingerprintDialogUi {
        &mut self.ui
    }

    /// Returns a reference to the underlying `Chromaprint` helper (`Chromaprint *t`).
    pub fn chromaprint(&self) -> &Chromaprint {
        &self.chromaprint
    }

    /// Returns a mutable reference to the underlying `Chromaprint` helper.
    pub fn chromaprint_mut(&mut self) -> &mut Chromaprint {
        &mut self.chromaprint
    }

    /// Returns the active `FingerprintRequest` (`fingerprint_request_t *p_r`), if fetched.
    pub fn request(&self) -> Option<&FingerprintRequest> {
        self.request.as_ref()
    }

    /// Registers a subscriber for the `metaApplied(const SharedInputItem&)` signal.
    pub fn connect_meta_applied(&mut self, listener: MetaAppliedCallback) {
        self.meta_applied_listeners.push(listener);
    }

    /// Returns all `SharedInputItem` values emitted via `metaApplied`.
    pub fn emitted_meta_applied(&self) -> &[SharedInputItem] {
        &self.emitted_meta_applied
    }

    /// Handles completion of the `Chromaprint::finished` signal (`handleResults` slot).
    ///
    /// Fetches the pending `FingerprintRequest`, switches to `Error` if absent or empty,
    /// or populates `recordsList` and selects row 0 on `Results`.
    pub fn handle_results(&mut self) {
        self.ui.clear_records();
        let Some(req) = self.chromaprint.fetch_results() else {
            self.request = None;
            self.ui.current_page = FingerprintDialogPage::Error;
            return;
        };

        if req.results.metas.is_empty() {
            self.request = None;
            self.ui.current_page = FingerprintDialogPage::Error;
            return;
        }

        self.ui.current_page = FingerprintDialogPage::Results;
        for meta in &req.results.metas {
            self.ui.records.push(FingerprintRecordItem::from_meta(meta));
        }
        self.ui.current_index = Some(0);
        self.request = Some(req);
    }

    /// Applies the currently selected identity to the item, emits `metaApplied`,
    /// and closes the dialog (`applyIdentity` slot).
    pub fn apply_identity(&mut self) -> VlcResult<SharedInputItem> {
        let req = self.request.as_ref().ok_or_else(|| {
            VlcError::NoObj
        })?;

        if let Some(row) = self.ui.current_index {
            self.chromaprint.apply(req, row)?;
        }

        let item = req.item.clone();
        self.emit_meta_applied(&item);
        self.close();
        Ok(item)
    }

    /// Closes the dialog (`QDialog::close`, connected to discard/close buttons).
    pub fn close(&mut self) {
        self.ui.open = false;
    }

    /// Handles a dialog button click matching the wired `QDialogButtonBox` connections.
    pub fn trigger_button(&mut self, role: DialogButtonRole) -> VlcResult<Option<SharedInputItem>> {
        match role {
            DialogButtonRole::ApplyIdentity => self.apply_identity().map(Some),
            DialogButtonRole::Close | DialogButtonRole::DiscardIdentities => {
                self.close();
                Ok(None)
            }
        }
    }

    fn emit_meta_applied(&mut self, item: &SharedInputItem) {
        self.emitted_meta_applied.push(item.clone());
        for listener in &mut self.meta_applied_listeners {
            listener(item);
        }
    }
}

impl Drop for FingerprintDialog {
    /// Mirrors `FingerprintDialog::~FingerprintDialog()` by releasing the request and UI state.
    fn drop(&mut self) {
        self.request = None;
        self.ui.clear_records();
        self.ui.open = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_meta(mb_id: &str, title: &str, artist: &str) -> VlcMeta {
        let mut m = VlcMeta::new();
        m.set(META_MUSICBRAINZ_ID, mb_id);
        m.set(META_TITLE, title);
        m.set(META_ARTIST, artist);
        m
    }

    #[test]
    fn new_dialog_enqueues_supported_item_in_wait_state() {
        let item = SharedInputItem::new("file:///music/track01.flac", "track01.flac");
        let dialog = FingerprintDialog::new(Some(QtIntf::new("qt")), &item)
            .expect("supported URI should construct FingerprintDialog");

        assert_eq!(dialog.ui().current_page, FingerprintDialogPage::Wait);
        assert!(dialog.ui().open);
        assert_eq!(dialog.chromaprint().pending_count(), 1);
        assert!(dialog.request().is_none());

        let unsupported = SharedInputItem::new("invalid://foo", "foo");
        let err = FingerprintDialog::new(None, &unsupported).unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
    }

    #[test]
    fn handle_results_switches_to_error_when_missing_or_empty() {
        let item = SharedInputItem::new("file:///music/unknown.mp3", "unknown.mp3");
        let mut dialog = FingerprintDialog::new(None, &item).unwrap();

        // Case 1: fetchResults returns None
        dialog.handle_results();
        assert_eq!(dialog.ui().current_page, FingerprintDialogPage::Error);
        assert!(dialog.request().is_none());

        // Case 2: fetchResults returns request with empty metas_array
        dialog
            .chromaprint_mut()
            .push_completed_request(FingerprintRequest::new(item));
        dialog.handle_results();
        assert_eq!(dialog.ui().current_page, FingerprintDialogPage::Error);
        assert!(dialog.request().is_none());
        assert!(dialog.ui().records.is_empty());
        assert!(dialog.ui().current_index.is_none());
    }

    #[test]
    fn handle_results_populates_records_and_apply_identity_updates_item_and_emits_signal() {
        let item = SharedInputItem::with_details(
            "https://example.org/song.ogg",
            "song.ogg",
            vlc_tick_from_sec(215),
            VlcMeta::new(),
        );
        let mut dialog = FingerprintDialog::new(None, &item).unwrap();

        let applied_log = Arc::new(Mutex::new(Vec::<String>::new()));
        let applied_log_clone = Arc::clone(&applied_log);
        dialog.connect_meta_applied(Box::new(move |shared| {
            if let Some(title) = shared.get_meta(META_TITLE) {
                applied_log_clone.lock().unwrap().push(title);
            }
        }));

        dialog
            .chromaprint_mut()
            .complete_next_with(
                Some("AQAA...".to_string()),
                vec![
                    make_meta("mb-111", "First Match", "Artist A"),
                    make_meta("mb-222", "Second Match", "Artist B"),
                ],
            )
            .unwrap();

        dialog.handle_results();
        assert_eq!(dialog.ui().current_page, FingerprintDialogPage::Results);
        assert_eq!(dialog.ui().records.len(), 2);
        assert_eq!(dialog.ui().current_index, Some(0));
        assert_eq!(
            dialog.ui().records[1].recording_url,
            "https://mb.videolan.org/recording/mb-222"
        );
        assert!(dialog.ui().records[1]
            .formatted_label()
            .contains("Second Match"));

        dialog.ui_mut().set_current_index(1).unwrap();
        let updated = dialog
            .trigger_button(DialogButtonRole::ApplyIdentity)
            .unwrap()
            .expect("ApplyIdentity returns updated SharedInputItem");

        assert!(!dialog.ui().open);
        assert!(updated.ptr_eq(&item));
        assert_eq!(item.get_meta(META_TITLE).as_deref(), Some("Second Match"));
        assert_eq!(item.get_meta(META_ARTIST).as_deref(), Some("Artist B"));
        assert_eq!(item.get_meta(META_MUSICBRAINZ_ID).as_deref(), Some("mb-222"));
        assert_eq!(dialog.emitted_meta_applied().len(), 1);
        assert_eq!(*applied_log.lock().unwrap(), vec!["Second Match".to_string()]);
    }

    #[test]
    fn discard_and_apply_without_request_behave_cleanly() {
        let item = SharedInputItem::new("file:///a.wav", "a.wav");
        let mut dialog = FingerprintDialog::new(None, &item).unwrap();

        let err = dialog.apply_identity().unwrap_err();
        assert_eq!(err, VlcError::NoObj);
        assert!(dialog.ui().open);

        let res = dialog
            .trigger_button(DialogButtonRole::DiscardIdentities)
            .unwrap();
        assert!(res.is_none());
        assert!(!dialog.ui().open);
    }
}
