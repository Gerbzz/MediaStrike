//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/mediainfo/mediainfo.hpp`.
//!
//! Upstream source: `modules/gui/qt/dialogs/mediainfo/mediainfo.hpp`
//! Upstream copyright: (C) 2006-2007 the VideoLAN team (Clément Stenac, Jean-Baptiste Kempf)
//! License provenance: GPL-2.0-or-later (upstream Qt dialog header) / LGPL-2.1-or-later (vlc-rust crate).
//!
//! Models `MediaInfoDialog` and its `panel` enumeration (`META_PANEL`, `EXTRAMETA_PANEL`,
//! `INFO_PANEL`, `INPUTSTATS_PANEL`) along with the state machines for general (currently
//! playing input) and single-item media information inspection, metadata editing, URI display
//! formatting, and tab/button synchronization.

use std::collections::BTreeMap;

use crate::prelude::*;

/// Upstream C++ `MediaInfoDialog::panel` index constants.
pub const META_PANEL: usize = 0;
pub const EXTRAMETA_PANEL: usize = 1;
pub const INFO_PANEL: usize = 2;
pub const INPUTSTATS_PANEL: usize = 3;

/// Default initial window size (`600 x 480`) used by `MediaInfoDialog`.
pub const MEDIAINFO_DEFAULT_WIDTH: u32 = 600;
pub const MEDIAINFO_DEFAULT_HEIGHT: u32 = 480;

/// Window role identifier (`"vlc-media-info"`).
pub const MEDIAINFO_WINDOW_ROLE: &str = "vlc-media-info";

/// Tab panel selector corresponding to `MediaInfoDialog::panel`.
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum MediaInfoPanel {
    /// General metadata panel (`META_PANEL = 0`).
    #[default]
    MetaPanel = META_PANEL,
    /// Extra / custom metadata table (`EXTRAMETA_PANEL = 1`).
    ExtraMetaPanel = EXTRAMETA_PANEL,
    /// Codec and elementary stream information (`INFO_PANEL = 2`).
    InfoPanel = INFO_PANEL,
    /// Live input/decoder playback statistics (`INPUTSTATS_PANEL = 3`).
    InputStatsPanel = INPUTSTATS_PANEL,
}

pub type Panel = MediaInfoPanel;

impl MediaInfoPanel {
    /// Converts a zero-based tab index to `MediaInfoPanel`.
    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            META_PANEL => Some(Self::MetaPanel),
            EXTRAMETA_PANEL => Some(Self::ExtraMetaPanel),
            INFO_PANEL => Some(Self::InfoPanel),
            INPUTSTATS_PANEL => Some(Self::InputStatsPanel),
            _ => None,
        }
    }

    /// Returns the zero-based tab index for this panel.
    pub const fn as_index(self) -> usize {
        self as usize
    }

    /// Returns the upstream tab label (with accelerator mnemonics stripped).
    pub const fn title(self) -> &'static str {
        match self {
            Self::MetaPanel => "General",
            Self::ExtraMetaPanel => "Metadata",
            Self::InfoPanel => "Codec",
            Self::InputStatsPanel => "Statistics",
        }
    }
}

/// Elementary stream / codec description entry displayed in `InfoPanel`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CodecInfoEntry {
    pub stream_index: usize,
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub language: Option<String>,
    pub description: Option<String>,
    pub bitrate: u32,
    pub sample_rate: u32,
    pub channels: u8,
    pub width: u32,
    pub height: u32,
    pub frame_rate: VlcRational,
    pub extra_fields: BTreeMap<String, String>,
}

/// Input and decoder statistics snapshot displayed in `InputStatsPanel`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct InputStatsSnapshot {
    pub read_packets: i64,
    pub read_bytes: i64,
    pub input_bitrate: f32,
    pub demux_read_packets: i64,
    pub demux_read_bytes: i64,
    pub demux_bitrate: f32,
    pub demux_corrupted: i64,
    pub demux_discontinuity: i64,
    pub decoded_video: i64,
    pub displayed_pictures: i64,
    pub late_pictures: i64,
    pub lost_pictures: i64,
    pub decoded_audio: i64,
    pub played_abuffers: i64,
    pub lost_abuffers: i64,
    pub sent_packets: i64,
    pub sent_bytes: i64,
    pub send_bitrate: f32,
    pub duration: VlcTick,
}

/// Self-contained representation of `SharedInputItem` used by `MediaInfoDialog`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SharedInputItem {
    pub uri: String,
    pub name: String,
    pub meta: VlcMeta,
    pub extra_meta: BTreeMap<String, String>,
    pub streams: Vec<CodecInfoEntry>,
    pub stats: Option<InputStatsSnapshot>,
    pub writable_meta: bool,
}

impl SharedInputItem {
    /// Creates a new `SharedInputItem` with a URI and empty metadata/streams.
    pub fn new(uri: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            name: String::new(),
            meta: VlcMeta::new(),
            extra_meta: BTreeMap::new(),
            streams: Vec::new(),
            stats: None,
            writable_meta: true,
        }
    }
}

/// State of the `MetaPanel` (`MP`) tab.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MetaPanelState {
    pub in_edit_mode: bool,
    pub current_url: String,
    pub meta: VlcMeta,
    pub saved_meta: VlcMeta,
    pub save_succeeds: bool,
}

impl MetaPanelState {
    /// Creates a new cleared `MetaPanelState`.
    pub fn new() -> Self {
        Self {
            in_edit_mode: false,
            current_url: String::new(),
            meta: VlcMeta::new(),
            saved_meta: VlcMeta::new(),
            save_succeeds: true,
        }
    }

    /// Updates the panel from an input item and returns its URI if changed.
    pub fn update(&mut self, item: &SharedInputItem) -> String {
        self.current_url = item.uri.clone();
        self.meta = item.meta.clone();
        self.saved_meta = item.meta.clone();
        self.in_edit_mode = false;
        self.save_succeeds = item.writable_meta;
        self.current_url.clone()
    }

    /// Clears all metadata fields and exits edit mode.
    pub fn clear(&mut self) {
        self.current_url.clear();
        self.meta = VlcMeta::new();
        self.saved_meta = VlcMeta::new();
        self.in_edit_mode = false;
    }

    /// Returns whether the panel is currently in edit mode (`isInEditMode`).
    pub fn is_in_edit_mode(&self) -> bool {
        self.in_edit_mode
    }

    /// Enables or disables edit mode (`setEditMode`). Disabling reverts unsaved edits.
    pub fn set_edit_mode(&mut self, edit: bool) {
        if !edit && self.in_edit_mode {
            self.meta = self.saved_meta.clone();
        }
        self.in_edit_mode = edit;
    }

    /// Modifies a metadata key and enters edit mode.
    pub fn edit_field(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.in_edit_mode = true;
        self.meta.set(key, value);
    }

    /// Commits edited metadata (`saveMeta`), returning `true` on success.
    pub fn save_meta(&mut self) -> bool {
        if !self.save_succeeds {
            return false;
        }
        self.saved_meta = self.meta.clone();
        self.in_edit_mode = false;
        true
    }
}

/// State of the `ExtraMetaPanel` (`EMP`) tab.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ExtraMetaPanelState {
    pub entries: BTreeMap<String, String>,
}

impl ExtraMetaPanelState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update(&mut self, item: &SharedInputItem) {
        self.entries = item.extra_meta.clone();
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

/// State of the `InfoPanel` (`IP`) tab.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InfoPanelState {
    pub streams: Vec<CodecInfoEntry>,
}

impl InfoPanelState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update(&mut self, item: &SharedInputItem) {
        self.streams = item.streams.clone();
    }

    pub fn clear(&mut self) {
        self.streams.clear();
    }
}

/// State of the `InputStatsPanel` (`ISP`) tab (only created in general/main-input mode).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct InputStatsPanelState {
    pub stats: InputStatsSnapshot,
    pub has_stats: bool,
}

impl InputStatsPanelState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update(&mut self, stats: InputStatsSnapshot) {
        self.stats = stats;
        self.has_stats = true;
    }

    pub fn clear(&mut self) {
        self.stats = InputStatsSnapshot::default();
        self.has_stats = false;
    }
}

/// Pure-Rust representation of `MediaInfoDialog` (`QVLCFrame` subclass in `mediainfo.hpp`).
///
/// Supports two modes matching upstream `mediainfo.cpp`:
/// - **General mode** (`is_main_input_info == true`, constructed with `None`): tracks the
///   currently playing item and includes the `InputStatsPanel` (`ISP`).
/// - **Single-item mode** (`is_main_input_info == false`, constructed with `Some(item)`):
///   displays information for a specific playlist/input item without `InputStatsPanel`, and
///   marks itself for deferred disposal (`pending_delete_later`) on `close()`.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaInfoDialog {
    is_main_input_info: bool,
    visible: bool,
    window_title: String,
    window_role: String,
    current_tab_index: usize,
    available_tabs: Vec<MediaInfoPanel>,
    isp: Option<InputStatsPanelState>,
    mp: MetaPanelState,
    ip: InfoPanelState,
    emp: ExtraMetaPanelState,
    save_meta_button_visible: bool,
    uri_line: String,
    pending_delete_later: bool,
}

impl MediaInfoDialog {
    /// Constructs a `MediaInfoDialog` (`MediaInfoDialog(qt_intf_t *, SharedInputItem input = {})`).
    ///
    /// Pass `None` for General Mode (tracking the main active input with statistics), or
    /// `Some(item)` for Single-Item Mode.
    pub fn new(input: Option<SharedInputItem>) -> Self {
        let is_main_input_info = input.is_none();
        let window_title = if is_main_input_info {
            "Current Media Information".to_string()
        } else {
            "Media Information".to_string()
        };

        let mut available_tabs = vec![
            MediaInfoPanel::MetaPanel,
            MediaInfoPanel::ExtraMetaPanel,
            MediaInfoPanel::InfoPanel,
        ];
        let isp = if is_main_input_info {
            available_tabs.push(MediaInfoPanel::InputStatsPanel);
            Some(InputStatsPanelState::new())
        } else {
            None
        };

        let mut dialog = Self {
            is_main_input_info,
            visible: false,
            window_title,
            window_role: MEDIAINFO_WINDOW_ROLE.to_string(),
            current_tab_index: META_PANEL,
            available_tabs,
            isp,
            mp: MetaPanelState::new(),
            ip: InfoPanelState::new(),
            emp: ExtraMetaPanelState::new(),
            save_meta_button_visible: false,
            uri_line: String::new(),
            pending_delete_later: false,
        };

        if let Some(ref item) = input {
            dialog.update_all_tabs(item);
        }

        dialog
    }

    /// Selects and shows the given tab (`showTab(panel)`).
    ///
    /// If `panel` is `InputStatsPanel` in single-item mode (where `ISP` is `None`), the tab
    /// selection remains unchanged while still showing the dialog, matching `QTabWidget` bounds.
    pub fn show_tab(&mut self, tab: MediaInfoPanel) {
        let idx = tab.as_index();
        if idx < self.available_tabs.len() {
            self.current_tab_index = idx;
            self.update_buttons(idx);
        }
        self.visible = true;
    }

    /// Fallible variant of `show_tab` returning `VlcError::Unsupported` when `InputStatsPanel`
    /// is requested on a single-item dialog.
    pub fn try_show_tab(&mut self, tab: MediaInfoPanel) -> VlcResult<()> {
        let idx = tab.as_index();
        if idx >= self.available_tabs.len() {
            return Err(VlcError::Unsupported(format!(
                "panel {:?} is not available in single-item mode",
                tab
            )));
        }
        self.show_tab(tab);
        Ok(())
    }

    /// Returns the active zero-based tab index (`currentTab()`).
    pub fn current_tab(&self) -> usize {
        self.current_tab_index
    }

    /// Returns the active `MediaInfoPanel` enum variant.
    pub fn current_panel(&self) -> Option<MediaInfoPanel> {
        self.available_tabs.get(self.current_tab_index).copied()
    }

    /// Returns whether this dialog is in General Mode (`isMainInputInfo`).
    pub fn is_main_input_info(&self) -> bool {
        self.is_main_input_info
    }

    /// Returns whether the dialog window is currently visible.
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Returns whether `saveMetaButton` is currently shown.
    pub fn is_save_meta_button_visible(&self) -> bool {
        self.save_meta_button_visible
    }

    /// Returns the current text displayed in `uriLine`.
    pub fn uri_line(&self) -> &str {
        &self.uri_line
    }

    /// Returns the dialog window title.
    pub fn window_title(&self) -> &str {
        &self.window_title
    }

    /// Returns the dialog window role.
    pub fn window_role(&self) -> &str {
        &self.window_role
    }

    /// Returns the ordered list of tabs registered in `infoTabW`.
    pub fn available_tabs(&self) -> &[MediaInfoPanel] {
        &self.available_tabs
    }

    /// Returns whether `close()` scheduled `deleteLater()` (single-item mode only).
    pub fn is_pending_delete_later(&self) -> bool {
        self.pending_delete_later
    }

    /// Read-only access to the `MetaPanel` (`MP`) state.
    pub fn meta_panel(&self) -> &MetaPanelState {
        &self.mp
    }

    /// Mutable access to the `MetaPanel` (`MP`) state.
    pub fn meta_panel_mut(&mut self) -> &mut MetaPanelState {
        &mut self.mp
    }

    /// Read-only access to the `ExtraMetaPanel` (`EMP`) state.
    pub fn extra_meta_panel(&self) -> &ExtraMetaPanelState {
        &self.emp
    }

    /// Read-only access to the `InfoPanel` (`IP`) state.
    pub fn info_panel(&self) -> &InfoPanelState {
        &self.ip
    }

    /// Read-only access to the optional `InputStatsPanel` (`ISP`) state.
    pub fn input_stats_panel(&self) -> Option<&InputStatsPanelState> {
        self.isp.as_ref()
    }

    /// Marks metadata as being edited in `MetaPanel` and shows `saveMetaButton` if on tab 0.
    pub fn edit_meta_field(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.mp.edit_field(key, value);
        self.update_buttons(self.current_tab_index);
    }

    /// Slot: updates all panels from the provided `SharedInputItem` (`updateAllTabs`).
    pub fn update_all_tabs(&mut self, item: &SharedInputItem) {
        self.ip.update(item);
        let uri = self.mp.update(item);
        self.emp.update(item);
        self.update_uri(&uri);
        self.update_buttons(self.current_tab_index);

        if self.is_main_input_info {
            if let (Some(isp), Some(stats)) = (self.isp.as_mut(), item.stats) {
                isp.update(stats);
            }
        }
    }

    /// Slot: clears all panels (`clearAllTabs`).
    pub fn clear_all_tabs(&mut self) {
        self.ip.clear();
        self.mp.clear();
        self.emp.clear();
        self.uri_line.clear();
        self.update_buttons(self.current_tab_index);

        if self.is_main_input_info {
            if let Some(isp) = self.isp.as_mut() {
                isp.clear();
            }
        }
    }

    /// Slot: closes the dialog, reverts unsaved metadata edits, and marks single-item dialogs
    /// for deferred deletion (`close() override`).
    pub fn close(&mut self) {
        self.visible = false;

        if self.mp.is_in_edit_mode() {
            self.mp.set_edit_mode(false);
            self.update_buttons(META_PANEL);
        }

        if !self.is_main_input_info {
            self.pending_delete_later = true;
        }
    }

    /// Slot: saves edited metadata via `MetaPanel::saveMeta` and hides `saveMetaButton` on success.
    pub fn save_meta(&mut self) -> bool {
        let success = self.mp.save_meta();
        if success {
            self.save_meta_button_visible = false;
        }
        success
    }

    /// Slot: updates button visibility for the selected tab index (`updateButtons(int i_tab)`).
    pub fn update_buttons(&mut self, tab: usize) {
        self.current_tab_index = tab.min(self.available_tabs.len().saturating_sub(1));
        self.save_meta_button_visible = self.mp.is_in_edit_mode() && tab == META_PANEL;
    }

    /// Slot: updates `uriLine` from a media URI (`updateURI(const QString &)`).
    ///
    /// Local `file://` URIs are converted to filesystem paths (mirroring `vlc_uri2path`);
    /// non-file URIs are preserved verbatim.
    pub fn update_uri(&mut self, uri: &str) {
        self.uri_line = uri_to_local_path(uri).unwrap_or_else(|| uri.to_string());
    }
}

/// Pure-Rust equivalent of `vlc_uri2path` for `file://` URIs.
fn uri_to_local_path(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    let path_part = if rest.starts_with("localhost/") {
        // Keep the leading '/' for POSIX paths (e.g. file://localhost/tmp/a -> /tmp/a)
        &rest["localhost".len()..]
    } else if rest.starts_with('/') {
        rest
    } else if rest.is_empty() {
        return None;
    } else {
        // Remote host in file://host/path is not a local path.
        return None;
    };

    let decoded = percent_decode(path_part)?;

    // Convert `/C:/path` Windows file URI form to `C:/path`.
    let bytes = decoded.as_bytes();
    if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
        Some(decoded[1..].to_string())
    } else {
        Some(decoded)
    }
}

fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = hex_val(bytes[i + 1])?;
            let lo = hex_val(bytes[i + 2])?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

const fn hex_val(b: u8) -> Option<u8> {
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

    #[test]
    fn panel_constants_and_modes() {
        assert_eq!(MediaInfoPanel::MetaPanel.as_index(), META_PANEL);
        assert_eq!(MediaInfoPanel::ExtraMetaPanel.as_index(), EXTRAMETA_PANEL);
        assert_eq!(MediaInfoPanel::InfoPanel.as_index(), INFO_PANEL);
        assert_eq!(MediaInfoPanel::InputStatsPanel.as_index(), INPUTSTATS_PANEL);
        assert_eq!(MediaInfoPanel::from_index(2), Some(MediaInfoPanel::InfoPanel));
        assert_eq!(MediaInfoPanel::from_index(99), None);

        let mut general = MediaInfoDialog::new(None);
        assert!(general.is_main_input_info());
        assert_eq!(general.available_tabs().len(), 4);
        assert!(general.input_stats_panel().is_some());
        assert_eq!(general.window_title(), "Current Media Information");
        assert_eq!(general.window_role(), MEDIAINFO_WINDOW_ROLE);

        general.show_tab(MediaInfoPanel::InputStatsPanel);
        assert!(general.is_visible());
        assert_eq!(general.current_tab(), INPUTSTATS_PANEL);
        assert_eq!(general.current_panel(), Some(MediaInfoPanel::InputStatsPanel));

        let single = MediaInfoDialog::new(Some(SharedInputItem::new("https://example.org/stream.mkv")));
        assert!(!single.is_main_input_info());
        assert_eq!(single.available_tabs().len(), 3);
        assert!(single.input_stats_panel().is_none());
        assert_eq!(single.window_title(), "Media Information");
    }

    #[test]
    fn update_clear_tabs_and_uri_formatting() {
        let mut item = SharedInputItem::new("file:///C:/Media/My%20Video.mp4");
        item.meta.set("title", "Sample Clip");
        item.extra_meta.insert("encoder".to_string(), "Lavf60".to_string());
        item.streams.push(CodecInfoEntry {
            stream_index: 0,
            category: EsCategory::Video,
            codec: VlcFourcc::from_bytes(*b"h264"),
            width: 1920,
            height: 1080,
            frame_rate: VlcRational::new(60000, 1001),
            ..Default::default()
        });
        item.stats = Some(InputStatsSnapshot {
            read_packets: 128,
            decoded_video: 64,
            duration: vlc_tick_from_sec(12),
            ..Default::default()
        });

        let mut dialog = MediaInfoDialog::new(None);
        dialog.update_all_tabs(&item);

        assert_eq!(dialog.uri_line(), "C:/Media/My Video.mp4");
        assert_eq!(dialog.meta_panel().meta.get("title"), Some("Sample Clip"));
        assert_eq!(
            dialog.extra_meta_panel().entries.get("encoder").map(String::as_str),
            Some("Lavf60")
        );
        assert_eq!(dialog.info_panel().streams.len(), 1);
        assert_eq!(dialog.info_panel().streams[0].codec, VlcFourcc::from_bytes(*b"h264"));
        let isp = dialog.input_stats_panel().expect("ISP present in general mode");
        assert!(isp.has_stats);
        assert_eq!(isp.stats.read_packets, 128);
        assert_eq!(sec_from_vlc_tick(isp.stats.duration), 12);

        dialog.update_uri("rtsp://127.0.0.1:8554/live");
        assert_eq!(dialog.uri_line(), "rtsp://127.0.0.1:8554/live");

        dialog.clear_all_tabs();
        assert_eq!(dialog.uri_line(), "");
        assert!(dialog.info_panel().streams.is_empty());
        assert!(dialog.extra_meta_panel().entries.is_empty());
        assert!(!dialog.input_stats_panel().expect("ISP present").has_stats);
    }

    #[test]
    fn edit_save_buttons_and_close_lifecycle() {
        let mut item = SharedInputItem::new("file:///tmp/test%20song.flac");
        item.meta.set("artist", "Original Artist");

        let mut single = MediaInfoDialog::new(Some(item));
        single.show_tab(MediaInfoPanel::MetaPanel);
        assert!(!single.is_save_meta_button_visible());

        single.edit_meta_field("artist", "Edited Artist");
        assert!(single.meta_panel().is_in_edit_mode());
        assert!(single.is_save_meta_button_visible());

        // Switching away from tab 0 hides the save button; switching back shows it again.
        single.update_buttons(INFO_PANEL);
        assert!(!single.is_save_meta_button_visible());
        single.update_buttons(META_PANEL);
        assert!(single.is_save_meta_button_visible());

        // Closing without saving reverts the edit and schedules deferred delete for single-item mode.
        single.close();
        assert!(!single.is_visible());
        assert!(!single.meta_panel().is_in_edit_mode());
        assert!(!single.is_save_meta_button_visible());
        assert_eq!(single.meta_panel().meta.get("artist"), Some("Original Artist"));
        assert!(single.is_pending_delete_later());

        // Saving commits metadata and hides the save button.
        let mut general = MediaInfoDialog::new(None);
        general.edit_meta_field("title", "Saved Title");
        assert!(general.save_meta());
        assert!(!general.is_save_meta_button_visible());
        assert!(!general.meta_panel().is_in_edit_mode());
        assert_eq!(general.meta_panel().meta.get("title"), Some("Saved Title"));
        general.close();
        assert!(!general.is_pending_delete_later());
    }

    #[test]
    fn single_item_rejects_stats_tab_on_try_show_tab() {
        let mut single = MediaInfoDialog::new(Some(SharedInputItem::new("file:///tmp/clip.mkv")));
        let res = single.try_show_tab(MediaInfoPanel::InputStatsPanel);
        assert!(matches!(res, Err(VlcError::Unsupported(_))));
        assert_eq!(single.current_tab(), META_PANEL);
        assert!(!single.is_visible());
    }
}
