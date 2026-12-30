//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/widgets/native/interface_widgets.cpp`
//! (and its companion declarations in `modules/gui/qt/widgets/native/interface_widgets.hpp`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2006-2010 the VideoLAN team
//! - Upstream file license: GPL-2.0-or-later (videolan/vlc Qt interface; project
//!   provenance: LGPL-2.1-or-later / GPL-2.0-or-later).

use crate::prelude::*;

/// Minimum width (in logical pixels) set by `CoverArtLabel::CoverArtLabel`.
pub const COVER_ART_MIN_WIDTH: i32 = 128;

/// Minimum height (in logical pixels) set by `CoverArtLabel::CoverArtLabel`.
pub const COVER_ART_MIN_HEIGHT: i32 = 128;

/// Qt resource path used when cover art is empty or fails to load.
pub const NO_ART_PLACEHOLDER_PATH: &str = ":/placeholder/noart.png";

/// Context action label for requesting remote cover art download.
pub const ACTION_DOWNLOAD_COVER_ART: &str = "Download cover art";

/// Context action label for selecting cover art from a local image file.
pub const ACTION_ADD_COVER_ART_FROM_FILE: &str = "Add cover art from file";

/// File dialog title used by `CoverArtLabel::setArtFromFile`.
pub const CHOOSE_COVER_ART_TITLE: &str = "Choose Cover Art";

/// File dialog image filter used by `CoverArtLabel::setArtFromFile`.
pub const CHOOSE_COVER_ART_FILTER: &str = "Image Files (*.gif *.jpg *.jpeg *.png)";

/// Label alignment flags mirroring `Qt::AlignmentFlag`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Alignment {
    #[default]
    Center,
    Left,
    Right,
    Top,
    Bottom,
}

/// Context menu policy mirroring `Qt::ContextMenuPolicy`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ContextMenuPolicy {
    #[default]
    NoContextMenu,
    ActionsContextMenu,
}

/// Aspect ratio scaling policy mirroring `Qt::AspectRatioMode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AspectRatioMode {
    IgnoreAspectRatio,
    KeepAspectRatio,
    #[default]
    KeepAspectRatioByExpanding,
}

/// Pixmap scaling filter mirroring `Qt::TransformationMode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TransformationMode {
    FastTransformation,
    #[default]
    SmoothTransformation,
}

/// Semantic slot binding for actions registered on [`CoverArtLabel`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CoverArtActionKind {
    DownloadCoverArt,
    AddCoverArtFromFile,
}

/// Menu action attached to [`CoverArtLabel`], mirroring `QAction`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CoverArtAction {
    pub text: String,
    pub kind: CoverArtActionKind,
}

impl CoverArtAction {
    /// Creates a new [`CoverArtAction`] with display text and slot binding.
    pub fn new(text: impl Into<String>, kind: CoverArtActionKind) -> Self {
        Self {
            text: text.into(),
            kind,
        }
    }
}

/// Shared reference to an input item (`SharedInputItem` / `input_item_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedInputItem {
    pub id: u64,
    pub uri: String,
    pub meta: VlcMeta,
    pub updated_at: VlcTick,
}

impl SharedInputItem {
    /// Creates a new [`SharedInputItem`] with an identity `id` and `uri`.
    pub fn new(id: u64, uri: impl Into<String>) -> Self {
        Self {
            id,
            uri: uri.into(),
            meta: VlcMeta::new(),
            updated_at: VLC_TICK_INVALID,
        }
    }

    /// Creates a [`SharedInputItem`] with initial metadata.
    pub fn with_meta(id: u64, uri: impl Into<String>, meta: VlcMeta) -> Self {
        Self {
            id,
            uri: uri.into(),
            meta,
            updated_at: VLC_TICK_INVALID,
        }
    }
}

/// Minimal URL wrapper mirroring the `QUrl` operations used in `setArtFromFile`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CoverArtUrl {
    raw: String,
}

impl CoverArtUrl {
    /// Constructs a [`CoverArtUrl`] from a string (`""` represents an empty `QUrl`).
    pub fn new(raw: impl Into<String>) -> Self {
        Self { raw: raw.into() }
    }

    /// Returns `true` when the URL is empty (`QUrl::isEmpty`).
    pub fn is_empty(&self) -> bool {
        self.raw.is_empty()
    }

    /// Returns the full URL string (`QUrl::toString`).
    pub fn to_url_string(&self) -> String {
        self.raw.clone()
    }

    /// Converts a `file://` URL to a local filesystem path (`QUrl::toLocalFile`).
    ///
    /// - `file:///C:/dir/art.png` -> `C:/dir/art.png` (Windows drive letter)
    /// - `file:///tmp/art.png` -> `/tmp/art.png` (POSIX root path)
    /// - `file://localhost/tmp/art.png` -> `/tmp/art.png`
    /// - Non-`file://` remote schemes (e.g., `https://...`) return an empty string,
    ///   matching Qt's `QUrl::toLocalFile()`.
    /// - Plain paths without a scheme are returned verbatim.
    pub fn to_local_file(&self) -> String {
        if self.raw.is_empty() {
            return String::new();
        }
        if let Some(rest) = self.raw.strip_prefix("file://") {
            let path = rest.strip_prefix("localhost").unwrap_or(rest);
            // Windows drive path form: `/C:/...` -> `C:/...`
            let bytes = path.as_bytes();
            if bytes.len() >= 3
                && bytes[0] == b'/'
                && bytes[1].is_ascii_alphabetic()
                && bytes[2] == b':'
            {
                return path[1..].to_owned();
            }
            return path.to_owned();
        }
        if self.raw.contains("://") {
            return String::new();
        }
        self.raw.clone()
    }
}

/// Pure-Rust representation of `QPixmap` state held by [`CoverArtLabel`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverPixmap {
    pub source: String,
    pub width: i32,
    pub height: i32,
    pub is_placeholder: bool,
    pub aspect_mode: Option<AspectRatioMode>,
    pub transform_mode: Option<TransformationMode>,
}

impl Default for CoverPixmap {
    fn default() -> Self {
        Self::placeholder()
    }
}

impl CoverPixmap {
    /// Creates the default placeholder pixmap (`QPixmap(":/placeholder/noart.png")`).
    pub fn placeholder() -> Self {
        Self {
            source: NO_ART_PLACEHOLDER_PATH.to_owned(),
            width: COVER_ART_MIN_WIDTH,
            height: COVER_ART_MIN_HEIGHT,
            is_placeholder: true,
            aspect_mode: None,
            transform_mode: None,
        }
    }

    /// Creates a loaded pixmap from `source` with intrinsic dimensions.
    pub fn loaded(source: impl Into<String>, width: i32, height: i32) -> Self {
        Self {
            source: source.into(),
            width,
            height,
            is_placeholder: false,
            aspect_mode: None,
            transform_mode: None,
        }
    }

    /// Scales the pixmap to `(target_w, target_h)` using the requested aspect and
    /// transformation modes, mirroring `QPixmap::scaled`.
    pub fn scaled(
        &self,
        target_w: i32,
        target_h: i32,
        aspect_mode: AspectRatioMode,
        transform_mode: TransformationMode,
    ) -> Self {
        let (out_w, out_h) = match aspect_mode {
            AspectRatioMode::IgnoreAspectRatio => (target_w.max(0), target_h.max(0)),
            AspectRatioMode::KeepAspectRatio | AspectRatioMode::KeepAspectRatioByExpanding => {
                if self.width <= 0 || self.height <= 0 || target_w <= 0 || target_h <= 0 {
                    (target_w.max(0), target_h.max(0))
                } else {
                    let w = self.width as f64;
                    let h = self.height as f64;
                    let tw = target_w as f64;
                    let th = target_h as f64;
                    let scale = match aspect_mode {
                        AspectRatioMode::KeepAspectRatio => (tw / w).min(th / h),
                        AspectRatioMode::KeepAspectRatioByExpanding => (tw / w).max(th / h),
                        AspectRatioMode::IgnoreAspectRatio => unreachable!(),
                    };
                    (
                        (w * scale).round() as i32,
                        (h * scale).round() as i32,
                    )
                }
            }
        };

        Self {
            source: self.source.clone(),
            width: out_w,
            height: out_h,
            is_placeholder: self.is_placeholder,
            aspect_mode: Some(aspect_mode),
            transform_mode: Some(transform_mode),
        }
    }
}

/// Mouse double-click event passed to [`CoverArtLabel::mouse_double_click_event`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MouseEvent {
    pub x: i32,
    pub y: i32,
    pub accepted: bool,
}

impl MouseEvent {
    /// Creates an unaccepted mouse event at `(x, y)`.
    pub const fn new(x: i32, y: i32) -> Self {
        Self {
            x,
            y,
            accepted: false,
        }
    }

    /// Marks the event as accepted (`QMouseEvent::accept`).
    pub fn accept(&mut self) {
        self.accepted = true;
    }
}

/// Abstraction over the Qt/VLC singletons (`THEMIM`, `THEDP`, `qt_intf_t`,
/// `QFileDialog`, and `QPixmap::load`) needed by [`CoverArtLabel`].
pub trait CoverArtHost {
    /// Returns the currently active input item (`THEMIM->getInput()`).
    fn current_input(&self) -> Option<SharedInputItem>;

    /// Resolves the decoded cover art URL/path for `item` (`THEMIM->decodeArtURL`).
    fn decode_art_url(&self, item: &SharedInputItem) -> String;

    /// Requests asynchronous cover art download for `item` (`THEMIM->requestArtUpdate`).
    fn request_art_update(&mut self, item: &SharedInputItem);

    /// Opens the media information dialog (`THEDP->mediaInfoDialog`).
    fn open_media_info_dialog(&mut self);

    /// Returns the interface's remembered file dialog path (`p_intf->p_mi->getDialogFilePath`).
    fn dialog_file_path(&self) -> String;

    /// Prompts the user to pick an image URL (`QFileDialog::getOpenFileUrl`).
    fn open_cover_art_file_dialog(
        &mut self,
        caption: &str,
        dir: &str,
        filter: &str,
    ) -> CoverArtUrl;

    /// Attempts to load a pixmap from `path_or_url` (`QPixmap::load`).
    fn load_pixmap(&mut self, path_or_url: &str) -> Option<CoverPixmap>;
}

/// Recorded file dialog invocation for verification in tests or headless adapters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDialogRequest {
    pub caption: String,
    pub dir: String,
    pub filter: String,
}

/// Deterministic in-memory [`CoverArtHost`] implementation for headless runs and unit tests.
#[derive(Debug, Clone, Default)]
pub struct RecordedCoverArtHost {
    pub active_input: Option<SharedInputItem>,
    pub decoded_urls: std::collections::HashMap<u64, String>,
    pub loadable_pixmaps: std::collections::HashMap<String, (i32, i32)>,
    pub default_dialog_dir: String,
    pub next_file_dialog_url: CoverArtUrl,
    pub art_update_requests: Vec<u64>,
    pub media_info_dialog_calls: u64,
    pub file_dialog_requests: Vec<FileDialogRequest>,
    pub load_attempts: Vec<String>,
}

impl RecordedCoverArtHost {
    /// Creates an empty [`RecordedCoverArtHost`].
    pub fn new() -> Self {
        Self::default()
    }
}

impl CoverArtHost for RecordedCoverArtHost {
    fn current_input(&self) -> Option<SharedInputItem> {
        self.active_input.clone()
    }

    fn decode_art_url(&self, item: &SharedInputItem) -> String {
        if let Some(url) = self.decoded_urls.get(&item.id) {
            return url.clone();
        }
        item.meta.get("artwork_url").unwrap_or_default().to_owned()
    }

    fn request_art_update(&mut self, item: &SharedInputItem) {
        self.art_update_requests.push(item.id);
    }

    fn open_media_info_dialog(&mut self) {
        self.media_info_dialog_calls = self.media_info_dialog_calls.saturating_add(1);
    }

    fn dialog_file_path(&self) -> String {
        self.default_dialog_dir.clone()
    }

    fn open_cover_art_file_dialog(
        &mut self,
        caption: &str,
        dir: &str,
        filter: &str,
    ) -> CoverArtUrl {
        self.file_dialog_requests.push(FileDialogRequest {
            caption: caption.to_owned(),
            dir: dir.to_owned(),
            filter: filter.to_owned(),
        });
        self.next_file_dialog_url.clone()
    }

    fn load_pixmap(&mut self, path_or_url: &str) -> Option<CoverPixmap> {
        self.load_attempts.push(path_or_url.to_owned());
        self.loadable_pixmaps
            .get(path_or_url)
            .map(|&(w, h)| CoverPixmap::loaded(path_or_url, w, h))
    }
}

/// Custom cover art label widget ported from `CoverArtLabel`.
///
/// Displays the current media item's cover art scaled to at least `128x128`,
/// falls back to `:/placeholder/noart.png`, exposes context-menu actions when
/// an input item is attached, emits `artSelected` / `editing` signals on user
/// file selection, and opens the media info dialog on double-click when no
/// item is active outside of `MetaPanel`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverArtLabel {
    minimum_width: i32,
    minimum_height: i32,
    scaled_contents: bool,
    alignment: Alignment,
    context_menu_policy: ContextMenuPolicy,
    actions: Vec<CoverArtAction>,
    p_item: Option<SharedInputItem>,
    pixmap: CoverPixmap,
    in_meta_panel: bool,
    art_selected_signals: Vec<String>,
    editing_signal_count: u64,
}

impl CoverArtLabel {
    /// Constructs a new [`CoverArtLabel`] attached to `host`, mirroring
    /// `CoverArtLabel::CoverArtLabel(QWidget *parent, qt_intf_t *_p_i)`.
    pub fn new<H: CoverArtHost>(host: &mut H, in_meta_panel: bool) -> Self {
        let mut label = Self {
            minimum_width: COVER_ART_MIN_WIDTH,
            minimum_height: COVER_ART_MIN_HEIGHT,
            scaled_contents: false,
            alignment: Alignment::Center,
            context_menu_policy: ContextMenuPolicy::NoContextMenu,
            actions: Vec::new(),
            p_item: None,
            pixmap: CoverPixmap::placeholder(),
            in_meta_panel,
            art_selected_signals: Vec::new(),
            editing_signal_count: 0,
        };

        label.add_action(CoverArtAction::new(
            ACTION_DOWNLOAD_COVER_ART,
            CoverArtActionKind::DownloadCoverArt,
        ));
        label.add_action(CoverArtAction::new(
            ACTION_ADD_COVER_ART_FROM_FILE,
            CoverArtActionKind::AddCoverArtFromFile,
        ));

        let initial_item = host.current_input();
        label.set_item(host, initial_item);
        if label.p_item.is_none() {
            label.refresh_art_update(host);
        }

        label
    }

    /// Returns the minimum widget width (`128`).
    pub const fn minimum_width(&self) -> i32 {
        self.minimum_width
    }

    /// Returns the minimum widget height (`128`).
    pub const fn minimum_height(&self) -> i32 {
        self.minimum_height
    }

    /// Sets the minimum widget width (`QWidget::setMinimumWidth`).
    pub fn set_minimum_width(&mut self, width: i32) {
        self.minimum_width = width;
    }

    /// Sets the minimum widget height (`QWidget::setMinimumHeight`).
    pub fn set_minimum_height(&mut self, height: i32) {
        self.minimum_height = height;
    }

    /// Returns whether `QLabel::scaledContents` is enabled (`false` by default).
    pub const fn has_scaled_contents(&self) -> bool {
        self.scaled_contents
    }

    /// Sets `QLabel::scaledContents`.
    pub fn set_scaled_contents(&mut self, scaled: bool) {
        self.scaled_contents = scaled;
    }

    /// Returns the label alignment (`Alignment::Center`).
    pub const fn alignment(&self) -> Alignment {
        self.alignment
    }

    /// Returns the active context menu policy.
    pub const fn context_menu_policy(&self) -> ContextMenuPolicy {
        self.context_menu_policy
    }

    /// Returns the registered context actions.
    pub fn actions(&self) -> &[CoverArtAction] {
        &self.actions
    }

    /// Appends a context action (`QWidget::addAction`).
    pub fn add_action(&mut self, action: CoverArtAction) {
        self.actions.push(action);
    }

    /// Removes the action at `index` (`QWidget::removeAction`).
    pub fn remove_action(&mut self, index: usize) -> Option<CoverArtAction> {
        if index < self.actions.len() {
            Some(self.actions.remove(index))
        } else {
            None
        }
    }

    /// Removes all registered actions, matching `CoverArtLabel::~CoverArtLabel`.
    pub fn teardown(&mut self) {
        while !self.actions.is_empty() {
            let last = self.actions.len() - 1;
            self.remove_action(last);
        }
    }

    /// Returns the currently bound input item, if any.
    pub const fn item(&self) -> Option<&SharedInputItem> {
        self.p_item.as_ref()
    }

    /// Returns the currently displayed pixmap (`QLabel::pixmap`).
    pub const fn pixmap(&self) -> &CoverPixmap {
        &self.pixmap
    }

    /// Returns whether this widget is hosted inside a `MetaPanel` window.
    pub const fn is_in_meta_panel(&self) -> bool {
        self.in_meta_panel
    }

    /// Sets whether this widget is hosted inside a `MetaPanel` window.
    pub fn set_in_meta_panel(&mut self, in_meta_panel: bool) {
        self.in_meta_panel = in_meta_panel;
    }

    /// Returns all URLs emitted via `artSelected(const QString&)`.
    pub fn art_selected_signals(&self) -> &[String] {
        &self.art_selected_signals
    }

    /// Returns how many times `editing()` has been emitted.
    pub const fn editing_signal_count(&self) -> u64 {
        self.editing_signal_count
    }

    /// Binds a new input item (`CoverArtLabel::setItem`).
    ///
    /// When the incoming item matches `p_item`, refreshes the displayed art and
    /// returns immediately. Otherwise updates `p_item`, toggles
    /// [`ContextMenuPolicy::ActionsContextMenu`] vs [`ContextMenuPolicy::NoContextMenu`],
    /// and refreshes the displayed art.
    pub fn set_item<H: CoverArtHost>(&mut self, host: &mut H, item: Option<SharedInputItem>) {
        if item == self.p_item {
            self.refresh_art_update(host);
            return;
        }

        self.p_item = item;

        if self.p_item.is_some() {
            self.context_menu_policy = ContextMenuPolicy::ActionsContextMenu;
        } else {
            self.context_menu_policy = ContextMenuPolicy::NoContextMenu;
        }

        self.refresh_art_update(host);
    }

    /// Handles double-click events (`CoverArtLabel::mouseDoubleClickEvent`).
    ///
    /// Opens the media info dialog only when no input item is active and the
    /// parent window is not a `MetaPanel`, and always accepts `event`.
    pub fn mouse_double_click_event<H: CoverArtHost>(
        &self,
        host: &mut H,
        event: &mut MouseEvent,
    ) {
        if self.p_item.is_none() && !self.in_meta_panel {
            host.open_media_info_dialog();
        }
        event.accept();
    }

    /// Updates the displayed pixmap from `url` (`CoverArtLabel::showArtUpdate(const QString&)`).
    ///
    /// If `url` is non-empty and loads via `host.load_pixmap`, scales it to
    /// `(minimum_width, minimum_height)` with [`AspectRatioMode::KeepAspectRatioByExpanding`]
    /// and [`TransformationMode::SmoothTransformation`]; otherwise displays
    /// `:/placeholder/noart.png`.
    pub fn show_art_update<H: CoverArtHost>(&mut self, host: &mut H, url: &str) {
        let pix = if !url.is_empty() {
            if let Some(loaded) = host.load_pixmap(url) {
                loaded.scaled(
                    self.minimum_width,
                    self.minimum_height,
                    AspectRatioMode::KeepAspectRatioByExpanding,
                    TransformationMode::SmoothTransformation,
                )
            } else {
                CoverPixmap::placeholder()
            }
        } else {
            CoverPixmap::placeholder()
        };
        self.pixmap = pix;
    }

    /// Refreshes the displayed pixmap from the current `p_item`
    /// (`CoverArtLabel::showArtUpdate()`).
    pub fn refresh_art_update<H: CoverArtHost>(&mut self, host: &mut H) {
        let url = match &self.p_item {
            Some(item) => host.decode_art_url(item),
            None => String::new(),
        };
        self.show_art_update(host, &url);
    }

    /// Slot connected to `PlayerController::artChanged(QString)`.
    pub fn on_player_art_changed<H: CoverArtHost>(&mut self, host: &mut H, url: &str) {
        self.show_art_update(host, url);
    }

    /// Requests a cover art update for the active item (`CoverArtLabel::askForUpdate`).
    ///
    /// Returns [`VlcError::NoObj`] if no input item is currently bound (upstream
    /// C++ asserts `p_item`).
    pub fn ask_for_update<H: CoverArtHost>(&self, host: &mut H) -> VlcResult<()> {
        let item = self.p_item.as_ref().ok_or(VlcError::NoObj)?;
        host.request_art_update(item);
        Ok(())
    }

    /// Prompts the user to pick a cover art file and updates the label
    /// (`CoverArtLabel::setArtFromFile`).
    ///
    /// Returns `Ok(true)` if a non-empty URL was chosen (updating the pixmap and
    /// emitting `artSelected` and `editing`), `Ok(false)` if the dialog was
    /// cancelled, or [`VlcError::NoObj`] if no input item is bound.
    pub fn set_art_from_file<H: CoverArtHost>(&mut self, host: &mut H) -> VlcResult<bool> {
        if self.p_item.is_none() {
            return Err(VlcError::NoObj);
        }

        let dir = host.dialog_file_path();
        let file_url =
            host.open_cover_art_file_dialog(CHOOSE_COVER_ART_TITLE, &dir, CHOOSE_COVER_ART_FILTER);

        if file_url.is_empty() {
            return Ok(false);
        }

        let local_file = file_url.to_local_file();
        self.show_art_update(host, &local_file);
        self.art_selected_signals.push(file_url.to_url_string());
        self.editing_signal_count = self.editing_signal_count.saturating_add(1);
        Ok(true)
    }

    /// Clears the displayed cover art back to the placeholder (`CoverArtLabel::clear`).
    pub fn clear<H: CoverArtHost>(&mut self, host: &mut H) {
        self.show_art_update(host, "");
    }
}

impl Drop for CoverArtLabel {
    fn drop(&mut self) {
        self.teardown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_sets_defaults_actions_and_placeholder_when_empty() {
        let mut host = RecordedCoverArtHost::new();
        let label = CoverArtLabel::new(&mut host, false);

        assert_eq!(label.minimum_width(), 128);
        assert_eq!(label.minimum_height(), 128);
        assert!(!label.has_scaled_contents());
        assert_eq!(label.alignment(), Alignment::Center);
        assert_eq!(label.context_menu_policy(), ContextMenuPolicy::NoContextMenu);
        assert!(label.item().is_none());
        assert_eq!(label.actions().len(), 2);
        assert_eq!(label.actions()[0].text, ACTION_DOWNLOAD_COVER_ART);
        assert_eq!(
            label.actions()[0].kind,
            CoverArtActionKind::DownloadCoverArt
        );
        assert_eq!(label.actions()[1].text, ACTION_ADD_COVER_ART_FROM_FILE);
        assert_eq!(
            label.actions()[1].kind,
            CoverArtActionKind::AddCoverArtFromFile
        );
        assert!(label.pixmap().is_placeholder);
        assert_eq!(label.pixmap().source, NO_ART_PLACEHOLDER_PATH);
    }

    #[test]
    fn set_item_updates_context_menu_policy_and_scales_loaded_art() {
        let mut host = RecordedCoverArtHost::new();
        let item = SharedInputItem::new(7, "file:///media/song.flac");
        host.decoded_urls
            .insert(7, "/covers/album_256x128.png".to_owned());
        host.loadable_pixmaps
            .insert("/covers/album_256x128.png".to_owned(), (256, 128));

        let mut label = CoverArtLabel::new(&mut host, false);
        label.set_item(&mut host, Some(item.clone()));

        assert_eq!(
            label.context_menu_policy(),
            ContextMenuPolicy::ActionsContextMenu
        );
        assert_eq!(label.item(), Some(&item));
        assert!(!label.pixmap().is_placeholder);
        assert_eq!(label.pixmap().source, "/covers/album_256x128.png");
        // KeepAspectRatioByExpanding on 256x128 -> 128x128 scales by max(128/256, 128/128) = 1.0
        assert_eq!(label.pixmap().width, 256);
        assert_eq!(label.pixmap().height, 128);
        assert_eq!(
            label.pixmap().aspect_mode,
            Some(AspectRatioMode::KeepAspectRatioByExpanding)
        );
        assert_eq!(
            label.pixmap().transform_mode,
            Some(TransformationMode::SmoothTransformation)
        );

        // Clearing item reverts to NoContextMenu and placeholder
        label.set_item(&mut host, None);
        assert_eq!(label.context_menu_policy(), ContextMenuPolicy::NoContextMenu);
        assert!(label.pixmap().is_placeholder);
    }

    #[test]
    fn set_art_from_file_emits_signals_or_noops_on_cancel() {
        let mut host = RecordedCoverArtHost::new();
        host.active_input = Some(SharedInputItem::new(42, "file:///media/track.mp3"));
        host.default_dialog_dir = "C:/Music".to_owned();
        host.loadable_pixmaps
            .insert("C:/Music/cover.jpg".to_owned(), (300, 300));

        let mut label = CoverArtLabel::new(&mut host, false);

        // Cancelled dialog (empty URL) emits no signals
        host.next_file_dialog_url = CoverArtUrl::new("");
        assert_eq!(label.set_art_from_file(&mut host), Ok(false));
        assert!(label.art_selected_signals().is_empty());
        assert_eq!(label.editing_signal_count(), 0);
        assert_eq!(host.file_dialog_requests.len(), 1);
        assert_eq!(host.file_dialog_requests[0].dir, "C:/Music");

        // Chosen Windows file URL converts to local file and emits signals
        host.next_file_dialog_url = CoverArtUrl::new("file:///C:/Music/cover.jpg");
        assert_eq!(label.set_art_from_file(&mut host), Ok(true));
        assert_eq!(label.pixmap().source, "C:/Music/cover.jpg");
        assert!(!label.pixmap().is_placeholder);
        assert_eq!(label.pixmap().width, 128);
        assert_eq!(label.pixmap().height, 128);
        assert_eq!(
            label.art_selected_signals(),
            &["file:///C:/Music/cover.jpg".to_owned()]
        );
        assert_eq!(label.editing_signal_count(), 1);
    }

    #[test]
    fn double_click_opens_media_info_only_without_item_outside_meta_panel() {
        let mut host = RecordedCoverArtHost::new();
        let mut label = CoverArtLabel::new(&mut host, false);

        // No item & not in MetaPanel -> opens dialog and accepts event
        let mut ev1 = MouseEvent::new(10, 20);
        label.mouse_double_click_event(&mut host, &mut ev1);
        assert!(ev1.accepted);
        assert_eq!(host.media_info_dialog_calls, 1);

        // Inside MetaPanel -> does not open dialog, still accepts event
        label.set_in_meta_panel(true);
        let mut ev2 = MouseEvent::new(10, 20);
        label.mouse_double_click_event(&mut host, &mut ev2);
        assert!(ev2.accepted);
        assert_eq!(host.media_info_dialog_calls, 1);

        // With active item outside MetaPanel -> does not open dialog, still accepts event
        label.set_in_meta_panel(false);
        label.set_item(&mut host, Some(SharedInputItem::new(1, "file:///a.mkv")));
        let mut ev3 = MouseEvent::new(10, 20);
        label.mouse_double_click_event(&mut host, &mut ev3);
        assert!(ev3.accepted);
        assert_eq!(host.media_info_dialog_calls, 1);
    }

    #[test]
    fn ask_for_update_clear_and_teardown_behavior() {
        let mut host = RecordedCoverArtHost::new();
        let mut label = CoverArtLabel::new(&mut host, false);

        // Without item, ask_for_update / set_art_from_file return Err(NoObj)
        assert_eq!(label.ask_for_update(&mut host), Err(VlcError::NoObj));
        assert_eq!(label.set_art_from_file(&mut host), Err(VlcError::NoObj));

        // Bind item and simulate artChanged -> failed load falls back to placeholder
        let item = SharedInputItem::new(99, "file:///media/video.mp4");
        label.set_item(&mut host, Some(item));
        assert_eq!(label.ask_for_update(&mut host), Ok(()));
        assert_eq!(host.art_update_requests, vec![99]);

        host.loadable_pixmaps
            .insert("/valid/art.png".to_owned(), (200, 200));
        label.on_player_art_changed(&mut host, "/valid/art.png");
        assert!(!label.pixmap().is_placeholder);

        label.on_player_art_changed(&mut host, "/missing/art.png");
        assert!(label.pixmap().is_placeholder);
        assert_eq!(label.pixmap().source, NO_ART_PLACEHOLDER_PATH);

        label.on_player_art_changed(&mut host, "/valid/art.png");
        assert!(!label.pixmap().is_placeholder);
        label.clear(&mut host);
        assert!(label.pixmap().is_placeholder);

        label.teardown();
        assert!(label.actions().is_empty());
    }
}
