//! Pure-Rust port of `videolan/vlc` header `modules/gui/qt/dialogs/extended/extended.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/dialogs/extended/extended.hpp`
//! - Copyright (C) 2006 the VideoLAN team
//! - Authors: Clément Stenac <zorglub@videolan.org>
//! - License: GPL-2.0-or-later (compatible with MediaStrike's LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! Defines [`ExtendedDialog`], the undocked "Adjustments and Effects" dialog state
//! controller managing Audio Effects, Video Effects, Synchronization, and optional
//! V4L2 tabs, pending per-domain configuration deltas (`m_hashConfigs[2]`), and
//! apply/save/reset slot transitions.

use std::collections::{HashMap, HashSet};

use crate::prelude::*;

/// Upstream header guard constant (`QVLC_EXTENDED_DIALOG_H_`).
pub const QVLC_EXTENDED_DIALOG_H: u32 = 1;

/// Tab index for Audio Effects (`ExtendedDialog::AUDIO_TAB`).
pub const AUDIO_TAB: i32 = 0;
/// Tab index for Video Effects (`ExtendedDialog::VIDEO_TAB`).
pub const VIDEO_TAB: i32 = 1;
/// Tab index for Synchronization (`ExtendedDialog::SYNCHRO_TAB`).
pub const SYNCHRO_TAB: i32 = 2;
/// Tab index for V4L2 Controls (`ExtendedDialog::V4L2_TAB`).
pub const V4L2_TAB: i32 = 3;

/// Number of config delta buckets in `m_hashConfigs[2]` (Audio and Video).
pub const CONFIG_BUCKET_COUNT: usize = 2;

/// Default dialog width in logical pixels.
pub const DEFAULT_DIALOG_WIDTH: i32 = 400;
/// Default dialog height in logical pixels.
pub const DEFAULT_DIALOG_HEIGHT: i32 = 280;

/// Strongly-typed representation of the anonymous tab enum in `ExtendedDialog`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ExtendedTab {
    Audio = AUDIO_TAB,
    Video = VIDEO_TAB,
    Synchro = SYNCHRO_TAB,
    V4l2 = V4L2_TAB,
}

impl ExtendedTab {
    /// Returns the raw `i32` tab index matching upstream Qt `QTabWidget` indices.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }

    /// Returns the `usize` index if this tab owns a config bucket (`Audio` or `Video`).
    pub const fn config_bucket_index(self) -> Option<usize> {
        match self {
            Self::Audio => Some(AUDIO_TAB as usize),
            Self::Video => Some(VIDEO_TAB as usize),
            Self::Synchro | Self::V4l2 => None,
        }
    }

    /// Returns the upstream localized-source tab title.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Audio => "Audio Effects",
            Self::Video => "Video Effects",
            Self::Synchro => "Synchronization",
            Self::V4l2 => "v4l2 controls",
        }
    }
}

impl TryFrom<i32> for ExtendedTab {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            AUDIO_TAB => Ok(Self::Audio),
            VIDEO_TAB => Ok(Self::Video),
            SYNCHRO_TAB => Ok(Self::Synchro),
            V4L2_TAB => Ok(Self::V4l2),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown ExtendedDialog tab index: {value}"
            ))),
        }
    }
}

/// Mirror of `PlayerController::PlayingState` used by `ExtendedDialog::changedItem`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlayingState {
    #[default]
    Stopped,
    Playing,
    Paused,
    Stopping,
}

/// Mirror of `Qt::FocusPolicy` used for `m_applyButton`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FocusPolicy {
    #[default]
    NoFocus,
    TabFocus,
    ClickFocus,
    StrongFocus,
}

/// Window presentation flag corresponding to `Qt::Tool` / `Qt::Drawer`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowFlag {
    #[default]
    Tool,
    Drawer,
}

/// State model for `SyncControls *syncW` in `ExtendedDialog`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SyncControls {
    /// Audio track synchronization offset in VLC ticks (`vlc_tick_t`).
    pub audio_delay: VlcTick,
    /// Subtitle track synchronization offset in VLC ticks (`vlc_tick_t`).
    pub sub_delay: VlcTick,
    /// Subtitle playback speed factor scaled by 1000 (1000 = 1.0x).
    pub sub_speed_millifactor: i32,
    /// Number of times `clean()` was invoked.
    pub clean_count: u64,
}

impl SyncControls {
    pub fn new() -> Self {
        Self {
            audio_delay: 0,
            sub_delay: 0,
            sub_speed_millifactor: 1000,
            clean_count: 0,
        }
    }

    /// Mirrors `SyncControls::clean()` invoked when playback stops.
    pub fn clean(&mut self) {
        self.audio_delay = 0;
        self.sub_delay = 0;
        self.sub_speed_millifactor = 1000;
        self.clean_count = self.clean_count.saturating_add(1);
    }
}

/// State model for `ExtVideo *videoEffect` in `ExtendedDialog`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ExtVideo {
    /// Active transient video filter parameters keyed by option name.
    pub transient_options: HashMap<String, VlcValue>,
    /// Number of times `clean()` was invoked.
    pub clean_count: u64,
}

impl ExtVideo {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `ExtVideo::clean()` invoked when playback stops.
    pub fn clean(&mut self) {
        self.transient_options.clear();
        self.clean_count = self.clean_count.saturating_add(1);
    }
}

/// State model for `Equalizer *equal` in `ExtendedDialog`.
#[derive(Debug, Clone, PartialEq)]
pub struct Equalizer {
    pub enabled: bool,
    pub preamp_db: f32,
    pub bands_db: [f32; 10],
}

impl Default for Equalizer {
    fn default() -> Self {
        Self {
            enabled: false,
            preamp_db: 12.0,
            bands_db: [0.0; 10],
        }
    }
}

/// State model for `QPushButton *m_applyButton` ("&Save").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyButton {
    pub label: String,
    pub visible: bool,
    pub enabled: bool,
    pub focus_policy: FocusPolicy,
}

impl Default for ApplyButton {
    fn default() -> Self {
        Self {
            label: "&Save".to_string(),
            visible: true,
            enabled: false,
            focus_policy: FocusPolicy::StrongFocus,
        }
    }
}

/// Registered tab entry inside `QTabWidget *mainTabW`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabEntry {
    pub index: i32,
    pub title: String,
}

/// State model for `QTabWidget *mainTabW`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabWidget {
    pub tabs: Vec<TabEntry>,
    pub current_index: i32,
}

impl TabWidget {
    pub fn new(include_v4l2: bool) -> Self {
        let mut tabs = vec![
            TabEntry {
                index: AUDIO_TAB,
                title: ExtendedTab::Audio.title().to_string(),
            },
            TabEntry {
                index: VIDEO_TAB,
                title: ExtendedTab::Video.title().to_string(),
            },
            TabEntry {
                index: SYNCHRO_TAB,
                title: ExtendedTab::Synchro.title().to_string(),
            },
        ];
        if include_v4l2 {
            tabs.push(TabEntry {
                index: V4L2_TAB,
                title: ExtendedTab::V4l2.title().to_string(),
            });
        }
        Self {
            tabs,
            current_index: AUDIO_TAB,
        }
    }

    pub fn contains_index(&self, index: i32) -> bool {
        self.tabs.iter().any(|entry| entry.index == index)
    }
}

/// Window geometry state restored from or persisted to `EPanel/geometry`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DialogGeometry {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Default for DialogGeometry {
    fn default() -> Self {
        Self {
            x: 450,
            y: 0,
            width: DEFAULT_DIALOG_WIDTH,
            height: DEFAULT_DIALOG_HEIGHT,
        }
    }
}

/// Abstraction over VLC configuration persistence (`config_FindConfig`, `config_Put*`,
/// `config_SaveConfigFile`) used by [`ExtendedDialog::save_config`].
pub trait ConfigSink {
    fn find_config(&self, name: &str) -> bool;
    fn put_psz(&mut self, name: &str, value: &str) -> VlcResult<()>;
    fn put_int(&mut self, name: &str, value: i64) -> VlcResult<()>;
    fn put_float(&mut self, name: &str, value: f32) -> VlcResult<()>;
    fn save_config_file(&mut self) -> VlcResult<()>;
}

/// In-memory [`ConfigSink`] suitable for headless hosting and deterministic tests.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MemoryConfigSink {
    pub known_keys: Option<HashSet<String>>,
    pub values: HashMap<String, VlcValue>,
    pub flush_count: u64,
}

impl MemoryConfigSink {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_known_keys<I, S>(keys: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            known_keys: Some(keys.into_iter().map(Into::into).collect()),
            values: HashMap::new(),
            flush_count: 0,
        }
    }
}

impl ConfigSink for MemoryConfigSink {
    fn find_config(&self, name: &str) -> bool {
        match &self.known_keys {
            Some(keys) => keys.contains(name),
            None => true,
        }
    }

    fn put_psz(&mut self, name: &str, value: &str) -> VlcResult<()> {
        self.values
            .insert(name.to_string(), VlcValue::String(value.to_string()));
        Ok(())
    }

    fn put_int(&mut self, name: &str, value: i64) -> VlcResult<()> {
        self.values.insert(name.to_string(), VlcValue::Int(value));
        Ok(())
    }

    fn put_float(&mut self, name: &str, value: f32) -> VlcResult<()> {
        self.values.insert(name.to_string(), VlcValue::Float(value));
        Ok(())
    }

    fn save_config_file(&mut self) -> VlcResult<()> {
        self.flush_count = self.flush_count.saturating_add(1);
        Ok(())
    }
}

/// Undocked "Adjustments and Effects" extended controls dialog (`ExtendedDialog`).
#[derive(Debug, Clone, PartialEq)]
pub struct ExtendedDialog {
    sync_w: SyncControls,
    video_effect: ExtVideo,
    equal: Equalizer,
    main_tab_w: TabWidget,
    m_apply_button: ApplyButton,
    m_hash_configs: [HashMap<String, VlcValue>; CONFIG_BUCKET_COUNT],
    visible: bool,
    window_title: String,
    window_role: String,
    window_flag: WindowFlag,
    window_opacity: f32,
    geometry: DialogGeometry,
}

impl Default for ExtendedDialog {
    fn default() -> Self {
        Self::new(false)
    }
}

impl ExtendedDialog {
    /// Upstream tab constant `AUDIO_TAB`.
    pub const AUDIO_TAB: i32 = AUDIO_TAB;
    /// Upstream tab constant `VIDEO_TAB`.
    pub const VIDEO_TAB: i32 = VIDEO_TAB;
    /// Upstream tab constant `SYNCHRO_TAB`.
    pub const SYNCHRO_TAB: i32 = SYNCHRO_TAB;
    /// Upstream tab constant `V4L2_TAB`.
    pub const V4L2_TAB: i32 = V4L2_TAB;

    /// Constructs a new [`ExtendedDialog`] mirroring `ExtendedDialog::ExtendedDialog(qt_intf_t *)`.
    pub fn new(v4l2_available: bool) -> Self {
        let window_flag = if cfg!(target_os = "macos") {
            WindowFlag::Drawer
        } else {
            WindowFlag::Tool
        };
        Self {
            sync_w: SyncControls::new(),
            video_effect: ExtVideo::new(),
            equal: Equalizer::default(),
            main_tab_w: TabWidget::new(v4l2_available),
            m_apply_button: ApplyButton::default(),
            m_hash_configs: [HashMap::new(), HashMap::new()],
            visible: false,
            window_title: "Adjustments and Effects".to_string(),
            window_role: "vlc-extended".to_string(),
            window_flag,
            window_opacity: 1.0,
            geometry: DialogGeometry::default(),
        }
    }

    /// Mirrors `void ExtendedDialog::showTab(int i)`.
    ///
    /// Selects tab `i`, updates save-button state if the active tab changed, and
    /// marks the dialog visible.
    pub fn show_tab(&mut self, i: i32) -> VlcResult<()> {
        if !self.main_tab_w.contains_index(i) {
            return Err(VlcError::InvalidArg(format!(
                "tab index {i} is not registered in ExtendedDialog"
            )));
        }
        if self.main_tab_w.current_index != i {
            self.main_tab_w.current_index = i;
            self.current_tab_changed(i);
        }
        self.visible = true;
        Ok(())
    }

    /// Mirrors `int ExtendedDialog::currentTab()`.
    pub fn current_tab(&self) -> i32 {
        self.main_tab_w.current_index
    }

    /// Returns the active tab as an [`ExtendedTab`] when valid.
    pub fn current_tab_enum(&self) -> VlcResult<ExtendedTab> {
        ExtendedTab::try_from(self.main_tab_w.current_index)
    }

    /// Returns whether the dialog is currently shown.
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Hides the dialog (`close()` / `hide()`).
    pub fn hide(&mut self) {
        self.visible = false;
    }

    /// Returns the window title (`"Adjustments and Effects"`).
    pub fn window_title(&self) -> &str {
        &self.window_title
    }

    /// Returns the window role (`"vlc-extended"`).
    pub fn window_role(&self) -> &str {
        &self.window_role
    }

    /// Returns the window presentation flag (`Tool` or `Drawer`).
    pub fn window_flag(&self) -> WindowFlag {
        self.window_flag
    }

    /// Returns the configured window opacity in `[0.0, 1.0]`.
    pub fn window_opacity(&self) -> f32 {
        self.window_opacity
    }

    /// Sets the window opacity clamped to `[0.0, 1.0]`.
    pub fn set_window_opacity(&mut self, opacity: f32) {
        self.window_opacity = opacity.clamp(0.0, 1.0);
    }

    /// Returns the current dialog geometry.
    pub fn geometry(&self) -> DialogGeometry {
        self.geometry
    }

    /// Updates dialog geometry.
    pub fn set_geometry(&mut self, geometry: DialogGeometry) {
        self.geometry = geometry;
    }

    /// Returns a read-only view of the `SyncControls` panel state.
    pub fn sync_controls(&self) -> &SyncControls {
        &self.sync_w
    }

    /// Returns a mutable view of the `SyncControls` panel state.
    pub fn sync_controls_mut(&mut self) -> &mut SyncControls {
        &mut self.sync_w
    }

    /// Returns a read-only view of the `ExtVideo` panel state.
    pub fn video_effect(&self) -> &ExtVideo {
        &self.video_effect
    }

    /// Returns a mutable view of the `ExtVideo` panel state.
    pub fn video_effect_mut(&mut self) -> &mut ExtVideo {
        &mut self.video_effect
    }

    /// Returns a read-only view of the `Equalizer` panel state.
    pub fn equalizer(&self) -> &Equalizer {
        &self.equal
    }

    /// Returns a mutable view of the `Equalizer` panel state.
    pub fn equalizer_mut(&mut self) -> &mut Equalizer {
        &mut self.equal
    }

    /// Returns a read-only view of `mainTabW`.
    pub fn main_tab_widget(&self) -> &TabWidget {
        &self.main_tab_w
    }

    /// Returns a read-only view of `m_applyButton`.
    pub fn apply_button(&self) -> &ApplyButton {
        &self.m_apply_button
    }

    /// Returns pending un-saved config entries for `Audio` or `Video` tabs.
    pub fn pending_configs(&self, tab: ExtendedTab) -> Option<&HashMap<String, VlcValue>> {
        tab.config_bucket_index()
            .map(|idx| &self.m_hash_configs[idx])
    }

    /// Slot mirror: `void ExtendedDialog::changedItem(PlayerController::PlayingState i_status)`.
    ///
    /// Resets `syncW` and `videoEffect` transient controls when playback stops.
    pub fn changed_item(&mut self, status: PlayingState) {
        if status != PlayingState::Stopped {
            return;
        }
        self.sync_w.clean();
        self.video_effect.clean();
    }

    /// Slot mirror: `void ExtendedDialog::currentTabChanged(int i)`.
    ///
    /// Shows and conditionally enables the Save button only on `AUDIO_TAB` and `VIDEO_TAB`.
    pub fn current_tab_changed(&mut self, i: i32) {
        if i == AUDIO_TAB || i == VIDEO_TAB {
            let bucket = &self.m_hash_configs[i as usize];
            self.m_apply_button.visible = true;
            self.m_apply_button.enabled = !bucket.is_empty();
            self.m_apply_button.focus_policy = FocusPolicy::StrongFocus;
        } else {
            self.m_apply_button.visible = false;
            self.m_apply_button.focus_policy = FocusPolicy::NoFocus;
        }
    }

    /// Slot mirror: `void ExtendedDialog::putAudioConfig(const QString& name, const QVariant value)`.
    pub fn put_audio_config(&mut self, name: impl Into<String>, value: VlcValue) {
        self.m_hash_configs[AUDIO_TAB as usize].insert(name.into(), value);
        self.m_apply_button.enabled = true;
    }

    /// Slot mirror: `void ExtendedDialog::putVideoConfig(const QString& name, const QVariant value)`.
    pub fn put_video_config(&mut self, name: impl Into<String>, value: VlcValue) {
        self.m_hash_configs[VIDEO_TAB as usize].insert(name.into(), value);
        self.m_apply_button.enabled = true;
    }

    /// Slot mirror: `void ExtendedDialog::saveConfig()`.
    ///
    /// Flushes all pending configuration keys for the active Audio or Video tab into
    /// `sink`, calls `save_config_file()`, clears the tab's pending map, and disables
    /// the Save button. Returns the number of persisted keys.
    pub fn save_config<S: ConfigSink>(&mut self, sink: &mut S) -> VlcResult<usize> {
        let tab = self.current_tab();
        if tab != AUDIO_TAB && tab != VIDEO_TAB {
            return Err(VlcError::InvalidArg(format!(
                "save_config requires AUDIO_TAB or VIDEO_TAB, got tab {tab}"
            )));
        }

        let bucket_idx = tab as usize;
        let mut persisted = 0usize;

        for (key, value) in &self.m_hash_configs[bucket_idx] {
            if !sink.find_config(key) {
                continue;
            }
            match value {
                VlcValue::String(s) => sink.put_psz(key, s)?,
                VlcValue::Int(n) => sink.put_int(key, *n)?,
                VlcValue::Bool(b) => sink.put_int(key, i64::from(*b))?,
                VlcValue::Float(f) => sink.put_float(key, *f)?,
                VlcValue::Coords { .. } | VlcValue::Void => return Err(VlcError::BadVar),
            }
            persisted += 1;
        }

        sink.save_config_file()?;
        self.m_hash_configs[bucket_idx].clear();
        self.m_apply_button.enabled = false;
        Ok(persisted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_constants_and_v4l2_registration() {
        assert_eq!(AUDIO_TAB, 0);
        assert_eq!(VIDEO_TAB, 1);
        assert_eq!(SYNCHRO_TAB, 2);
        assert_eq!(V4L2_TAB, 3);

        let without_v4l2 = ExtendedDialog::new(false);
        assert!(!without_v4l2.main_tab_widget().contains_index(V4L2_TAB));
        assert_eq!(without_v4l2.current_tab(), AUDIO_TAB);

        let mut with_v4l2 = ExtendedDialog::new(true);
        assert!(with_v4l2.main_tab_widget().contains_index(V4L2_TAB));
        with_v4l2.show_tab(V4L2_TAB).expect("v4l2 tab registered");
        assert!(with_v4l2.is_visible());
        assert_eq!(with_v4l2.current_tab(), V4L2_TAB);
        assert!(!with_v4l2.apply_button().visible);
        assert_eq!(with_v4l2.apply_button().focus_policy, FocusPolicy::NoFocus);
    }

    #[test]
    fn changed_item_cleans_only_on_stopped() {
        let mut dlg = ExtendedDialog::new(false);
        dlg.sync_controls_mut().audio_delay = vlc_tick_from_ms(250);
        dlg.sync_controls_mut().sub_delay = vlc_tick_from_ms(-100);
        dlg.video_effect_mut()
            .transient_options
            .insert("sepia-intensity".to_string(), VlcValue::Int(128));

        dlg.changed_item(PlayingState::Playing);
        assert_eq!(dlg.sync_controls().audio_delay, vlc_tick_from_ms(250));
        assert_eq!(dlg.video_effect().clean_count, 0);

        dlg.changed_item(PlayingState::Stopped);
        assert_eq!(dlg.sync_controls().audio_delay, 0);
        assert_eq!(dlg.sync_controls().sub_delay, 0);
        assert_eq!(dlg.sync_controls().clean_count, 1);
        assert!(dlg.video_effect().transient_options.is_empty());
        assert_eq!(dlg.video_effect().clean_count, 1);
    }

    #[test]
    fn put_and_save_config_per_tab_isolation() {
        let mut dlg = ExtendedDialog::new(false);
        dlg.put_audio_config("equalizer-preset", VlcValue::String("rock".into()));
        dlg.put_audio_config("equalizer-preamp", VlcValue::Float(6.5));
        assert!(dlg.apply_button().enabled);

        dlg.show_tab(VIDEO_TAB).unwrap();
        assert!(dlg.apply_button().visible);
        assert!(!dlg.apply_button().enabled);

        dlg.put_video_config("transform-type", VlcValue::String("90".into()));
        dlg.put_video_config("invert", VlcValue::Bool(true));
        dlg.put_video_config("unknown-key", VlcValue::Int(42));
        assert!(dlg.apply_button().enabled);

        let mut sink = MemoryConfigSink::with_known_keys(["transform-type", "invert"]);
        let saved = dlg.save_config(&mut sink).unwrap();
        assert_eq!(saved, 2);
        assert_eq!(sink.flush_count, 1);
        assert_eq!(
            sink.values.get("transform-type"),
            Some(&VlcValue::String("90".into()))
        );
        assert_eq!(sink.values.get("invert"), Some(&VlcValue::Int(1)));
        assert!(!dlg.apply_button().enabled);
        assert!(dlg.pending_configs(ExtendedTab::Video).unwrap().is_empty());
        assert_eq!(dlg.pending_configs(ExtendedTab::Audio).unwrap().len(), 2);

        dlg.show_tab(SYNCHRO_TAB).unwrap();
        assert!(dlg.save_config(&mut sink).is_err());
    }
}
