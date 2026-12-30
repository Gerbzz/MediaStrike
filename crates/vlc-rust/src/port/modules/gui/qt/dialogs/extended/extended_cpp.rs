//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/extended/extended.cpp`
//! (with companion class declarations from `modules/gui/qt/dialogs/extended/extended.hpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/qt/dialogs/extended/extended.cpp`
//! - Copyright (C) 2006-2008 the VideoLAN team
//! - Authors: Clément Stenac <zorglub@videolan.org>,
//!            Jean-Baptiste Kempf <jb@videolan.org>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//!   / `LGPL-2.1-or-later` provenance per `videolan/vlc`.

use std::collections::HashMap;

use crate::prelude::*;

/// Tab index for Audio Effects (`ExtendedDialog::AUDIO_TAB`).
pub const AUDIO_TAB: usize = 0;
/// Tab index for Video Effects (`ExtendedDialog::VIDEO_TAB`).
pub const VIDEO_TAB: usize = 1;
/// Tab index for Synchronization (`ExtendedDialog::SYNCHRO_TAB`).
pub const SYNCHRO_TAB: usize = 2;
/// Tab index for V4L2 controls (`ExtendedDialog::V4L2_TAB`).
pub const V4L2_TAB: usize = 3;

/// Dialog window title (`qtr("Adjustments and Effects")`).
pub const WINDOW_TITLE: &str = "Adjustments and Effects";
/// Dialog window role (`setWindowRole("vlc-extended")`).
pub const WINDOW_ROLE: &str = "vlc-extended";
/// Qt config variable name for window opacity (`var_InheritFloat(p_intf, "qt-opacity")`).
pub const QT_OPACITY_VAR: &str = "qt-opacity";
/// Settings key used to persist dialog geometry (`"EPanel/geometry"`).
pub const SETTINGS_GEOMETRY_KEY: &str = "EPanel/geometry";
/// Optional Linux Video4Linux2 module probe name (`module_exists("v4l2")`).
pub const V4L2_MODULE_NAME: &str = "v4l2";

/// Default dialog width in pixels (`resize(QSize(400, 280))`).
pub const DEFAULT_WIDTH: i32 = 400;
/// Default dialog height in pixels (`resize(QSize(400, 280))`).
pub const DEFAULT_HEIGHT: i32 = 280;
/// Fallback X position when main window is absent or `x <= 50`.
pub const DEFAULT_POS_X: i32 = 450;
/// Fallback Y position when main window is absent or `x <= 50`.
pub const DEFAULT_POS_Y: i32 = 0;
/// Minimum main window X coordinate before docking to its left side.
pub const MAIN_WINDOW_X_THRESHOLD: i32 = 50;
/// Horizontal gap between the dialog's right edge and the main window.
pub const MAIN_WINDOW_OFFSET_X: i32 = 10;

/// Root layout margins `(left, top, right, bottom)` (`setContentsMargins(0, 2, 0, 1)`).
pub const LAYOUT_MARGINS: (i32, i32, i32, i32) = (0, 2, 0, 1);
/// Root layout spacing (`setSpacing(3)`).
pub const LAYOUT_SPACING: i32 = 3;
/// Stretch column and factor for the Advanced audio sub-tab grid (`setColumnStretch(2, 10)`).
pub const ADVANCED_GRID_STRETCH: (usize, i32) = (2, 10);

const GEOMETRY_MAGIC: [u8; 4] = *b"VLCG";

/// Top-level tabs of `ExtendedDialog`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(usize)]
pub enum ExtendedTab {
    Audio = AUDIO_TAB,
    Video = VIDEO_TAB,
    Synchro = SYNCHRO_TAB,
    V4l2 = V4L2_TAB,
}

impl ExtendedTab {
    /// Converts a zero-based tab index to [`ExtendedTab`].
    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            AUDIO_TAB => Some(Self::Audio),
            VIDEO_TAB => Some(Self::Video),
            SYNCHRO_TAB => Some(Self::Synchro),
            V4L2_TAB => Some(Self::V4l2),
            _ => None,
        }
    }

    /// Returns the zero-based tab index.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Returns the localized tab title matching `extended.cpp`.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Audio => "Audio Effects",
            Self::Video => "Video Effects",
            Self::Synchro => "Synchronization",
            Self::V4l2 => "v4l2 controls",
        }
    }
}

/// Audio effect sub-tabs constructed inside the Audio Effects tab.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AudioSubTab {
    Equalizer,
    Compressor,
    Expander,
    Limiter,
    Spatializer,
    StereoWidener,
    Karaoke,
    Advanced,
}

impl AudioSubTab {
    /// All audio sub-tabs in insertion order.
    pub const ALL: [Self; 8] = [
        Self::Equalizer,
        Self::Compressor,
        Self::Expander,
        Self::Limiter,
        Self::Spatializer,
        Self::StereoWidener,
        Self::Karaoke,
        Self::Advanced,
    ];

    /// Returns the sub-tab label from `extended.cpp`.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Equalizer => "Equalizer",
            Self::Compressor => "Compressor",
            Self::Expander => "Expander",
            Self::Limiter => "Limiter",
            Self::Spatializer => "Spatializer",
            Self::StereoWidener => "Stereo Widener",
            Self::Karaoke => "Karaoke",
            Self::Advanced => "Advanced",
        }
    }
}

/// Sub-widgets inside the Audio Effects -> Advanced grid tab.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AdvancedAudioControl {
    PitchShifter,
    StereoPanner,
}

/// Platform window flag assigned to `ExtendedDialog` (`Qt::Drawer` vs `Qt::Tool`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WindowFlag {
    Drawer,
    Tool,
}

impl WindowFlag {
    /// Returns `Drawer` on macOS (`#ifdef __APPLE__`) and `Tool` elsewhere.
    pub const fn platform_default() -> Self {
        if cfg!(target_os = "macos") {
            Self::Drawer
        } else {
            Self::Tool
        }
    }
}

/// Focus policy applied to the Save/Apply button when switching tabs.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FocusPolicy {
    StrongFocus,
    NoFocus,
}

/// Size policy applied to the video effects tab (`QSizePolicy::Preferred, QSizePolicy::Maximum`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SizePolicy {
    Preferred,
    Maximum,
}

/// Subset of `PlayerController::PlayingState` observed by `ExtendedDialog::changedItem`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlayingState {
    #[default]
    Stopped,
    Playing,
    Paused,
    Started,
    Stopping,
}

/// Main interface window coordinates returned by `p_compositor->interfaceMainWindow()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct MainWindowRect {
    pub x: i32,
    pub y: i32,
}

/// Dialog window geometry persisted under `EPanel/geometry`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DialogGeometry {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub frame_width: i32,
}

impl Default for DialogGeometry {
    fn default() -> Self {
        Self {
            x: DEFAULT_POS_X,
            y: DEFAULT_POS_Y,
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            frame_width: DEFAULT_WIDTH,
        }
    }
}

impl DialogGeometry {
    /// Serializes geometry into a deterministic byte blob (`saveGeometry()`).
    pub fn to_bytes(self) -> Vec<u8> {
        let mut out = Vec::with_capacity(24);
        out.extend_from_slice(&GEOMETRY_MAGIC);
        out.extend_from_slice(&self.x.to_le_bytes());
        out.extend_from_slice(&self.y.to_le_bytes());
        out.extend_from_slice(&self.width.to_le_bytes());
        out.extend_from_slice(&self.height.to_le_bytes());
        out.extend_from_slice(&self.frame_width.to_le_bytes());
        out
    }

    /// Deserializes geometry bytes (`restoreGeometry()`), returning `None` if invalid.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != 24 || bytes[0..4] != GEOMETRY_MAGIC {
            return None;
        }
        let read_i32 = |offset: usize| -> i32 {
            let chunk: [u8; 4] = [
                bytes[offset],
                bytes[offset + 1],
                bytes[offset + 2],
                bytes[offset + 3],
            ];
            i32::from_le_bytes(chunk)
        };
        let width = read_i32(12);
        let height = read_i32(16);
        let frame_width = read_i32(20);
        if width <= 0 || height <= 0 || frame_width <= 0 {
            return None;
        }
        Some(Self {
            x: read_i32(4),
            y: read_i32(8),
            width,
            height,
            frame_width,
        })
    }
}

/// Variant value staged in `m_hashConfigs` (`QVariant` in `extended.cpp`).
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigValue {
    String(String),
    Int(i64),
    Bool(bool),
    Float(f32),
    Double(f64),
    Unsupported,
}

impl TryFrom<VlcValue> for ConfigValue {
    type Error = VlcError;

    fn try_from(value: VlcValue) -> VlcResult<Self> {
        match value {
            VlcValue::Bool(b) => Ok(Self::Bool(b)),
            VlcValue::Int(i) => Ok(Self::Int(i)),
            VlcValue::Float(f) => Ok(Self::Float(f)),
            VlcValue::String(s) => Ok(Self::String(s)),
            VlcValue::Coords { .. } | VlcValue::Void => Err(VlcError::BadVar),
        }
    }
}

impl TryFrom<ConfigValue> for VlcValue {
    type Error = VlcError;

    fn try_from(value: ConfigValue) -> VlcResult<Self> {
        match value {
            ConfigValue::Bool(b) => Ok(Self::Bool(b)),
            ConfigValue::Int(i) => Ok(Self::Int(i)),
            ConfigValue::Float(f) => Ok(Self::Float(f)),
            ConfigValue::Double(d) => Ok(Self::Float(d as f32)),
            ConfigValue::String(s) => Ok(Self::String(s)),
            ConfigValue::Unsupported => Err(VlcError::BadVar),
        }
    }
}

/// State of the bottom `&Save` (`m_applyButton`) push button.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ApplyButtonState {
    pub label: &'static str,
    pub visible: bool,
    pub enabled: bool,
    pub focus_policy: FocusPolicy,
}

impl Default for ApplyButtonState {
    fn default() -> Self {
        Self {
            label: "&Save",
            visible: true,
            enabled: false,
            focus_policy: FocusPolicy::StrongFocus,
        }
    }
}

/// State for `SyncControls` (`syncW`), tracking resets on `PLAYING_STATE_STOPPED`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SyncControlsState {
    pub dirty: bool,
    pub clean_count: u64,
}

impl SyncControlsState {
    /// Mirrors `syncW->clean()`.
    pub fn clean(&mut self) {
        self.dirty = false;
        self.clean_count = self.clean_count.saturating_add(1);
    }
}

/// State for `ExtVideo` (`videoEffect`), tracking resets on `PLAYING_STATE_STOPPED`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ExtVideoState {
    pub dirty: bool,
    pub clean_count: u64,
    pub vertical_size_policy: Option<SizePolicy>,
    pub horizontal_size_policy: Option<SizePolicy>,
}

impl ExtVideoState {
    /// Mirrors `videoEffect->clean()`.
    pub fn clean(&mut self) {
        self.dirty = false;
        self.clean_count = self.clean_count.saturating_add(1);
    }
}

/// Descriptor for a registered top-level tab in `mainTabW`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TabDescriptor {
    pub tab: ExtendedTab,
    pub title: &'static str,
}

/// Host abstraction for VLC configuration, module probing, and Qt settings persistence.
pub trait ConfigBackend {
    /// Mirrors `var_InheritFloat(p_intf, name)`.
    fn inherit_float(&self, name: &str) -> f32;
    /// Mirrors `module_exists(name)`.
    fn module_exists(&self, name: &str) -> bool;
    /// Mirrors `config_FindConfig(name) != NULL`.
    fn find_config(&self, name: &str) -> bool;
    /// Mirrors `config_PutPsz(name, value)`.
    fn put_psz(&mut self, name: &str, value: &str);
    /// Mirrors `config_PutInt(name, value)`.
    fn put_int(&mut self, name: &str, value: i64);
    /// Mirrors `config_PutFloat(name, value)`.
    fn put_float(&mut self, name: &str, value: f32);
    /// Mirrors `config_SaveConfigFile(p_intf)`.
    fn save_config_file(&mut self) -> VlcResult<()>;
    /// Mirrors `getSettings()->value(key).toByteArray()`.
    fn settings_value(&self, key: &str) -> Option<Vec<u8>>;
    /// Mirrors `getSettings()->setValue(key, value)`.
    fn set_settings_value(&mut self, key: &str, value: Vec<u8>);
}

/// In-memory [`ConfigBackend`] implementation for standalone execution and unit tests.
#[derive(Debug, Clone, Default)]
pub struct InMemoryConfigBackend {
    pub inherited_floats: HashMap<String, f32>,
    pub modules: HashMap<String, bool>,
    pub known_configs: HashMap<String, ConfigValue>,
    pub settings: HashMap<String, Vec<u8>>,
    pub save_file_count: u64,
}

impl InMemoryConfigBackend {
    /// Creates an empty backend with default opacity `1.0`.
    pub fn new() -> Self {
        let mut inherited_floats = HashMap::new();
        inherited_floats.insert(QT_OPACITY_VAR.to_string(), 1.0);
        Self {
            inherited_floats,
            ..Self::default()
        }
    }

    /// Registers a valid configuration key with an initial value.
    pub fn register_config(&mut self, name: impl Into<String>, initial: ConfigValue) {
        self.known_configs.insert(name.into(), initial);
    }

    /// Sets whether a VLC module is present (e.g. `"v4l2"`).
    pub fn set_module_exists(&mut self, name: impl Into<String>, exists: bool) {
        self.modules.insert(name.into(), exists);
    }
}

impl ConfigBackend for InMemoryConfigBackend {
    fn inherit_float(&self, name: &str) -> f32 {
        self.inherited_floats.get(name).copied().unwrap_or(1.0)
    }

    fn module_exists(&self, name: &str) -> bool {
        self.modules.get(name).copied().unwrap_or(false)
    }

    fn find_config(&self, name: &str) -> bool {
        self.known_configs.contains_key(name)
    }

    fn put_psz(&mut self, name: &str, value: &str) {
        self.known_configs
            .insert(name.to_string(), ConfigValue::String(value.to_string()));
    }

    fn put_int(&mut self, name: &str, value: i64) {
        self.known_configs
            .insert(name.to_string(), ConfigValue::Int(value));
    }

    fn put_float(&mut self, name: &str, value: f32) {
        self.known_configs
            .insert(name.to_string(), ConfigValue::Float(value));
    }

    fn save_config_file(&mut self) -> VlcResult<()> {
        self.save_file_count = self.save_file_count.saturating_add(1);
        Ok(())
    }

    fn settings_value(&self, key: &str) -> Option<Vec<u8>> {
        self.settings.get(key).cloned()
    }

    fn set_settings_value(&mut self, key: &str, value: Vec<u8>) {
        self.settings.insert(key.to_string(), value);
    }
}

/// Port of `ExtendedDialog` (`modules/gui/qt/dialogs/extended/extended.cpp`).
#[derive(Debug, Clone)]
pub struct ExtendedDialog {
    pub window_flags: WindowFlag,
    pub window_opacity: f32,
    pub window_title: &'static str,
    pub window_role: &'static str,
    pub layout_margins: (i32, i32, i32, i32),
    pub layout_spacing: i32,
    pub visible: bool,
    pub geometry: DialogGeometry,
    pub tabs: Vec<TabDescriptor>,
    pub audio_sub_tabs: Vec<AudioSubTab>,
    pub advanced_controls: [AdvancedAudioControl; 2],
    pub advanced_grid_stretch: (usize, i32),
    pub current_tab_index: usize,
    pub apply_button: ApplyButtonState,
    pub close_button_label: &'static str,
    pub sync_w: SyncControlsState,
    pub video_effect: ExtVideoState,
    hash_configs: [HashMap<String, ConfigValue>; 2],
}

impl ExtendedDialog {
    /// Constructs an `ExtendedDialog`, mirroring `ExtendedDialog::ExtendedDialog(qt_intf_t *)`.
    pub fn new(backend: &dyn ConfigBackend, main_window: Option<MainWindowRect>) -> Self {
        let window_flags = WindowFlag::platform_default();
        let window_opacity = backend.inherit_float(QT_OPACITY_VAR);

        let audio_sub_tabs = AudioSubTab::ALL.to_vec();

        let mut tabs = vec![
            TabDescriptor {
                tab: ExtendedTab::Audio,
                title: ExtendedTab::Audio.title(),
            },
            TabDescriptor {
                tab: ExtendedTab::Video,
                title: ExtendedTab::Video.title(),
            },
            TabDescriptor {
                tab: ExtendedTab::Synchro,
                title: ExtendedTab::Synchro.title(),
            },
        ];

        if backend.module_exists(V4L2_MODULE_NAME) {
            tabs.push(TabDescriptor {
                tab: ExtendedTab::V4l2,
                title: ExtendedTab::V4l2.title(),
            });
        }

        let geometry = match backend
            .settings_value(SETTINGS_GEOMETRY_KEY)
            .and_then(|bytes| DialogGeometry::from_bytes(&bytes))
        {
            Some(restored) => restored,
            None => {
                let mut geom = DialogGeometry {
                    width: DEFAULT_WIDTH,
                    height: DEFAULT_HEIGHT,
                    frame_width: DEFAULT_WIDTH,
                    x: DEFAULT_POS_X,
                    y: DEFAULT_POS_Y,
                };
                if let Some(win) = main_window {
                    if win.x > MAIN_WINDOW_X_THRESHOLD {
                        geom.x = win.x - geom.frame_width - MAIN_WINDOW_OFFSET_X;
                        geom.y = win.y;
                    }
                }
                geom
            }
        };

        Self {
            window_flags,
            window_opacity,
            window_title: WINDOW_TITLE,
            window_role: WINDOW_ROLE,
            layout_margins: LAYOUT_MARGINS,
            layout_spacing: LAYOUT_SPACING,
            visible: false,
            geometry,
            tabs,
            audio_sub_tabs,
            advanced_controls: [
                AdvancedAudioControl::PitchShifter,
                AdvancedAudioControl::StereoPanner,
            ],
            advanced_grid_stretch: ADVANCED_GRID_STRETCH,
            current_tab_index: AUDIO_TAB,
            apply_button: ApplyButtonState::default(),
            close_button_label: "&Close",
            sync_w: SyncControlsState::default(),
            video_effect: ExtVideoState {
                horizontal_size_policy: Some(SizePolicy::Preferred),
                vertical_size_policy: Some(SizePolicy::Maximum),
                ..ExtVideoState::default()
            },
            hash_configs: [HashMap::new(), HashMap::new()],
        }
    }

    /// Persists dialog geometry (`~ExtendedDialog()`).
    pub fn save_geometry(&self, backend: &mut dyn ConfigBackend) {
        backend.set_settings_value(SETTINGS_GEOMETRY_KEY, self.geometry.to_bytes());
    }

    /// Mirrors `ExtendedDialog::showTab(int i)`.
    pub fn show_tab(&mut self, index: usize) -> VlcResult<()> {
        if index >= self.tabs.len() {
            return Err(VlcError::InvalidArg(format!(
                "tab index {index} out of bounds ({} tabs)",
                self.tabs.len()
            )));
        }
        if self.current_tab_index != index {
            self.current_tab_index = index;
            self.current_tab_changed(index);
        }
        self.visible = true;
        Ok(())
    }

    /// Mirrors `ExtendedDialog::currentTab()`.
    pub const fn current_tab(&self) -> usize {
        self.current_tab_index
    }

    /// Mirrors `ExtendedDialog::close()` (connected to `buttonBox::rejected`).
    pub fn close(&mut self) {
        self.visible = false;
    }

    /// Mirrors `ExtendedDialog::changedItem(PlayerController::PlayingState)`.
    pub fn changed_item(&mut self, status: PlayingState) {
        if status != PlayingState::Stopped {
            return;
        }
        self.sync_w.clean();
        self.video_effect.clean();
    }

    /// Mirrors `ExtendedDialog::currentTabChanged(int i)`.
    pub fn current_tab_changed(&mut self, index: usize) {
        self.current_tab_index = index;
        if index == AUDIO_TAB || index == VIDEO_TAB {
            self.apply_button.visible = true;
            self.apply_button.enabled = !self.hash_configs[index].is_empty();
            self.apply_button.focus_policy = FocusPolicy::StrongFocus;
        } else {
            self.apply_button.visible = false;
            self.apply_button.focus_policy = FocusPolicy::NoFocus;
        }
    }

    /// Mirrors `ExtendedDialog::putAudioConfig(const QString& name, const QVariant value)`.
    pub fn put_audio_config(&mut self, name: impl Into<String>, value: ConfigValue) {
        self.hash_configs[AUDIO_TAB].insert(name.into(), value);
        self.apply_button.enabled = true;
    }

    /// Mirrors `ExtendedDialog::putVideoConfig(const QString& name, const QVariant value)`.
    pub fn put_video_config(&mut self, name: impl Into<String>, value: ConfigValue) {
        self.hash_configs[VIDEO_TAB].insert(name.into(), value);
        self.apply_button.enabled = true;
    }

    /// Returns the number of staged unpersisted entries for `AUDIO_TAB` or `VIDEO_TAB`.
    pub fn pending_config_count(&self, tab_index: usize) -> usize {
        self.hash_configs.get(tab_index).map_or(0, HashMap::len)
    }

    /// Mirrors `ExtendedDialog::saveConfig()`.
    pub fn save_config(&mut self, backend: &mut dyn ConfigBackend) -> VlcResult<()> {
        let tab = self.current_tab();
        if tab != AUDIO_TAB && tab != VIDEO_TAB {
            return Err(VlcError::InvalidArg(format!(
                "save_config called on non-configurable tab {tab}"
            )));
        }

        for (key, value) in &self.hash_configs[tab] {
            if !backend.find_config(key) {
                continue;
            }
            match value {
                ConfigValue::String(s) => backend.put_psz(key, s),
                ConfigValue::Int(v) => backend.put_int(key, *v),
                ConfigValue::Bool(b) => backend.put_int(key, i64::from(*b)),
                ConfigValue::Float(f) => backend.put_float(key, *f),
                ConfigValue::Double(d) => backend.put_float(key, *d as f32),
                ConfigValue::Unsupported => return Err(VlcError::BadVar),
            }
        }

        backend.save_config_file()?;
        self.hash_configs[tab].clear();
        self.apply_button.enabled = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_construction_tabs_and_default_geometry() {
        let mut backend = InMemoryConfigBackend::new();
        backend
            .inherited_floats
            .insert(QT_OPACITY_VAR.to_string(), 0.85);
        backend.set_module_exists(V4L2_MODULE_NAME, false);

        let dlg_no_v4l2 =
            ExtendedDialog::new(&backend, Some(MainWindowRect { x: 600, y: 120 }));
        assert_eq!(dlg_no_v4l2.window_title, "Adjustments and Effects");
        assert_eq!(dlg_no_v4l2.window_role, "vlc-extended");
        assert!((dlg_no_v4l2.window_opacity - 0.85).abs() < 1e-6);
        assert_eq!(dlg_no_v4l2.tabs.len(), 3);
        assert_eq!(dlg_no_v4l2.audio_sub_tabs.len(), 8);
        assert_eq!(dlg_no_v4l2.geometry.x, 600 - 400 - 10);
        assert_eq!(dlg_no_v4l2.geometry.y, 120);

        backend.set_module_exists(V4L2_MODULE_NAME, true);
        let dlg_with_v4l2 =
            ExtendedDialog::new(&backend, Some(MainWindowRect { x: 50, y: 40 }));
        assert_eq!(dlg_with_v4l2.tabs.len(), 4);
        assert_eq!(dlg_with_v4l2.tabs[V4L2_TAB].tab, ExtendedTab::V4l2);
        assert_eq!(dlg_with_v4l2.geometry.x, DEFAULT_POS_X);
        assert_eq!(dlg_with_v4l2.geometry.y, DEFAULT_POS_Y);
    }

    #[test]
    fn test_tab_switching_and_apply_button_state() {
        let mut backend = InMemoryConfigBackend::new();
        backend.set_module_exists(V4L2_MODULE_NAME, true);
        let mut dlg = ExtendedDialog::new(&backend, None);

        assert!(!dlg.apply_button.enabled);
        assert!(dlg.apply_button.visible);

        dlg.put_audio_config("equalizer-preamp", ConfigValue::Float(6.0));
        assert!(dlg.apply_button.enabled);

        dlg.show_tab(VIDEO_TAB).unwrap();
        assert!(dlg.visible);
        assert_eq!(dlg.current_tab(), VIDEO_TAB);
        assert!(dlg.apply_button.visible);
        assert!(!dlg.apply_button.enabled);
        assert_eq!(dlg.apply_button.focus_policy, FocusPolicy::StrongFocus);

        dlg.show_tab(SYNCHRO_TAB).unwrap();
        assert!(!dlg.apply_button.visible);
        assert_eq!(dlg.apply_button.focus_policy, FocusPolicy::NoFocus);

        dlg.show_tab(AUDIO_TAB).unwrap();
        assert!(dlg.apply_button.visible);
        assert!(dlg.apply_button.enabled);
        assert_eq!(dlg.apply_button.focus_policy, FocusPolicy::StrongFocus);

        assert!(dlg.show_tab(99).is_err());
        dlg.close();
        assert!(!dlg.visible);
    }

    #[test]
    fn test_save_config_dispatches_types_and_clears_pending() {
        let mut backend = InMemoryConfigBackend::new();
        backend.register_config("equalizer-preset", ConfigValue::String("flat".into()));
        backend.register_config("equalizer-2pass", ConfigValue::Int(0));
        backend.register_config("compressor-rms-peak", ConfigValue::Float(0.0));
        backend.register_config("spatializer-width", ConfigValue::Float(0.0));

        let mut dlg = ExtendedDialog::new(&backend, None);
        dlg.put_audio_config("equalizer-preset", ConfigValue::String("rock".into()));
        dlg.put_audio_config("equalizer-2pass", ConfigValue::Bool(true));
        dlg.put_audio_config("compressor-rms-peak", ConfigValue::Float(0.5));
        dlg.put_audio_config("spatializer-width", ConfigValue::Double(1.25));
        dlg.put_audio_config("nonexistent-key", ConfigValue::Int(42));
        dlg.put_video_config("brightness", ConfigValue::Float(1.1));

        dlg.save_config(&mut backend).unwrap();

        assert_eq!(
            backend.known_configs.get("equalizer-preset"),
            Some(&ConfigValue::String("rock".into()))
        );
        assert_eq!(
            backend.known_configs.get("equalizer-2pass"),
            Some(&ConfigValue::Int(1))
        );
        assert_eq!(
            backend.known_configs.get("compressor-rms-peak"),
            Some(&ConfigValue::Float(0.5))
        );
        assert_eq!(
            backend.known_configs.get("spatializer-width"),
            Some(&ConfigValue::Float(1.25))
        );
        assert!(!backend.known_configs.contains_key("nonexistent-key"));
        assert_eq!(backend.save_file_count, 1);
        assert_eq!(dlg.pending_config_count(AUDIO_TAB), 0);
        assert_eq!(dlg.pending_config_count(VIDEO_TAB), 1);
        assert!(!dlg.apply_button.enabled);

        dlg.put_audio_config("equalizer-2pass", ConfigValue::Unsupported);
        assert_eq!(dlg.save_config(&mut backend), Err(VlcError::BadVar));
    }

    #[test]
    fn test_changed_item_and_geometry_roundtrip() {
        let mut backend = InMemoryConfigBackend::new();
        let mut dlg = ExtendedDialog::new(&backend, None);
        dlg.sync_w.dirty = true;
        dlg.video_effect.dirty = true;

        dlg.changed_item(PlayingState::Playing);
        assert!(dlg.sync_w.dirty);
        assert_eq!(dlg.sync_w.clean_count, 0);
        assert!(dlg.video_effect.dirty);
        assert_eq!(dlg.video_effect.clean_count, 0);

        dlg.changed_item(PlayingState::Stopped);
        assert!(!dlg.sync_w.dirty);
        assert_eq!(dlg.sync_w.clean_count, 1);
        assert!(!dlg.video_effect.dirty);
        assert_eq!(dlg.video_effect.clean_count, 1);

        dlg.geometry = DialogGeometry {
            x: 120,
            y: 240,
            width: 512,
            height: 360,
            frame_width: 520,
        };
        dlg.save_geometry(&mut backend);

        let restored = ExtendedDialog::new(&backend, None);
        assert_eq!(restored.geometry, dlg.geometry);
    }
}
