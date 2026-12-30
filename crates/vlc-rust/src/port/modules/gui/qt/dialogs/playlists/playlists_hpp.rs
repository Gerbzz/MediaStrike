//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/playlists/playlists.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/dialogs/playlists/playlists.hpp`
//! - Copyright (C) 2021 the VideoLAN team
//! - Authors: Benjamin Arnaud <bunjee@omega.gg>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Defines [`PlaylistsDialog`] and its supporting dialog/model state types for
//! adding media items to an existing media library playlist or creating a new
//! playlist.

use crate::prelude::*;

/// Upstream window role assigned by `PlaylistsDialog`.
pub const PLAYLISTS_DIALOG_WINDOW_ROLE: &str = "vlc-playlists";
/// Upstream settings geometry key used for `QVLCTools::restoreWidgetPosition` / `saveWidgetPosition`.
pub const PLAYLISTS_DIALOG_GEOMETRY_KEY: &str = "Playlists";
/// Upstream default dialog dimensions `(width, height)` in logical pixels.
pub const PLAYLISTS_DIALOG_DEFAULT_SIZE: (u32, u32) = (320, 320);

/// Media library playlist filter/type (`MLPlaylistListModel::PlaylistType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaylistType {
    /// `MLPlaylistListModel::PLAYLIST_TYPE_ALL`
    #[default]
    All,
    /// `MLPlaylistListModel::PLAYLIST_TYPE_AUDIO`
    Audio,
    /// `MLPlaylistListModel::PLAYLIST_TYPE_VIDEO`
    Video,
    /// `MLPlaylistListModel::PLAYLIST_TYPE_AUDIO_ONLY`
    AudioOnly,
    /// `MLPlaylistListModel::PLAYLIST_TYPE_VIDEO_ONLY`
    VideoOnly,
}

/// Identifier of an item in the media library (`MLItemId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MlItemId {
    pub id: i64,
    pub item_type: i32,
}

impl MlItemId {
    /// Creates a new media library item identifier.
    pub const fn new(id: i64, item_type: i32) -> Self {
        Self { id, item_type }
    }
}

/// Entry stored in [`MlPlaylistListModel`] representing an existing playlist.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaylistEntry {
    pub id: MlItemId,
    pub name: String,
    pub playlist_type: PlaylistType,
    pub items: Vec<VlcValue>,
}

/// Pending asynchronous operation recorded by [`MlPlaylistListModel`].
#[derive(Debug, Clone, PartialEq)]
pub enum PlaylistMutation {
    Append {
        playlist_id: MlItemId,
        media_ids: Vec<VlcValue>,
    },
    Create {
        name: String,
        media_ids: Vec<VlcValue>,
    },
}

/// Pure-Rust representation of `MLPlaylistListModel` used by [`PlaylistsDialog`].
#[derive(Debug, Clone, PartialEq)]
pub struct MlPlaylistListModel {
    playlist_type: PlaylistType,
    playlists: Vec<PlaylistEntry>,
    next_generated_id: i64,
    transaction_pending: bool,
    last_mutation: Option<PlaylistMutation>,
}

impl Default for MlPlaylistListModel {
    fn default() -> Self {
        Self::new(PlaylistType::All)
    }
}

impl MlPlaylistListModel {
    /// Constructs a new playlist list model configured with `playlist_type`.
    pub fn new(playlist_type: PlaylistType) -> Self {
        Self {
            playlist_type,
            playlists: Vec::new(),
            next_generated_id: 1,
            transaction_pending: false,
            last_mutation: None,
        }
    }

    /// Returns the configured [`PlaylistType`].
    pub const fn playlist_type(&self) -> PlaylistType {
        self.playlist_type
    }

    /// Sets the active [`PlaylistType`] (`MLPlaylistListModel::setPlaylistType`).
    pub fn set_playlist_type(&mut self, playlist_type: PlaylistType) {
        self.playlist_type = playlist_type;
    }

    /// Populates or adds an existing playlist entry in the model.
    pub fn push_playlist(&mut self, id: MlItemId, name: impl Into<String>, playlist_type: PlaylistType) {
        if id.id >= self.next_generated_id {
            self.next_generated_id = id.id.saturating_add(1);
        }
        self.playlists.push(PlaylistEntry {
            id,
            name: name.into(),
            playlist_type,
            items: Vec::new(),
        });
    }

    /// Returns all playlist entries currently held by the model.
    pub fn playlists(&self) -> &[PlaylistEntry] {
        &self.playlists
    }

    /// Returns the [`MlItemId`] at `row` (`MLPlaylistListModel::getItemId`).
    pub fn get_item_id(&self, row: usize) -> Option<MlItemId> {
        self.playlists.get(row).map(|entry| entry.id)
    }

    /// Returns whether an asynchronous media library transaction is currently pending
    /// (`MLPlaylistListModel::transactionPending`).
    pub const fn transaction_pending(&self) -> bool {
        self.transaction_pending
    }

    /// Controls whether mutations mark an asynchronous transaction pending.
    pub fn set_transaction_pending(&mut self, pending: bool) {
        self.transaction_pending = pending;
    }

    /// Returns the most recent playlist mutation dispatched through this model.
    pub fn last_mutation(&self) -> Option<&PlaylistMutation> {
        self.last_mutation.as_ref()
    }

    /// Appends `ids` to an existing playlist (`MLPlaylistListModel::append`).
    pub fn append(&mut self, playlist_id: MlItemId, ids: &[VlcValue]) -> VlcResult<()> {
        let Some(entry) = self.playlists.iter_mut().find(|p| p.id == playlist_id) else {
            return Err(VlcError::NotFound(format!(
                "playlist id {} not found",
                playlist_id.id
            )));
        };
        entry.items.extend(ids.iter().cloned());
        self.last_mutation = Some(PlaylistMutation::Append {
            playlist_id,
            media_ids: ids.to_vec(),
        });
        Ok(())
    }

    /// Creates a new playlist with `name` and `initial_items` (`MLPlaylistListModel::create`).
    pub fn create(&mut self, name: impl Into<String>, initial_items: &[VlcValue]) -> VlcResult<MlItemId> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "playlist name must not be blank".to_owned(),
            ));
        }
        let id = MlItemId::new(self.next_generated_id, 0);
        self.next_generated_id = self.next_generated_id.saturating_add(1);
        self.playlists.push(PlaylistEntry {
            id,
            name: name.clone(),
            playlist_type: self.playlist_type,
            items: initial_items.to_vec(),
        });
        self.last_mutation = Some(PlaylistMutation::Create {
            name,
            media_ids: initial_items.to_vec(),
        });
        Ok(id)
    }
}

/// View selection state corresponding to `QTreeView * m_playlists`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlaylistTreeViewState {
    current_row: Option<usize>,
    selected: bool,
}

impl PlaylistTreeViewState {
    /// Returns the currently focused/selected row index, if any.
    pub const fn selected_row(&self) -> Option<usize> {
        if self.selected {
            self.current_row
        } else {
            None
        }
    }

    /// Selects `row` in the playlist tree view.
    pub fn select_row(&mut self, row: usize) {
        self.current_row = Some(row);
        self.selected = true;
    }

    /// Clears the selection (`QTreeView::clearSelection`).
    pub fn clear_selection(&mut self) {
        self.selected = false;
    }
}

/// Line edit widget state corresponding to `QLineEdit * m_lineEdit`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LineEditState {
    text: String,
}

impl LineEditState {
    /// Returns the current line edit text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Replaces the line edit text.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }

    /// Clears the line edit text (`QLineEdit::clear`).
    pub fn clear(&mut self) {
        self.text.clear();
    }
}

/// Label widget state corresponding to `QLabel * m_label`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LabelState {
    text: String,
}

impl LabelState {
    /// Returns the label text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Updates the label text.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }
}

/// Push button state corresponding to `QPushButton * m_button`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PushButtonState {
    enabled: bool,
}

impl PushButtonState {
    /// Returns whether the button is enabled (`QPushButton::isEnabled`).
    pub const fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Sets whether the button is enabled (`QPushButton::setEnabled`).
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }
}

/// Lifecycle state of `QVLCDialog` / [`PlaylistsDialog`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DialogState {
    #[default]
    Open,
    HiddenPendingTransaction,
    Accepted,
    Rejected,
}

/// Outcome returned by [`PlaylistsDialog::accept`] and [`PlaylistsDialog::on_double_clicked`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DialogAcceptOutcome {
    /// Input or selection was invalid/incomplete; dialog remained open without mutating the model.
    Ignored,
    /// Mutation completed synchronously and `QVLCDialog::accept()` finalized immediately.
    Accepted,
    /// Model reported `transactionPending() == true`; dialog hid until transaction completes.
    PendingTransaction,
}

/// Pure-Rust port of `PlaylistsDialog` (`QVLCDialog` subclass) from
/// `modules/gui/qt/dialogs/playlists/playlists.hpp`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaylistsDialog {
    window_role: &'static str,
    window_title: &'static str,
    geometry_key: &'static str,
    default_size: (u32, u32),
    opacity: f32,
    state: DialogState,

    m_ids: Vec<VlcValue>,
    m_model: MlPlaylistListModel,
    m_playlists: PlaylistTreeViewState,
    m_line_edit: LineEditState,
    m_label: LabelState,
    m_button: PushButtonState,
}

impl PlaylistsDialog {
    /// Constructs a new `PlaylistsDialog` (`PlaylistsDialog::PlaylistsDialog`).
    ///
    /// Mirrors upstream defaults (`type = MLPlaylistListModel::PLAYLIST_TYPE_ALL`)
    /// and validates that `media` is non-empty (`assert(!media.isEmpty())`).
    pub fn new(media: Vec<VlcValue>, playlist_type: PlaylistType) -> VlcResult<Self> {
        if media.is_empty() {
            return Err(VlcError::InvalidArg(
                "PlaylistsDialog requires at least one media item".to_owned(),
            ));
        }

        let count = media.len();
        let mut label = LabelState::default();
        label.set_text(format!("{count} Media"));

        Ok(Self {
            window_role: PLAYLISTS_DIALOG_WINDOW_ROLE,
            window_title: "Add to Playlist",
            geometry_key: PLAYLISTS_DIALOG_GEOMETRY_KEY,
            default_size: PLAYLISTS_DIALOG_DEFAULT_SIZE,
            opacity: 1.0,
            state: DialogState::Open,
            m_ids: media,
            m_model: MlPlaylistListModel::new(playlist_type),
            m_playlists: PlaylistTreeViewState::default(),
            m_line_edit: LineEditState::default(),
            m_label: label,
            m_button: PushButtonState { enabled: false },
        })
    }

    /// Convenience constructor using `PlaylistType::All` (default upstream parameter).
    pub fn with_default_type(media: Vec<VlcValue>) -> VlcResult<Self> {
        Self::new(media, PlaylistType::All)
    }

    /// Returns the window role (`"vlc-playlists"`).
    pub const fn window_role(&self) -> &'static str {
        self.window_role
    }

    /// Returns the dialog window title (`"Add to Playlist"`).
    pub const fn window_title(&self) -> &'static str {
        self.window_title
    }

    /// Returns the widget geometry persistence key (`"Playlists"`).
    pub const fn geometry_key(&self) -> &'static str {
        self.geometry_key
    }

    /// Returns the default dialog size `(320, 320)`.
    pub const fn default_size(&self) -> (u32, u32) {
        self.default_size
    }

    /// Returns the configured window opacity (`qt-opacity`).
    pub const fn opacity(&self) -> f32 {
        self.opacity
    }

    /// Sets the window opacity (`qt-opacity`), clamped to `[0.0, 1.0]`.
    pub fn set_opacity(&mut self, opacity: f32) {
        if opacity.is_finite() {
            self.opacity = opacity.clamp(0.0, 1.0);
        }
    }

    /// Returns the current [`DialogState`].
    pub const fn state(&self) -> DialogState {
        self.state
    }

    /// Returns the media identifiers (`m_ids`) passed to the dialog.
    pub fn ids(&self) -> &[VlcValue] {
        &self.m_ids
    }

    /// Returns an immutable reference to `m_model`.
    pub const fn model(&self) -> &MlPlaylistListModel {
        &self.m_model
    }

    /// Returns a mutable reference to `m_model`.
    pub fn model_mut(&mut self) -> &mut MlPlaylistListModel {
        &mut self.m_model
    }

    /// Returns the tree view state (`m_playlists`).
    pub const fn playlists_view(&self) -> &PlaylistTreeViewState {
        &self.m_playlists
    }

    /// Returns the new-playlist line edit state (`m_lineEdit`).
    pub const fn line_edit(&self) -> &LineEditState {
        &self.m_line_edit
    }

    /// Returns the media count label state (`m_label`).
    pub const fn label(&self) -> &LabelState {
        &self.m_label
    }

    /// Returns the OK push button state (`m_button`).
    pub const fn button(&self) -> &PushButtonState {
        &self.m_button
    }

    /// Slot `PlaylistsDialog::onClicked()`: clears `m_lineEdit`, selects `row`,
    /// and enables the OK button (`m_button->setEnabled(true)`).
    pub fn on_clicked(&mut self, row: usize) -> VlcResult<()> {
        if row >= self.m_model.playlists().len() {
            return Err(VlcError::NotFound(format!(
                "playlist row {row} out of range"
            )));
        }
        self.m_playlists.select_row(row);
        self.m_line_edit.clear();
        self.m_button.set_enabled(true);
        Ok(())
    }

    /// Slot `PlaylistsDialog::onDoubleClicked()`: triggers `accept()` only when
    /// `m_button->isEnabled()` is true.
    pub fn on_double_clicked(&mut self) -> VlcResult<DialogAcceptOutcome> {
        if !self.m_button.is_enabled() {
            return Ok(DialogAcceptOutcome::Ignored);
        }
        self.accept()
    }

    /// Slot `PlaylistsDialog::onTextEdited()`: clears the list selection and
    /// enables `m_button` iff the trimmed line edit text is non-empty.
    pub fn on_text_edited(&mut self, text: impl Into<String>) {
        self.m_line_edit.set_text(text);
        self.m_playlists.clear_selection();
        let has_name = !self.m_line_edit.text().trim().is_empty();
        self.m_button.set_enabled(has_name);
    }

    /// Slot `PlaylistsDialog::accept()`:
    /// - If `m_lineEdit` is empty, appends `m_ids` to the selected playlist row.
    /// - Otherwise, creates a new playlist with `m_lineEdit` text if non-whitespace.
    /// - If `m_model->transactionPending()` is true, hides the dialog pending
    ///   transaction completion; otherwise transitions immediately to `Accepted`.
    pub fn accept(&mut self) -> VlcResult<DialogAcceptOutcome> {
        let text = self.m_line_edit.text().to_owned();

        if text.is_empty() {
            let Some(row) = self.m_playlists.selected_row() else {
                return Ok(DialogAcceptOutcome::Ignored);
            };
            let Some(playlist_id) = self.m_model.get_item_id(row) else {
                return Ok(DialogAcceptOutcome::Ignored);
            };
            self.m_model.append(playlist_id, &self.m_ids)?;
        } else {
            if text.trim().is_empty() {
                return Ok(DialogAcceptOutcome::Ignored);
            }
            self.m_model.create(text, &self.m_ids)?;
        }

        if self.m_model.transaction_pending() {
            self.state = DialogState::HiddenPendingTransaction;
            Ok(DialogAcceptOutcome::PendingTransaction)
        } else {
            self.state = DialogState::Accepted;
            Ok(DialogAcceptOutcome::Accepted)
        }
    }

    /// Completes a pending asynchronous transaction (`transactionPendingChanged(false)`),
    /// finalizing a `HiddenPendingTransaction` dialog as `Accepted`.
    pub fn finish_pending_transaction(&mut self) {
        self.m_model.set_transaction_pending(false);
        if self.state == DialogState::HiddenPendingTransaction {
            self.state = DialogState::Accepted;
        }
    }

    /// Rejects/cancels the dialog (`QVLCDialog::reject()`).
    pub fn reject(&mut self) {
        self.state = DialogState::Rejected;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_media() -> Vec<VlcValue> {
        vec![VlcValue::Int(101), VlcValue::Int(202)]
    }

    #[test]
    fn constructor_rejects_empty_media_and_sets_defaults() {
        assert!(matches!(
            PlaylistsDialog::with_default_type(Vec::new()),
            Err(VlcError::InvalidArg(_))
        ));

        let dlg = PlaylistsDialog::with_default_type(sample_media()).expect("valid media");
        assert_eq!(dlg.window_role(), "vlc-playlists");
        assert_eq!(dlg.window_title(), "Add to Playlist");
        assert_eq!(dlg.default_size(), (320, 320));
        assert_eq!(dlg.model().playlist_type(), PlaylistType::All);
        assert_eq!(dlg.label().text(), "2 Media");
        assert!(!dlg.button().is_enabled());
        assert_eq!(dlg.state(), DialogState::Open);
    }

    #[test]
    fn selection_and_text_edit_mutually_clear_and_gate_button() {
        let mut dlg = PlaylistsDialog::new(sample_media(), PlaylistType::Audio).expect("valid");
        dlg.model_mut()
            .push_playlist(MlItemId::new(7, 1), "Favorites", PlaylistType::Audio);

        dlg.on_text_edited("   ");
        assert!(!dlg.button().is_enabled());
        assert_eq!(dlg.playlists_view().selected_row(), None);

        dlg.on_text_edited("Roadtrip");
        assert!(dlg.button().is_enabled());

        dlg.on_clicked(0).expect("row 0 exists");
        assert_eq!(dlg.line_edit().text(), "");
        assert_eq!(dlg.playlists_view().selected_row(), Some(0));
        assert!(dlg.button().is_enabled());

        dlg.on_text_edited("New Mix");
        assert_eq!(dlg.playlists_view().selected_row(), None);
        assert!(dlg.button().is_enabled());
    }

    #[test]
    fn accept_appends_to_selected_or_creates_new_playlist() {
        let mut dlg = PlaylistsDialog::with_default_type(sample_media()).expect("valid");
        dlg.model_mut()
            .push_playlist(MlItemId::new(10, 0), "Existing", PlaylistType::All);

        assert_eq!(
            dlg.on_double_clicked().expect("ignored when disabled"),
            DialogAcceptOutcome::Ignored
        );

        dlg.on_clicked(0).expect("select existing");
        assert_eq!(
            dlg.on_double_clicked().expect("accept append"),
            DialogAcceptOutcome::Accepted
        );
        assert_eq!(dlg.state(), DialogState::Accepted);
        assert_eq!(dlg.model().playlists()[0].items, sample_media());

        let mut dlg_create =
            PlaylistsDialog::new(vec![VlcValue::Int(303)], PlaylistType::VideoOnly).expect("valid");
        dlg_create.model_mut().set_transaction_pending(true);
        dlg_create.on_text_edited("Clips");
        assert_eq!(
            dlg_create.accept().expect("pending create"),
            DialogAcceptOutcome::PendingTransaction
        );
        assert_eq!(dlg_create.state(), DialogState::HiddenPendingTransaction);
        dlg_create.finish_pending_transaction();
        assert_eq!(dlg_create.state(), DialogState::Accepted);
        assert_eq!(dlg_create.model().playlists().len(), 1);
        assert_eq!(dlg_create.model().playlists()[0].name, "Clips");
        assert_eq!(
            dlg_create.model().playlists()[0].playlist_type,
            PlaylistType::VideoOnly
        );
    }
}
