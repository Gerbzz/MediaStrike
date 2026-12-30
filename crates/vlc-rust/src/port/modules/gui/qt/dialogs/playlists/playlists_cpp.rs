//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/playlists/playlists.cpp`
//! (with companion interface declarations from `playlists.hpp`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2021 the VideoLAN team
//! - Authors: Benjamin Arnaud <bunjee@omega.gg>
//! - Licensed under GPL-2.0-or-later / LGPL-2.1-or-later.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Window role assigned to the Qt Playlists dialog (`setWindowRole("vlc-playlists")`).
pub const PLAYLISTS_WINDOW_ROLE: &str = "vlc-playlists";

/// Window title for the Add-to-Playlist dialog (`qtr("Add to Playlist")`).
pub const PLAYLISTS_WINDOW_TITLE: &str = "Add to Playlist";

/// Group box title for existing playlists (`qtr("Existing Playlist")`).
pub const PLAYLISTS_GROUP_TITLE: &str = "Existing Playlist";

/// Label text for creating a new playlist (`qtr("New Playlist")`).
pub const PLAYLISTS_NEW_LABEL: &str = "New Playlist";

/// Inherited VLC interface float variable name for dialog opacity.
pub const PLAYLISTS_OPACITY_VAR: &str = "qt-opacity";

/// Settings key used by `QVLCTools::restoreWidgetPosition` / `saveWidgetPosition`.
pub const PLAYLISTS_SETTINGS_KEY: &str = "Playlists";

/// Default dialog width in logical pixels (`QSize(320, 320)`).
pub const PLAYLISTS_DEFAULT_WIDTH: u32 = 320;

/// Default dialog height in logical pixels (`QSize(320, 320)`).
pub const PLAYLISTS_DEFAULT_HEIGHT: u32 = 320;

/// Default window opacity when `qt-opacity` is not overridden.
pub const PLAYLISTS_DEFAULT_OPACITY: f32 = 1.0;

/// Playlist filter category matching `MLPlaylistListModel::PlaylistType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaylistType {
    #[default]
    All,
    Audio,
    Video,
    AudioOnly,
    VideoOnly,
}

/// Identifier of a media-library playlist (`MLItemId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MlItemId {
    pub id: i64,
}

impl MlItemId {
    /// Creates a new `MlItemId` from a raw numeric identifier.
    pub const fn new(id: i64) -> Self {
        Self { id }
    }

    /// Returns an invalid/unset `MlItemId`.
    pub const fn invalid() -> Self {
        Self { id: 0 }
    }

    /// Returns `true` when this identifier refers to a valid item.
    pub const fn is_valid(self) -> bool {
        self.id > 0
    }
}

/// Persisted widget dimensions corresponding to `QSize`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WidgetGeometry {
    pub width: u32,
    pub height: u32,
}

impl WidgetGeometry {
    /// Creates a `WidgetGeometry` with the given dimensions.
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }
}

impl Default for WidgetGeometry {
    fn default() -> Self {
        Self {
            width: PLAYLISTS_DEFAULT_WIDTH,
            height: PLAYLISTS_DEFAULT_HEIGHT,
        }
    }
}

/// Visibility and completion state of the `QVLCDialog` window.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DialogVisibility {
    #[default]
    Visible,
    Hidden,
    Accepted,
    Rejected,
}

/// Result of handling a user acceptance or async transaction signal.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DialogOutcome {
    /// Action was ignored because the OK button was disabled or nothing changed.
    NoOp,
    /// Action could not proceed because selection or playlist name was invalid.
    Ignored,
    /// Model started an asynchronous transaction; dialog is hidden until completion.
    PendingTransaction,
    /// Dialog completed and closed with acceptance.
    Accepted,
}

/// Host Qt interface context mirroring `qt_intf_t` and `MainCtx` state needed by `PlaylistsDialog`.
#[derive(Debug, Clone)]
pub struct QtIntfContext {
    pub has_media_library: bool,
    pub vars: HashMap<String, VlcValue>,
    widget_positions: Arc<Mutex<HashMap<String, WidgetGeometry>>>,
}

impl QtIntfContext {
    /// Creates a new Qt interface context with the given media-library availability.
    pub fn new(has_media_library: bool) -> Self {
        Self {
            has_media_library,
            vars: HashMap::new(),
            widget_positions: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Sets a float interface variable (e.g. `qt-opacity`).
    pub fn with_float_var(mut self, name: impl Into<String>, value: f32) -> Self {
        self.vars.insert(name.into(), VlcValue::Float(value));
        self
    }

    /// Mirrors `var_InheritFloat(p_intf, name)`.
    pub fn inherit_float(&self, name: &str, default: f32) -> f32 {
        match self.vars.get(name) {
            Some(VlcValue::Float(v)) => *v,
            Some(VlcValue::Int(v)) => *v as f32,
            _ => default,
        }
    }

    /// Mirrors `QVLCTools::restoreWidgetPosition(p_intf, key, widget, defaultSize)`.
    pub fn restore_widget_position(&self, key: &str, default_size: WidgetGeometry) -> WidgetGeometry {
        self.saved_widget_position(key).unwrap_or(default_size)
    }

    /// Mirrors `QVLCTools::saveWidgetPosition(p_intf, key, widget)`.
    pub fn save_widget_position(&self, key: &str, geometry: WidgetGeometry) {
        if let Ok(mut guard) = self.widget_positions.lock() {
            guard.insert(key.to_string(), geometry);
        }
    }

    /// Returns the last saved widget geometry for `key`, if any.
    pub fn saved_widget_position(&self, key: &str) -> Option<WidgetGeometry> {
        self.widget_positions
            .lock()
            .ok()
            .and_then(|guard| guard.get(key).copied())
    }
}

/// Model contract corresponding to `MLPlaylistListModel` operations used by `PlaylistsDialog`.
pub trait PlaylistModelBackend {
    /// Sets the playlist type filter (`setPlaylistType`).
    fn set_playlist_type(&mut self, playlist_type: PlaylistType);

    /// Returns the active playlist type filter.
    fn playlist_type(&self) -> PlaylistType;

    /// Attaches or detaches the media library (`setMl`).
    fn set_media_library_attached(&mut self, attached: bool);

    /// Returns whether the media library has been attached to the model.
    fn is_media_library_attached(&self) -> bool;

    /// Returns the number of rows exposed to the tree view.
    fn row_count(&self) -> usize;

    /// Resolves the `MLItemId` for a tree view row (`getItemId(index.row())`).
    fn get_item_id(&self, row: usize) -> Option<MlItemId>;

    /// Appends media IDs to an existing playlist (`append(playlistId, m_ids)`).
    fn append(&mut self, playlist_id: MlItemId, ids: &[VlcValue]) -> VlcResult<()>;

    /// Creates a new playlist initialized with media IDs (`create(text, m_ids)`).
    fn create(&mut self, name: &str, ids: &[VlcValue]) -> VlcResult<()>;

    /// Returns whether an asynchronous media-library transaction is in flight (`transactionPending()`).
    fn transaction_pending(&self) -> bool;
}

/// Stored playlist entry in [`InMemoryPlaylistModel`].
#[derive(Debug, Clone, PartialEq)]
pub struct PlaylistRecord {
    pub id: MlItemId,
    pub name: String,
    pub items: Vec<VlcValue>,
}

/// Pure-Rust in-memory implementation of [`PlaylistModelBackend`].
#[derive(Debug, Clone, Default)]
pub struct InMemoryPlaylistModel {
    playlists: Vec<PlaylistRecord>,
    next_id: i64,
    playlist_type: PlaylistType,
    media_library_attached: bool,
    async_transactions: bool,
    pending_transaction: bool,
}

impl InMemoryPlaylistModel {
    /// Creates an empty synchronous playlist model.
    pub fn new() -> Self {
        Self {
            playlists: Vec::new(),
            next_id: 1,
            playlist_type: PlaylistType::All,
            media_library_attached: false,
            async_transactions: false,
            pending_transaction: false,
        }
    }

    /// Configures whether `append` and `create` leave `transaction_pending() == true`
    /// until [`Self::complete_transaction`] is called.
    pub fn with_async_transactions(mut self, enabled: bool) -> Self {
        self.async_transactions = enabled;
        self
    }

    /// Pre-populates an existing playlist and returns its assigned [`MlItemId`].
    pub fn insert_existing(&mut self, name: impl Into<String>, items: Vec<VlcValue>) -> MlItemId {
        let id = MlItemId::new(self.next_id);
        self.next_id += 1;
        self.playlists.push(PlaylistRecord {
            id,
            name: name.into(),
            items,
        });
        id
    }

    /// Returns all playlists currently stored in the model.
    pub fn playlists(&self) -> &[PlaylistRecord] {
        &self.playlists
    }

    /// Marks the active asynchronous transaction as finished.
    pub fn complete_transaction(&mut self) {
        self.pending_transaction = false;
    }
}

impl PlaylistModelBackend for InMemoryPlaylistModel {
    fn set_playlist_type(&mut self, playlist_type: PlaylistType) {
        self.playlist_type = playlist_type;
    }

    fn playlist_type(&self) -> PlaylistType {
        self.playlist_type
    }

    fn set_media_library_attached(&mut self, attached: bool) {
        self.media_library_attached = attached;
    }

    fn is_media_library_attached(&self) -> bool {
        self.media_library_attached
    }

    fn row_count(&self) -> usize {
        self.playlists.len()
    }

    fn get_item_id(&self, row: usize) -> Option<MlItemId> {
        self.playlists.get(row).map(|p| p.id)
    }

    fn append(&mut self, playlist_id: MlItemId, ids: &[VlcValue]) -> VlcResult<()> {
        if !self.media_library_attached {
            return Err(VlcError::NoObj);
        }
        let target = self
            .playlists
            .iter_mut()
            .find(|p| p.id == playlist_id)
            .ok_or_else(|| VlcError::NotFound(format!("playlist id {}", playlist_id.id)))?;
        target.items.extend(ids.iter().cloned());
        if self.async_transactions {
            self.pending_transaction = true;
        }
        Ok(())
    }

    fn create(&mut self, name: &str, ids: &[VlcValue]) -> VlcResult<()> {
        if !self.media_library_attached {
            return Err(VlcError::NoObj);
        }
        if name.trim().is_empty() {
            return Err(VlcError::InvalidArg("playlist name must not be blank".into()));
        }
        let id = MlItemId::new(self.next_id);
        self.next_id += 1;
        self.playlists.push(PlaylistRecord {
            id,
            name: name.to_string(),
            items: ids.to_vec(),
        });
        if self.async_transactions {
            self.pending_transaction = true;
        }
        Ok(())
    }

    fn transaction_pending(&self) -> bool {
        self.pending_transaction
    }
}

/// Formats the media count footer label matching `qtr("%1 Media").arg(m_ids.count())`.
pub fn format_media_count_label(count: usize) -> String {
    format!("{count} Media")
}

/// State machine and UI controller porting `PlaylistsDialog` from `playlists.cpp`.
#[derive(Debug)]
pub struct PlaylistsDialog<M: PlaylistModelBackend = InMemoryPlaylistModel> {
    ids: Vec<VlcValue>,
    model: M,
    selected_row: Option<usize>,
    line_edit: String,
    media_count_label: String,
    ok_enabled: bool,
    window_role: &'static str,
    window_title: &'static str,
    group_title: &'static str,
    new_playlist_label: &'static str,
    opacity: f32,
    geometry: WidgetGeometry,
    visibility: DialogVisibility,
    awaiting_transaction: bool,
    widget_positions: Arc<Mutex<HashMap<String, WidgetGeometry>>>,
}

impl<M: PlaylistModelBackend> PlaylistsDialog<M> {
    /// Constructs a new `PlaylistsDialog`, validating media-library presence and non-empty media,
    /// initializing the model, and restoring the saved widget geometry.
    pub fn new(
        ctx: &QtIntfContext,
        media: Vec<VlcValue>,
        playlist_type: PlaylistType,
        mut model: M,
    ) -> VlcResult<Self> {
        if !ctx.has_media_library {
            return Err(VlcError::Unsupported(
                "PlaylistsDialog requires an active media library".into(),
            ));
        }
        if media.is_empty() {
            return Err(VlcError::InvalidArg(
                "PlaylistsDialog requires at least one media item".into(),
            ));
        }

        let opacity = ctx.inherit_float(PLAYLISTS_OPACITY_VAR, PLAYLISTS_DEFAULT_OPACITY);
        let geometry = ctx.restore_widget_position(PLAYLISTS_SETTINGS_KEY, WidgetGeometry::default());

        model.set_playlist_type(playlist_type);
        model.set_media_library_attached(true);

        let media_count_label = format_media_count_label(media.len());

        Ok(Self {
            ids: media,
            model,
            selected_row: None,
            line_edit: String::new(),
            media_count_label,
            ok_enabled: false,
            window_role: PLAYLISTS_WINDOW_ROLE,
            window_title: PLAYLISTS_WINDOW_TITLE,
            group_title: PLAYLISTS_GROUP_TITLE,
            new_playlist_label: PLAYLISTS_NEW_LABEL,
            opacity,
            geometry,
            visibility: DialogVisibility::Visible,
            awaiting_transaction: false,
            widget_positions: Arc::clone(&ctx.widget_positions),
        })
    }

    /// Slot `onClicked`: clears the new-playlist line edit, selects `row`, and enables the OK button.
    pub fn on_clicked(&mut self, row: usize) {
        // NOTE: We clear the lineEdit when the list is selected.
        self.line_edit.clear();
        self.selected_row = Some(row);
        self.ok_enabled = true;
    }

    /// Slot `onDoubleClicked`: forwards to `accept()` only if the OK button is enabled.
    pub fn on_double_clicked(&mut self) -> VlcResult<DialogOutcome> {
        if !self.ok_enabled {
            return Ok(DialogOutcome::NoOp);
        }
        self.accept()
    }

    /// Slot `onTextEdited`: clears any tree selection and enables OK iff the trimmed text is non-empty.
    pub fn on_text_edited(&mut self, text: impl Into<String>) {
        // NOTE: We clear the list selection when we edit the 'new playlist' field.
        self.line_edit = text.into();
        self.selected_row = None;
        self.ok_enabled = !self.line_edit.trim().is_empty();
    }

    /// Slot `accept`: appends to the selected playlist or creates a new playlist, then hides while
    /// awaiting an async transaction or accepts immediately if synchronous.
    pub fn accept(&mut self) -> VlcResult<DialogOutcome> {
        if self.line_edit.is_empty() {
            let Some(row) = self.selected_row else {
                return Ok(DialogOutcome::Ignored);
            };
            if row >= self.model.row_count() {
                return Ok(DialogOutcome::Ignored);
            }
            let Some(playlist_id) = self.model.get_item_id(row) else {
                return Ok(DialogOutcome::Ignored);
            };
            if !playlist_id.is_valid() {
                return Ok(DialogOutcome::Ignored);
            }
            self.model.append(playlist_id, &self.ids)?;
        } else {
            if self.line_edit.trim().is_empty() {
                return Ok(DialogOutcome::Ignored);
            }
            self.model.create(&self.line_edit, &self.ids)?;
        }

        // Model may be asynchronous; hide the dialog and wait for transaction completion.
        if self.model.transaction_pending() {
            self.visibility = DialogVisibility::Hidden;
            self.awaiting_transaction = true;
            Ok(DialogOutcome::PendingTransaction)
        } else {
            self.awaiting_transaction = false;
            self.visibility = DialogVisibility::Accepted;
            Ok(DialogOutcome::Accepted)
        }
    }

    /// Handles `MLPlaylistListModel::transactionPendingChanged(bool)` using single-shot semantics.
    pub fn on_transaction_pending_changed(&mut self, pending: bool) -> DialogOutcome {
        if !self.awaiting_transaction {
            return DialogOutcome::NoOp;
        }
        if !pending {
            self.awaiting_transaction = false;
            self.visibility = DialogVisibility::Accepted;
            DialogOutcome::Accepted
        } else {
            DialogOutcome::PendingTransaction
        }
    }

    /// Slot `reject`: cancels any pending acceptance state and marks the dialog rejected.
    pub fn reject(&mut self) {
        self.awaiting_transaction = false;
        self.visibility = DialogVisibility::Rejected;
    }

    /// Updates the current widget geometry (e.g. upon user resize).
    pub fn set_geometry(&mut self, geometry: WidgetGeometry) {
        self.geometry = geometry;
    }

    pub fn ids(&self) -> &[VlcValue] {
        &self.ids
    }

    pub fn model(&self) -> &M {
        &self.model
    }

    pub fn model_mut(&mut self) -> &mut M {
        &mut self.model
    }

    pub fn selected_row(&self) -> Option<usize> {
        self.selected_row
    }

    pub fn line_edit(&self) -> &str {
        &self.line_edit
    }

    pub fn media_count_label(&self) -> &str {
        &self.media_count_label
    }

    pub fn is_ok_enabled(&self) -> bool {
        self.ok_enabled
    }

    pub fn window_role(&self) -> &'static str {
        self.window_role
    }

    pub fn window_title(&self) -> &'static str {
        self.window_title
    }

    pub fn group_title(&self) -> &'static str {
        self.group_title
    }

    pub fn new_playlist_label(&self) -> &'static str {
        self.new_playlist_label
    }

    pub fn opacity(&self) -> f32 {
        self.opacity
    }

    pub fn geometry(&self) -> WidgetGeometry {
        self.geometry
    }

    pub fn visibility(&self) -> DialogVisibility {
        self.visibility
    }

    pub fn is_awaiting_transaction(&self) -> bool {
        self.awaiting_transaction
    }
}

impl<M: PlaylistModelBackend> Drop for PlaylistsDialog<M> {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.widget_positions.lock() {
            guard.insert(PLAYLISTS_SETTINGS_KEY.to_string(), self.geometry);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_media() -> Vec<VlcValue> {
        vec![
            VlcValue::String("file:///music/track1.flac".to_string()),
            VlcValue::String("file:///music/track2.flac".to_string()),
        ]
    }

    #[test]
    fn constructor_validates_preconditions_and_restores_defaults() {
        let no_ml = QtIntfContext::new(false);
        assert!(matches!(
            PlaylistsDialog::new(&no_ml, sample_media(), PlaylistType::All, InMemoryPlaylistModel::new()),
            Err(VlcError::Unsupported(_))
        ));

        let ctx = QtIntfContext::new(true).with_float_var(PLAYLISTS_OPACITY_VAR, 0.85);
        assert!(matches!(
            PlaylistsDialog::new(&ctx, Vec::new(), PlaylistType::All, InMemoryPlaylistModel::new()),
            Err(VlcError::InvalidArg(_))
        ));

        let dialog = PlaylistsDialog::new(
            &ctx,
            sample_media(),
            PlaylistType::Audio,
            InMemoryPlaylistModel::new(),
        )
        .expect("dialog should initialize");

        assert_eq!(dialog.window_role(), PLAYLISTS_WINDOW_ROLE);
        assert_eq!(dialog.window_title(), PLAYLISTS_WINDOW_TITLE);
        assert_eq!(dialog.media_count_label(), "2 Media");
        assert_eq!(dialog.opacity(), 0.85);
        assert_eq!(dialog.geometry(), WidgetGeometry::new(320, 320));
        assert!(!dialog.is_ok_enabled());
        assert_eq!(dialog.visibility(), DialogVisibility::Visible);
        assert_eq!(dialog.model().playlist_type(), PlaylistType::Audio);
        assert!(dialog.model().is_media_library_attached());
    }

    #[test]
    fn selection_and_text_edit_mutual_exclusion() {
        let ctx = QtIntfContext::new(true);
        let mut model = InMemoryPlaylistModel::new();
        model.insert_existing("Mix", Vec::new());

        let mut dialog =
            PlaylistsDialog::new(&ctx, sample_media(), PlaylistType::All, model).unwrap();

        dialog.on_text_edited("   ");
        assert!(!dialog.is_ok_enabled());
        assert_eq!(dialog.selected_row(), None);

        dialog.on_text_edited("Roadtrip");
        assert!(dialog.is_ok_enabled());
        assert_eq!(dialog.selected_row(), None);

        dialog.on_clicked(0);
        assert_eq!(dialog.line_edit(), "");
        assert_eq!(dialog.selected_row(), Some(0));
        assert!(dialog.is_ok_enabled());

        dialog.on_text_edited("Chill");
        assert_eq!(dialog.selected_row(), None);
        assert!(dialog.is_ok_enabled());
    }

    #[test]
    fn accept_appends_to_selected_and_creates_new_playlist() {
        let ctx = QtIntfContext::new(true);
        let mut model = InMemoryPlaylistModel::new();
        let existing_id = model.insert_existing(
            "Existing",
            vec![VlcValue::String("file:///music/intro.flac".to_string())],
        );

        let mut dialog =
            PlaylistsDialog::new(&ctx, sample_media(), PlaylistType::All, model).unwrap();

        assert_eq!(dialog.on_double_clicked().unwrap(), DialogOutcome::NoOp);

        dialog.on_clicked(0);
        assert_eq!(dialog.on_double_clicked().unwrap(), DialogOutcome::Accepted);
        assert_eq!(dialog.visibility(), DialogVisibility::Accepted);
        assert_eq!(dialog.model().playlists()[0].id, existing_id);
        assert_eq!(dialog.model().playlists()[0].items.len(), 3);

        dialog.on_text_edited("   \t ");
        assert_eq!(dialog.accept().unwrap(), DialogOutcome::Ignored);

        dialog.on_text_edited("Favorites");
        assert_eq!(dialog.accept().unwrap(), DialogOutcome::Accepted);
        assert_eq!(dialog.model().playlists().len(), 2);
        assert_eq!(dialog.model().playlists()[1].name, "Favorites");
        assert_eq!(dialog.model().playlists()[1].items.len(), 2);
    }

    #[test]
    fn async_transaction_hides_and_accepts_once_completed() {
        let ctx = QtIntfContext::new(true);
        let model = InMemoryPlaylistModel::new().with_async_transactions(true);
        let mut dialog =
            PlaylistsDialog::new(&ctx, sample_media(), PlaylistType::Video, model).unwrap();

        dialog.on_text_edited("Watch Later");
        assert_eq!(dialog.accept().unwrap(), DialogOutcome::PendingTransaction);
        assert_eq!(dialog.visibility(), DialogVisibility::Hidden);
        assert!(dialog.is_awaiting_transaction());

        assert_eq!(
            dialog.on_transaction_pending_changed(true),
            DialogOutcome::PendingTransaction
        );
        assert_eq!(dialog.visibility(), DialogVisibility::Hidden);

        dialog.model_mut().complete_transaction();
        assert_eq!(
            dialog.on_transaction_pending_changed(false),
            DialogOutcome::Accepted
        );
        assert_eq!(dialog.visibility(), DialogVisibility::Accepted);
        assert!(!dialog.is_awaiting_transaction());

        // Single-shot connection semantics: repeated emission is a no-op.
        assert_eq!(
            dialog.on_transaction_pending_changed(false),
            DialogOutcome::NoOp
        );
    }

    #[test]
    fn drop_persists_widget_geometry_and_reject_updates_state() {
        let ctx = QtIntfContext::new(true);
        {
            let mut dialog = PlaylistsDialog::new(
                &ctx,
                sample_media(),
                PlaylistType::All,
                InMemoryPlaylistModel::new(),
            )
            .unwrap();
            dialog.set_geometry(WidgetGeometry::new(480, 640));
            dialog.reject();
            assert_eq!(dialog.visibility(), DialogVisibility::Rejected);
        }

        assert_eq!(
            ctx.saved_widget_position(PLAYLISTS_SETTINGS_KEY),
            Some(WidgetGeometry::new(480, 640))
        );

        let reopened = PlaylistsDialog::new(
            &ctx,
            sample_media(),
            PlaylistType::All,
            InMemoryPlaylistModel::new(),
        )
        .unwrap();
        assert_eq!(reopened.geometry(), WidgetGeometry::new(480, 640));
    }
}
