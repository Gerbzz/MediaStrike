//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/mediainfo/mediainfo.cpp`.
//!
//! Original C++ source: `modules/gui/qt/dialogs/mediainfo/mediainfo.cpp`
//! Copyright (C) 2006-2008 the VideoLAN team
//! Authors: Clément Stenac <zorglub@videolan.org>, Jean-Baptiste Kempf <jb@videolan.org>
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later).

use crate::prelude::*;
use std::collections::BTreeMap;

/// Window role assigned to the Qt Media Information dialog (`setWindowRole`).
pub const MEDIA_INFO_WINDOW_ROLE: &str = "vlc-media-info";

/// Settings key used by `restoreWidgetPosition` / `saveWidgetPosition`.
pub const MEDIA_INFO_SETTINGS_KEY: &str = "Mediainfo";

/// Default dialog dimensions (`QSize(600, 480)`).
pub const MEDIA_INFO_DEFAULT_SIZE: (u32, u32) = (600, 480);

/// Window title when displaying the currently playing main input (`isMainInputInfo == true`).
pub const TITLE_CURRENT_MEDIA_INFO: &str = "Current Media Information";

/// Window title when displaying a specific playlist item (`isMainInputInfo == false`).
pub const TITLE_ITEM_MEDIA_INFO: &str = "Media Information";

/// Tab labels matching `QTabWidget::insertTab` calls in `MediaInfoDialog`.
pub const TAB_LABEL_GENERAL: &str = "&General";
pub const TAB_LABEL_METADATA: &str = "&Metadata";
pub const TAB_LABEL_CODEC: &str = "Co&dec";
pub const TAB_LABEL_STATISTICS: &str = "S&tatistics";

/// Window flags configured on `MediaInfoDialog`:
/// `Qt::Window | Qt::CustomizeWindowHint | Qt::WindowCloseButtonHint | Qt::WindowMinimizeButtonHint`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct WindowFlags {
    pub window: bool,
    pub customize_window_hint: bool,
    pub close_button_hint: bool,
    pub minimize_button_hint: bool,
}

impl Default for WindowFlags {
    fn default() -> Self {
        Self {
            window: true,
            customize_window_hint: true,
            close_button_hint: true,
            minimize_button_hint: true,
        }
    }
}

/// Panel tabs in `MediaInfoDialog` (`enum panel` in `mediainfo.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(usize)]
pub enum MediaInfoPanel {
    MetaPanel = 0,
    ExtraMetaPanel = 1,
    InfoPanel = 2,
    InputStatsPanel = 3,
}

impl MediaInfoPanel {
    /// Zero-based tab index matching `QTabWidget` insertion order.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Converts a tab index back to `MediaInfoPanel`.
    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::MetaPanel),
            1 => Some(Self::ExtraMetaPanel),
            2 => Some(Self::InfoPanel),
            3 => Some(Self::InputStatsPanel),
            _ => None,
        }
    }

    /// Mnemonic tab label used in `insertTab`.
    pub const fn label(self) -> &'static str {
        match self {
            Self::MetaPanel => TAB_LABEL_GENERAL,
            Self::ExtraMetaPanel => TAB_LABEL_METADATA,
            Self::InfoPanel => TAB_LABEL_CODEC,
            Self::InputStatsPanel => TAB_LABEL_STATISTICS,
        }
    }
}

/// Descriptor for an inserted tab inside `infoTabW`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TabDescriptor {
    pub panel: MediaInfoPanel,
    pub label: String,
}

/// Input playback and decoder statistics (`input_stats_t`) displayed in `InputStatsPanel`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InputStats {
    pub read_bytes: u64,
    pub input_bitrate: f32,
    pub demux_read_bytes: u64,
    pub demux_bitrate: f32,
    pub demux_corrupted: u64,
    pub demux_discontinuity: u64,
    pub decoded_video: u64,
    pub displayed_pictures: u64,
    pub late_pictures: u64,
    pub lost_pictures: u64,
    pub decoded_audio: u64,
    pub played_abuffers: u64,
    pub lost_abuffers: u64,
}

/// Stream/codec information entry displayed in `InfoPanel`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CodecStreamInfo {
    pub stream_name: String,
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub details: BTreeMap<String, String>,
}

/// Representation of `SharedInputItem` / `input_item_t` consumed by the dialog panels.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MediaInputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
    pub extra_meta: BTreeMap<String, String>,
    pub streams: Vec<CodecStreamInfo>,
    pub stats: Option<InputStats>,
}

impl MediaInputItem {
    /// Creates a new input item with the given URI and display name.
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
            extra_meta: BTreeMap::new(),
            streams: Vec::new(),
            stats: None,
        }
    }
}

/// State backing `MetaPanel` (`&General` tab).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MetaPanelState {
    pub current_uri: String,
    pub meta: VlcMeta,
    pub in_edit_mode: bool,
    pub saved_meta: Option<VlcMeta>,
    pub save_succeeds: bool,
    pub update_count: u64,
    pub clear_count: u64,
}

impl MetaPanelState {
    pub fn new() -> Self {
        Self {
            save_succeeds: true,
            ..Self::default()
        }
    }

    /// Updates panel contents from an input item and returns the URI emitted by `uriSet`.
    pub fn update(&mut self, item: &MediaInputItem) -> String {
        self.current_uri = item.uri.clone();
        self.meta = item.meta.clone();
        self.in_edit_mode = false;
        self.update_count += 1;
        self.current_uri.clone()
    }

    /// Clears panel contents (`MetaPanel::clear`).
    pub fn clear(&mut self) {
        self.current_uri.clear();
        self.meta = VlcMeta::new();
        self.in_edit_mode = false;
        self.clear_count += 1;
    }

    /// Enters or leaves edit mode (`MetaPanel::setEditMode`).
    pub fn set_edit_mode(&mut self, editing: bool) {
        self.in_edit_mode = editing;
    }

    /// Returns whether metadata is currently being edited (`MetaPanel::isInEditMode`).
    pub fn is_in_edit_mode(&self) -> bool {
        self.in_edit_mode
    }

    /// Persists edited metadata (`MetaPanel::saveMeta`).
    pub fn save_meta(&mut self) -> bool {
        if !self.save_succeeds {
            return false;
        }
        self.saved_meta = Some(self.meta.clone());
        self.in_edit_mode = false;
        true
    }
}

/// State backing `ExtraMetaPanel` (`&Metadata` tab).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtraMetaPanelState {
    pub entries: BTreeMap<String, String>,
    pub update_count: u64,
    pub clear_count: u64,
}

impl ExtraMetaPanelState {
    pub fn update(&mut self, item: &MediaInputItem) {
        self.entries = item.extra_meta.clone();
        self.update_count += 1;
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.clear_count += 1;
    }
}

/// State backing `InfoPanel` (`Co&dec` tab).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InfoPanelState {
    pub streams: Vec<CodecStreamInfo>,
    pub update_count: u64,
    pub clear_count: u64,
}

impl InfoPanelState {
    pub fn update(&mut self, item: &MediaInputItem) {
        self.streams = item.streams.clone();
        self.update_count += 1;
    }

    pub fn clear(&mut self) {
        self.streams.clear();
        self.clear_count += 1;
    }
}

/// State backing `InputStatsPanel` (`S&tatistics` tab, general mode only).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InputStatsPanelState {
    pub stats: Option<InputStats>,
    pub update_count: u64,
    pub clear_count: u64,
}

impl InputStatsPanelState {
    pub fn update(&mut self, stats: &InputStats) {
        self.stats = Some(stats.clone());
        self.update_count += 1;
    }

    pub fn clear(&mut self) {
        self.stats = None;
        self.clear_count += 1;
    }
}

/// Pure-Rust state machine for `MediaInfoDialog`.
///
/// Supports the two upstream modes:
/// - **General mode** (`is_main_input_info == true`): tracks the currently playing item and
///   includes `InputStatsPanel`.
/// - **Single-item mode** (`is_main_input_info == false`): inspects one playlist item without
///   the statistics tab and marks itself for deferred deletion on `close()`.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaInfoDialog {
    pub is_main_input_info: bool,
    pub window_title: String,
    pub window_role: String,
    pub window_flags: WindowFlags,
    pub tabs: Vec<TabDescriptor>,
    pub current_tab_index: usize,
    pub visible: bool,
    pub delete_later_requested: bool,
    pub save_meta_button_visible: bool,
    pub uri_line: String,
    pub widget_size: (u32, u32),
    pub saved_widget_position: Option<(u32, u32)>,
    pub meta_panel: MetaPanelState,
    pub extra_meta_panel: ExtraMetaPanelState,
    pub info_panel: InfoPanelState,
    pub input_stats_panel: Option<InputStatsPanelState>,
}

impl MediaInfoDialog {
    /// Constructs a `MediaInfoDialog` matching `MediaInfoDialog::MediaInfoDialog`.
    ///
    /// - When `item` is `None`, constructs in **General Mode** and populates tabs from
    ///   `current_player_item` if available (`THEMIM->getInput()`).
    /// - When `item` is `Some`, constructs in **Single Mode** for that specific item.
    pub fn new(
        item: Option<&MediaInputItem>,
        current_player_item: Option<&MediaInputItem>,
    ) -> Self {
        let is_main_input_info = item.is_none();
        let window_title = if is_main_input_info {
            TITLE_CURRENT_MEDIA_INFO.to_string()
        } else {
            TITLE_ITEM_MEDIA_INFO.to_string()
        };

        let mut tabs = vec![
            TabDescriptor {
                panel: MediaInfoPanel::MetaPanel,
                label: MediaInfoPanel::MetaPanel.label().to_string(),
            },
            TabDescriptor {
                panel: MediaInfoPanel::ExtraMetaPanel,
                label: MediaInfoPanel::ExtraMetaPanel.label().to_string(),
            },
            TabDescriptor {
                panel: MediaInfoPanel::InfoPanel,
                label: MediaInfoPanel::InfoPanel.label().to_string(),
            },
        ];

        let input_stats_panel = if is_main_input_info {
            tabs.push(TabDescriptor {
                panel: MediaInfoPanel::InputStatsPanel,
                label: MediaInfoPanel::InputStatsPanel.label().to_string(),
            });
            Some(InputStatsPanelState::default())
        } else {
            None
        };

        let mut dialog = Self {
            is_main_input_info,
            window_title,
            window_role: MEDIA_INFO_WINDOW_ROLE.to_string(),
            window_flags: WindowFlags::default(),
            tabs,
            current_tab_index: MediaInfoPanel::MetaPanel.index(),
            visible: false,
            delete_later_requested: false,
            save_meta_button_visible: false,
            uri_line: String::new(),
            widget_size: MEDIA_INFO_DEFAULT_SIZE,
            saved_widget_position: None,
            meta_panel: MetaPanelState::new(),
            extra_meta_panel: ExtraMetaPanelState::default(),
            info_panel: InfoPanelState::default(),
            input_stats_panel,
        };

        let initial_item = if is_main_input_info {
            current_player_item
        } else {
            item
        };

        if let Some(p_item) = initial_item {
            dialog.update_all_tabs(p_item);
        }

        dialog
    }

    /// Convenience constructor for General Mode (`p_item == NULL`).
    pub fn new_general(current_player_item: Option<&MediaInputItem>) -> Self {
        Self::new(None, current_player_item)
    }

    /// Convenience constructor for Single Item Mode (`p_item != NULL`).
    pub fn new_single(item: &MediaInputItem) -> Self {
        Self::new(Some(item), None)
    }

    /// Mirrors `MediaInfoDialog::~MediaInfoDialog` (`saveWidgetPosition("Mediainfo")`).
    pub fn save_widget_position(&mut self) {
        self.saved_widget_position = Some(self.widget_size);
    }

    /// Switches to `tab` and reveals the dialog (`MediaInfoDialog::showTab`).
    ///
    /// If `InputStatsPanel` is requested in single-item mode (where that tab is not
    /// installed), returns `VlcError::InvalidArg` rather than selecting an invalid index.
    pub fn show_tab(&mut self, tab: MediaInfoPanel) -> VlcResult<()> {
        let idx = tab.index();
        if idx >= self.tabs.len() {
            return Err(VlcError::InvalidArg(format!(
                "tab {:?} is not present in this dialog mode",
                tab
            )));
        }
        self.current_tab_index = idx;
        self.update_buttons(idx);
        self.visible = true;
        Ok(())
    }

    /// Returns the active tab index (`MediaInfoDialog::currentTab`).
    pub fn current_tab(&self) -> usize {
        self.current_tab_index
    }

    /// Sets the active tab index (mimicking `QTabWidget::currentChanged` signal).
    pub fn set_current_tab(&mut self, tab_index: usize) -> VlcResult<()> {
        if tab_index >= self.tabs.len() {
            return Err(VlcError::InvalidArg(format!(
                "tab index {tab_index} out of bounds (len {})",
                self.tabs.len()
            )));
        }
        self.current_tab_index = tab_index;
        self.update_buttons(tab_index);
        Ok(())
    }

    /// Mirrors `MetaPanel::editing` signal connected to `saveMetaButton->show()`.
    pub fn begin_editing(&mut self) {
        self.meta_panel.set_edit_mode(true);
        self.save_meta_button_visible = true;
    }

    /// Mirrors `MediaInfoDialog::saveMeta()`.
    pub fn save_meta(&mut self) -> bool {
        let success = self.meta_panel.save_meta();
        if success {
            self.save_meta_button_visible = false;
        }
        success
    }

    /// Mirrors `MediaInfoDialog::updateAllTabs(const SharedInputItem&)`.
    pub fn update_all_tabs(&mut self, item: &MediaInputItem) {
        self.info_panel.update(item);
        let uri = self.meta_panel.update(item);
        self.update_uri(&uri);
        self.extra_meta_panel.update(item);

        if self.is_main_input_info {
            if let (Some(isp), Some(stats)) = (&mut self.input_stats_panel, &item.stats) {
                isp.update(stats);
            }
        }
    }

    /// Mirrors `MediaInfoDialog::clearAllTabs()`.
    pub fn clear_all_tabs(&mut self) {
        self.info_panel.clear();
        self.meta_panel.clear();
        self.extra_meta_panel.clear();

        if self.is_main_input_info {
            if let Some(isp) = &mut self.input_stats_panel {
                isp.clear();
            }
        }
    }

    /// Mirrors `MediaInfoDialog::close()`.
    pub fn close(&mut self) {
        self.visible = false;

        if self.meta_panel.is_in_edit_mode() {
            self.meta_panel.set_edit_mode(false);
            self.update_buttons(0);
        }

        if !self.is_main_input_info {
            self.delete_later_requested = true;
        }
    }

    /// Mirrors `MediaInfoDialog::updateButtons(int i_tab)`.
    pub fn update_buttons(&mut self, i_tab: usize) {
        self.save_meta_button_visible = self.meta_panel.is_in_edit_mode() && i_tab == 0;
    }

    /// Mirrors `MediaInfoDialog::updateURI(const QString& uri)`:
    /// converts `file://` URIs into local filesystem paths via `vlc_uri2path`,
    /// otherwise displays the raw URI.
    pub fn update_uri(&mut self, uri: &str) {
        self.uri_line = match vlc_uri2path(uri) {
            Some(path) => path,
            None => uri.to_string(),
        };
    }

    /// General-mode signal handler: `PlayerController::infoChanged` -> `InfoPanel::update`.
    pub fn on_info_changed(&mut self, item: &MediaInputItem) -> VlcResult<()> {
        if !self.is_main_input_info {
            return Err(VlcError::Unsupported(
                "infoChanged is only connected in general mode".to_string(),
            ));
        }
        self.info_panel.update(item);
        Ok(())
    }

    /// General-mode signal handler: `PlayerController::inputChanged` -> `MetaPanel::update`.
    pub fn on_input_changed(&mut self, item: Option<&MediaInputItem>) -> VlcResult<()> {
        if !self.is_main_input_info {
            return Err(VlcError::Unsupported(
                "inputChanged is only connected in general mode".to_string(),
            ));
        }
        if let Some(it) = item {
            let uri = self.meta_panel.update(it);
            self.update_uri(&uri);
        } else {
            self.meta_panel.clear();
            self.update_uri("");
        }
        Ok(())
    }

    /// General-mode signal handler: `PlayerController::currentMetaChanged` -> `ExtraMetaPanel::update`.
    pub fn on_current_meta_changed(&mut self, item: &MediaInputItem) -> VlcResult<()> {
        if !self.is_main_input_info {
            return Err(VlcError::Unsupported(
                "currentMetaChanged is only connected in general mode".to_string(),
            ));
        }
        self.extra_meta_panel.update(item);
        Ok(())
    }

    /// General-mode signal handler: `PlayerController::statisticsUpdated` -> `InputStatsPanel::update`.
    pub fn on_statistics_updated(&mut self, stats: &InputStats) -> VlcResult<()> {
        if !self.is_main_input_info {
            return Err(VlcError::Unsupported(
                "statisticsUpdated is only connected in general mode".to_string(),
            ));
        }
        if let Some(isp) = &mut self.input_stats_panel {
            isp.update(stats);
        }
        Ok(())
    }
}

/// Pure-Rust equivalent of `vlc_uri2path()` from `<vlc_url.h>` used by `MediaInfoDialog::updateURI`.
///
/// Converts a `file://` URI (empty authority or `localhost`) into a decoded local filesystem path.
/// Returns `None` for non-`file://` URIs, remote authorities, or invalid percent-encodings.
pub fn vlc_uri2path(uri: &str) -> Option<String> {
    if uri.len() < 7 || !uri[..7].eq_ignore_ascii_case("file://") {
        return None;
    }

    let rest = &uri[7..];
    // Strip query or fragment if present before decoding the path.
    let without_qf = rest.split(['?', '#']).next().unwrap_or(rest);

    let path_part = if let Some(stripped) = without_qf.strip_prefix('/') {
        // `file:///...` -> `/...`
        format!("/{stripped}")
    } else {
        // `file://localhost/...` -> `/...`; any other host is remote/unsupported here.
        let slash_idx = without_qf.find('/')?;
        let host = &without_qf[..slash_idx];
        if !host.eq_ignore_ascii_case("localhost") {
            return None;
        }
        without_qf[slash_idx..].to_string()
    };

    let decoded = percent_decode_utf8(&path_part)?;

    // Convert `/C:/path` Windows-style file URI paths to `C:/path`.
    let bytes = decoded.as_bytes();
    if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
        Some(decoded[1..].to_string())
    } else {
        Some(decoded)
    }
}

fn percent_decode_utf8(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = hex_nibble(bytes[i + 1])?;
            let lo = hex_nibble(bytes[i + 2])?;
            let val = (hi << 4) | lo;
            if val == 0 {
                return None;
            }
            out.push(val);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

const fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_item(uri: &str) -> MediaInputItem {
        let mut item = MediaInputItem::new(uri, "Sample");
        item.meta.set("title", "Test Track");
        item.extra_meta.insert("Encoder".into(), "Lavf60".into());
        item.streams.push(CodecStreamInfo {
            stream_name: "Stream 0".into(),
            category: EsCategory::Video,
            codec: VlcFourcc::from_bytes(*b"h264"),
            details: BTreeMap::new(),
        });
        item.stats = Some(InputStats {
            read_bytes: 1024,
            decoded_video: 42,
            ..InputStats::default()
        });
        item
    }

    #[test]
    fn general_vs_single_mode_tabs_and_initial_population() {
        let item = sample_item("file:///home/user/My%20Video.mkv");

        let general = MediaInfoDialog::new_general(Some(&item));
        assert!(general.is_main_input_info);
        assert_eq!(general.window_title, TITLE_CURRENT_MEDIA_INFO);
        assert_eq!(general.window_role, MEDIA_INFO_WINDOW_ROLE);
        assert_eq!(general.widget_size, MEDIA_INFO_DEFAULT_SIZE);
        assert_eq!(general.tabs.len(), 4);
        assert!(general.input_stats_panel.is_some());
        assert_eq!(
            general.input_stats_panel.as_ref().and_then(|s| s.stats.as_ref()).map(|s| s.read_bytes),
            Some(1024)
        );
        assert_eq!(general.uri_line, "/home/user/My Video.mkv");

        let mut single = MediaInfoDialog::new_single(&item);
        assert!(!single.is_main_input_info);
        assert_eq!(single.window_title, TITLE_ITEM_MEDIA_INFO);
        assert_eq!(single.tabs.len(), 3);
        assert!(single.input_stats_panel.is_none());
        assert!(single.show_tab(MediaInfoPanel::InputStatsPanel).is_err());
    }

    #[test]
    fn edit_mode_save_button_and_close_revert_behavior() {
        let item = sample_item("https://example.org/live.m3u8");
        let mut dialog = MediaInfoDialog::new_single(&item);

        assert!(!dialog.save_meta_button_visible);
        dialog.show_tab(MediaInfoPanel::MetaPanel).unwrap();
        assert!(dialog.visible);
        assert_eq!(dialog.current_tab(), 0);

        dialog.begin_editing();
        assert!(dialog.meta_panel.is_in_edit_mode());
        assert!(dialog.save_meta_button_visible);

        // Switching to another tab hides the Save Metadata button, switching back shows it.
        dialog.set_current_tab(MediaInfoPanel::InfoPanel.index()).unwrap();
        assert!(!dialog.save_meta_button_visible);
        dialog.set_current_tab(MediaInfoPanel::MetaPanel.index()).unwrap();
        assert!(dialog.save_meta_button_visible);

        // Closing without saving reverts edit mode and marks non-main dialog for deleteLater.
        dialog.close();
        assert!(!dialog.visible);
        assert!(!dialog.meta_panel.is_in_edit_mode());
        assert!(!dialog.save_meta_button_visible);
        assert!(dialog.delete_later_requested);
    }

    #[test]
    fn save_meta_hides_button_only_on_success() {
        let item = sample_item("file:///C:/Media/clip.mp4");
        let mut dialog = MediaInfoDialog::new_general(Some(&item));
        assert_eq!(dialog.uri_line, "C:/Media/clip.mp4");

        dialog.begin_editing();
        dialog.meta_panel.save_succeeds = false;
        assert!(!dialog.save_meta());
        assert!(dialog.save_meta_button_visible);

        dialog.meta_panel.save_succeeds = true;
        assert!(dialog.save_meta());
        assert!(!dialog.save_meta_button_visible);
        assert!(!dialog.meta_panel.is_in_edit_mode());
    }

    #[test]
    fn uri_to_path_handles_local_and_network_uris() {
        assert_eq!(
            vlc_uri2path("file://localhost/tmp/test%20file.mp3"),
            Some("/tmp/test file.mp3".to_string())
        );
        assert_eq!(
            vlc_uri2path("FILE:///D:/Videos/demo%2B1.mkv#t=10"),
            Some("D:/Videos/demo+1.mkv".to_string())
        );
        assert_eq!(vlc_uri2path("file:///bad%00path"), None);
        assert_eq!(vlc_uri2path("file://nas/share/movie.mkv"), None);
        assert_eq!(vlc_uri2path("rtsp://127.0.0.1:8554/stream"), None);
    }

    #[test]
    fn general_mode_signal_handlers_and_clear_all_tabs() {
        let mut dialog = MediaInfoDialog::new_general(None);
        let item = sample_item("https://cdn.example.com/video.mp4");

        dialog.on_input_changed(Some(&item)).unwrap();
        dialog.on_info_changed(&item).unwrap();
        dialog.on_current_meta_changed(&item).unwrap();
        dialog
            .on_statistics_updated(item.stats.as_ref().unwrap())
            .unwrap();

        assert_eq!(dialog.uri_line, "https://cdn.example.com/video.mp4");
        assert_eq!(dialog.info_panel.streams.len(), 1);
        assert_eq!(dialog.extra_meta_panel.entries.get("Encoder").map(String::as_str), Some("Lavf60"));
        assert_eq!(
            dialog.input_stats_panel.as_ref().and_then(|s| s.stats.as_ref()).map(|s| s.decoded_video),
            Some(42)
        );

        dialog.clear_all_tabs();
        assert!(dialog.info_panel.streams.is_empty());
        assert!(dialog.extra_meta_panel.entries.is_empty());
        assert!(dialog.input_stats_panel.as_ref().unwrap().stats.is_none());

        // Single-mode dialog rejects general-mode player controller signals.
        let mut single = MediaInfoDialog::new_single(&item);
        assert!(single.on_info_changed(&item).is_err());
        assert!(single.on_statistics_updated(item.stats.as_ref().unwrap()).is_err());
    }
}
