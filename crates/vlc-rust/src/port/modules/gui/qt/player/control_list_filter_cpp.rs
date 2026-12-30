//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/player/control_list_filter.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/player/control_list_filter.cpp` (and companion declarations in
//!   `control_list_filter.hpp` / `control_list_model.hpp`)
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - Author: Benjamin Arnaud <bunjee@omega.gg>
//! - License: GPL-2.0-or-later (compatible with upstream LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Filters player control bar items from a `ControlListModel` based on the active media's
//! capabilities (`PlayerController`) and main UI context (`MainCtx`), automatically invalidating
//! the filter when relevant player capability signals fire.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Item data role used to query the `ControlType` integer ID from `ControlListModel`.
///
/// Mirrors `ControlListModel::ID_ROLE = Qt::UserRole` (`0x0100`).
pub const ID_ROLE: i32 = 0x0100;

/// Control item identifiers defined by `ControlListModel::ControlType`.
///
/// Discriminant values are preserved verbatim from `control_list_model.hpp` so persisted
/// user toolbar configurations remain binary-compatible.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum ControlType {
    PlayButton = 0x00,
    StopButton = 0x01,
    OpenButton = 0x02,
    PreviousButton = 0x03,
    NextButton = 0x04,
    SlowerButton = 0x05,
    FasterButton = 0x06,
    FullscreenButton = 0x07,
    ExtendedButton = 0x08,
    PlaylistButton = 0x09,
    SnapshotButton = 0x0A,
    RecordButton = 0x0B,
    AtoBButton = 0x0C,
    FrameNextButton = 0x0D,
    SkipBackButton = 0x0E,
    SkipFwButton = 0x0F,
    QuitButton = 0x10,
    RandomButton = 0x11,
    LoopButton = 0x12,
    InfoButton = 0x13,
    LangButton = 0x14,
    MenuButton = 0x15,
    BackButton = 0x16,
    ChapterPreviousButton = 0x17,
    ChapterNextButton = 0x18,
    ButtonMax = 0x19,
    PlayerSwitchButton = 0x1A,
    ArtworkInfo = 0x1B,
    PlaybackSpeedButton = 0x1C,
    HighResolutionTimeWidget = 0x1D,
    FramePrevButton = 0x1E,
    Reserved0x1F = 0x1F,

    Splitter = 0x20,
    Volume = 0x21,
    TeletextButtons = 0x22,
    AspectRatioCombobox = 0x23,
    DvdMenusButton = 0x24,
    ReverseButton = 0x25,
    BookmarkButton = 0x26,
    RendererButton = 0x27,
    NavigationButtons = 0x28,
    ProgramButton = 0x29,
    NavigationBox = 0x2A,
    VolumeLegacy = 0x2B,
    Reserved0x2C = 0x2C,
    Reserved0x2D = 0x2D,
    Reserved0x2E = 0x2E,
    Reserved0x2F = 0x2F,
    Reserved0x30 = 0x30,
    Reserved0x31 = 0x31,
    Reserved0x32 = 0x32,
    Reserved0x33 = 0x33,
    Reserved0x34 = 0x34,
    Reserved0x35 = 0x35,
    Reserved0x36 = 0x36,
    Reserved0x37 = 0x37,
    Reserved0x38 = 0x38,
    Reserved0x39 = 0x39,
    Reserved0x3A = 0x3A,
    Reserved0x3B = 0x3B,
    Reserved0x3C = 0x3C,
    Reserved0x3D = 0x3D,
    Reserved0x3E = 0x3E,
    Reserved0x3F = 0x3F,

    WidgetSpacer = 0x40,
    WidgetSpacerExtend = 0x41,
    WidgetMax = 0x42,
}

impl ControlType {
    /// Converts a raw integer control ID into `ControlType`, if valid.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0x00 => Some(Self::PlayButton),
            0x01 => Some(Self::StopButton),
            0x02 => Some(Self::OpenButton),
            0x03 => Some(Self::PreviousButton),
            0x04 => Some(Self::NextButton),
            0x05 => Some(Self::SlowerButton),
            0x06 => Some(Self::FasterButton),
            0x07 => Some(Self::FullscreenButton),
            0x08 => Some(Self::ExtendedButton),
            0x09 => Some(Self::PlaylistButton),
            0x0A => Some(Self::SnapshotButton),
            0x0B => Some(Self::RecordButton),
            0x0C => Some(Self::AtoBButton),
            0x0D => Some(Self::FrameNextButton),
            0x0E => Some(Self::SkipBackButton),
            0x0F => Some(Self::SkipFwButton),
            0x10 => Some(Self::QuitButton),
            0x11 => Some(Self::RandomButton),
            0x12 => Some(Self::LoopButton),
            0x13 => Some(Self::InfoButton),
            0x14 => Some(Self::LangButton),
            0x15 => Some(Self::MenuButton),
            0x16 => Some(Self::BackButton),
            0x17 => Some(Self::ChapterPreviousButton),
            0x18 => Some(Self::ChapterNextButton),
            0x19 => Some(Self::ButtonMax),
            0x1A => Some(Self::PlayerSwitchButton),
            0x1B => Some(Self::ArtworkInfo),
            0x1C => Some(Self::PlaybackSpeedButton),
            0x1D => Some(Self::HighResolutionTimeWidget),
            0x1E => Some(Self::FramePrevButton),
            0x1F => Some(Self::Reserved0x1F),
            0x20 => Some(Self::Splitter),
            0x21 => Some(Self::Volume),
            0x22 => Some(Self::TeletextButtons),
            0x23 => Some(Self::AspectRatioCombobox),
            0x24 => Some(Self::DvdMenusButton),
            0x25 => Some(Self::ReverseButton),
            0x26 => Some(Self::BookmarkButton),
            0x27 => Some(Self::RendererButton),
            0x28 => Some(Self::NavigationButtons),
            0x29 => Some(Self::ProgramButton),
            0x2A => Some(Self::NavigationBox),
            0x2B => Some(Self::VolumeLegacy),
            0x2C => Some(Self::Reserved0x2C),
            0x2D => Some(Self::Reserved0x2D),
            0x2E => Some(Self::Reserved0x2E),
            0x2F => Some(Self::Reserved0x2F),
            0x30 => Some(Self::Reserved0x30),
            0x31 => Some(Self::Reserved0x31),
            0x32 => Some(Self::Reserved0x32),
            0x33 => Some(Self::Reserved0x33),
            0x34 => Some(Self::Reserved0x34),
            0x35 => Some(Self::Reserved0x35),
            0x36 => Some(Self::Reserved0x36),
            0x37 => Some(Self::Reserved0x37),
            0x38 => Some(Self::Reserved0x38),
            0x39 => Some(Self::Reserved0x39),
            0x3A => Some(Self::Reserved0x3A),
            0x3B => Some(Self::Reserved0x3B),
            0x3C => Some(Self::Reserved0x3C),
            0x3D => Some(Self::Reserved0x3D),
            0x3E => Some(Self::Reserved0x3E),
            0x3F => Some(Self::Reserved0x3F),
            0x40 => Some(Self::WidgetSpacer),
            0x41 => Some(Self::WidgetSpacerExtend),
            0x42 => Some(Self::WidgetMax),
            _ => None,
        }
    }
}

impl TryFrom<i32> for ControlType {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        Self::from_i32(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown ControlType id: {value}")))
    }
}

/// Source list model holding toolbar/player controls, mirroring `ControlListModel`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ControlListModel {
    entries: Vec<VlcValue>,
}

impl ControlListModel {
    /// Creates a `ControlListModel` from a sequence of strongly-typed `ControlType` items.
    pub fn new(controls: Vec<ControlType>) -> Self {
        let entries = controls
            .into_iter()
            .map(|c| VlcValue::Int(c as i32 as i64))
            .collect();
        Self { entries }
    }

    /// Creates a `ControlListModel` from raw `VlcValue` entries (including `VlcValue::Void`
    /// to represent invalid/empty role data).
    pub fn from_values(entries: Vec<VlcValue>) -> Self {
        Self { entries }
    }

    /// Returns the number of rows in the source model.
    pub fn row_count(&self) -> usize {
        self.entries.len()
    }

    /// Retrieves role data for `row`. Returns `VlcValue::Void` when `row` is out of bounds
    /// or `role != ID_ROLE`.
    pub fn data(&self, row: i32, role: i32) -> VlcValue {
        if role != ID_ROLE || row < 0 {
            return VlcValue::Void;
        }
        self.entries
            .get(row as usize)
            .cloned()
            .unwrap_or(VlcValue::Void)
    }

    /// Replaces the control list from raw integer IDs.
    pub fn set_controls(&mut self, list: &[i32]) {
        self.entries = list.iter().map(|&id| VlcValue::Int(id as i64)).collect();
    }

    /// Returns integer IDs for entries that hold integer control values.
    pub fn get_controls(&self) -> Vec<i32> {
        self.entries
            .iter()
            .filter_map(|v| match v {
                VlcValue::Int(n) => i32::try_from(*n).ok(),
                _ => None,
            })
            .collect()
    }
}

/// Main interface context (`MainCtx`) queried by `ControlListFilter`.
#[derive(Debug, Clone)]
pub struct MainCtx {
    inner: Arc<MainCtxInner>,
}

#[derive(Debug)]
struct MainCtxInner {
    has_media_library: AtomicBool,
}

impl Default for MainCtx {
    fn default() -> Self {
        Self::new(false)
    }
}

impl MainCtx {
    /// Creates a new `MainCtx` handle with the given media library availability flag.
    pub fn new(has_media_library: bool) -> Self {
        Self {
            inner: Arc::new(MainCtxInner {
                has_media_library: AtomicBool::new(has_media_library),
            }),
        }
    }

    /// Returns whether the media library is enabled (`m_ctx->hasMediaLibrary()`).
    pub fn has_media_library(&self) -> bool {
        self.inner.has_media_library.load(Ordering::Acquire)
    }

    /// Updates whether the media library is enabled.
    pub fn set_has_media_library(&self, enabled: bool) {
        self.inner.has_media_library.store(enabled, Ordering::Release);
    }

    /// Returns `true` when both handles point to the exact same `MainCtx` instance.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

/// Signals emitted by `PlayerController` that `ControlListFilter` connects to `invalidateFilter`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlayerSignal {
    TeletextAvailableChanged,
    HasMenuChanged,
    HasChaptersChanged,
    HasTitlesChanged,
}

type SignalCallback = Arc<dyn Fn() + Send + Sync>;

struct PlayerInner {
    has_menu: bool,
    has_programs: bool,
    teletext_available: bool,
    interactive: bool,
    has_chapters: bool,
    has_titles: bool,
    next_listener_id: u64,
    listeners: Vec<(u64, PlayerSignal, SignalCallback)>,
}

/// Player capability controller (`PlayerController`) observed by `ControlListFilter`.
#[derive(Clone)]
pub struct PlayerController {
    inner: Arc<Mutex<PlayerInner>>,
}

impl std::fmt::Debug for PlayerController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        f.debug_struct("PlayerController")
            .field("has_menu", &guard.has_menu)
            .field("has_programs", &guard.has_programs)
            .field("teletext_available", &guard.teletext_available)
            .field("interactive", &guard.interactive)
            .field("has_chapters", &guard.has_chapters)
            .field("has_titles", &guard.has_titles)
            .finish()
    }
}

impl Default for PlayerController {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayerController {
    /// Creates a new `PlayerController` with all optional media capabilities disabled.
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(PlayerInner {
                has_menu: false,
                has_programs: false,
                teletext_available: false,
                interactive: false,
                has_chapters: false,
                has_titles: false,
                next_listener_id: 1,
                listeners: Vec::new(),
            })),
        }
    }

    /// Returns `true` if both handles reference the same underlying `PlayerController`.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }

    /// Mirrors `PlayerController::hasMenu()`.
    pub fn has_menu(&self) -> bool {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).has_menu
    }

    /// Updates `has_menu` and emits `PlayerSignal::HasMenuChanged` if modified.
    pub fn set_has_menu(&self, value: bool) {
        let callbacks = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if guard.has_menu == value {
                return;
            }
            guard.has_menu = value;
            Self::collect_callbacks(&guard.listeners, PlayerSignal::HasMenuChanged)
        };
        for cb in callbacks {
            cb();
        }
    }

    /// Mirrors `PlayerController::hasPrograms()`.
    pub fn has_programs(&self) -> bool {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).has_programs
    }

    /// Updates `has_programs`.
    pub fn set_has_programs(&self, value: bool) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.has_programs = value;
    }

    /// Mirrors `PlayerController::isTeletextAvailable()`.
    pub fn is_teletext_available(&self) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .teletext_available
    }

    /// Updates `teletext_available` and emits `PlayerSignal::TeletextAvailableChanged` if modified.
    pub fn set_teletext_available(&self, value: bool) {
        let callbacks = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if guard.teletext_available == value {
                return;
            }
            guard.teletext_available = value;
            Self::collect_callbacks(&guard.listeners, PlayerSignal::TeletextAvailableChanged)
        };
        for cb in callbacks {
            cb();
        }
    }

    /// Mirrors `PlayerController::isInteractive()`.
    pub fn is_interactive(&self) -> bool {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).interactive
    }

    /// Updates `interactive`.
    pub fn set_interactive(&self, value: bool) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.interactive = value;
    }

    /// Mirrors `PlayerController::hasChapters()`.
    pub fn has_chapters(&self) -> bool {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).has_chapters
    }

    /// Updates `has_chapters` and emits `PlayerSignal::HasChaptersChanged` if modified.
    pub fn set_has_chapters(&self, value: bool) {
        let callbacks = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if guard.has_chapters == value {
                return;
            }
            guard.has_chapters = value;
            Self::collect_callbacks(&guard.listeners, PlayerSignal::HasChaptersChanged)
        };
        for cb in callbacks {
            cb();
        }
    }

    /// Mirrors `PlayerController::hasTitles()`.
    pub fn has_titles(&self) -> bool {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).has_titles
    }

    /// Updates `has_titles` and emits `PlayerSignal::HasTitlesChanged` if modified.
    pub fn set_has_titles(&self, value: bool) {
        let callbacks = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if guard.has_titles == value {
                return;
            }
            guard.has_titles = value;
            Self::collect_callbacks(&guard.listeners, PlayerSignal::HasTitlesChanged)
        };
        for cb in callbacks {
            cb();
        }
    }

    fn connect(&self, signal: PlayerSignal, cb: SignalCallback) -> u64 {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let id = guard.next_listener_id;
        guard.next_listener_id = guard.next_listener_id.saturating_add(1);
        guard.listeners.push((id, signal, cb));
        id
    }

    fn disconnect_ids(&self, ids: &[u64]) {
        if ids.is_empty() {
            return;
        }
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.listeners.retain(|(id, _, _)| !ids.contains(id));
    }

    fn collect_callbacks(
        listeners: &[(u64, PlayerSignal, SignalCallback)],
        signal: PlayerSignal,
    ) -> Vec<SignalCallback> {
        listeners
            .iter()
            .filter(|(_, sig, _)| *sig == signal)
            .map(|(_, _, cb)| Arc::clone(cb))
            .collect()
    }
}

/// Proxy filter for `ControlListModel` hiding controls unsupported by the current media/context.
///
/// Mirrors `ControlListFilter` (`QSortFilterProxyModel` subclass) in
/// `modules/gui/qt/player/control_list_filter.cpp`.
pub struct ControlListFilter {
    source_model: Option<ControlListModel>,
    player: Option<PlayerController>,
    ctx: Option<MainCtx>,
    player_connections: Vec<u64>,
    invalidation_count: Arc<AtomicU64>,
    filter_invalidation_count: Arc<AtomicU64>,
    player_changed_count: u64,
    ctx_changed_count: u64,
    source_model_changed_count: u64,
}

impl Default for ControlListFilter {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for ControlListFilter {
    fn drop(&mut self) {
        if let Some(player) = &self.player {
            player.disconnect_ids(&self.player_connections);
        }
        self.player_connections.clear();
    }
}

impl ControlListFilter {
    /// Constructs a new `ControlListFilter` with no source model, player, or context bound.
    pub fn new() -> Self {
        Self {
            source_model: None,
            player: None,
            ctx: None,
            player_connections: Vec::new(),
            invalidation_count: Arc::new(AtomicU64::new(0)),
            filter_invalidation_count: Arc::new(AtomicU64::new(0)),
            player_changed_count: 0,
            ctx_changed_count: 0,
            source_model_changed_count: 0,
        }
    }

    /// Sets the `ControlListModel` source model and records `sourceModelChanged1`.
    pub fn set_source_model(&mut self, source_model: Option<ControlListModel>) {
        self.source_model = source_model;
        self.source_model_changed_count = self.source_model_changed_count.saturating_add(1);
    }

    /// Returns a reference to the current `ControlListModel` source model, if set.
    pub fn source_model(&self) -> Option<&ControlListModel> {
        self.source_model.as_ref()
    }

    /// Determines whether `source_row` should be visible in the filtered control list.
    ///
    /// Mirrors `ControlListFilter::filterAcceptsRow(int source_row, const QModelIndex &) const`.
    /// When `source_model`, `player`, or `ctx` is unset, or when the row's `ID_ROLE` data is
    /// invalid, returns `true`.
    pub fn filter_accepts_row(&self, source_row: i32) -> bool {
        let (Some(model), Some(player), Some(ctx)) =
            (self.source_model.as_ref(), self.player.as_ref(), self.ctx.as_ref())
        else {
            return true;
        };

        let variant = model.data(source_row, ID_ROLE);
        let raw_id = match variant {
            VlcValue::Int(v) => match i32::try_from(v) {
                Ok(id) => id,
                Err(_) => return true,
            },
            _ => return true,
        };

        let Some(control_type) = ControlType::from_i32(raw_id) else {
            return true;
        };

        // NOTE: These controls are completely hidden when the current media does not support them.
        match control_type {
            ControlType::NavigationButtons => {
                player.has_menu() || player.has_programs() || player.is_teletext_available()
            }
            ControlType::NavigationBox => player.is_interactive(),
            ControlType::BookmarkButton => {
                ctx.has_media_library() || player.has_chapters() || player.has_titles()
            }
            ControlType::ProgramButton => player.has_programs(),
            ControlType::TeletextButtons => player.is_teletext_available(),
            _ => true,
        }
    }

    /// Returns the currently bound `PlayerController`, if any.
    pub fn player(&self) -> Option<&PlayerController> {
        self.player.as_ref()
    }

    /// Binds a `PlayerController` to the filter.
    ///
    /// Disconnects any previous player's signals, connects the four capability change signals
    /// (`teletextAvailableChanged`, `hasMenuChanged`, `hasChaptersChanged`, `hasTitlesChanged`)
    /// to `invalidateFilter`, calls `invalidate()`, and emits `playerChanged()`.
    pub fn set_player(&mut self, player: Option<PlayerController>) {
        let same = match (&self.player, &player) {
            (Some(a), Some(b)) => a.ptr_eq(b),
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }

        if let Some(old_player) = &self.player {
            old_player.disconnect_ids(&self.player_connections);
            self.player_connections.clear();
        }

        self.player = player;

        if let Some(new_player) = &self.player {
            let signals = [
                PlayerSignal::TeletextAvailableChanged,
                PlayerSignal::HasMenuChanged,
                PlayerSignal::HasChaptersChanged,
                PlayerSignal::HasTitlesChanged,
            ];
            for sig in signals {
                let inv = Arc::clone(&self.invalidation_count);
                let finv = Arc::clone(&self.filter_invalidation_count);
                let id = new_player.connect(
                    sig,
                    Arc::new(move || {
                        finv.fetch_add(1, Ordering::Relaxed);
                        inv.fetch_add(1, Ordering::Relaxed);
                    }),
                );
                self.player_connections.push(id);
            }
        }

        self.invalidate();
        self.player_changed_count = self.player_changed_count.saturating_add(1);
    }

    /// Returns the currently bound `MainCtx`, if any.
    pub fn ctx(&self) -> Option<&MainCtx> {
        self.ctx.as_ref()
    }

    /// Binds a `MainCtx` to the filter and emits `ctxChanged()` if the context changed.
    pub fn set_ctx(&mut self, ctx: Option<MainCtx>) {
        let same = match (&self.ctx, &ctx) {
            (Some(a), Some(b)) => a.ptr_eq(b),
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }

        self.ctx = ctx;
        self.ctx_changed_count = self.ctx_changed_count.saturating_add(1);
    }

    /// Triggers full proxy invalidation (`QSortFilterProxyModel::invalidate()`).
    pub fn invalidate(&self) {
        self.invalidation_count.fetch_add(1, Ordering::Relaxed);
    }

    /// Triggers filter-only invalidation (`QSortFilterProxyModel::invalidateFilter()`).
    pub fn invalidate_filter(&self) {
        self.filter_invalidation_count
            .fetch_add(1, Ordering::Relaxed);
        self.invalidation_count.fetch_add(1, Ordering::Relaxed);
    }

    /// Returns total number of invalidations triggered on this filter.
    pub fn invalidation_count(&self) -> u64 {
        self.invalidation_count.load(Ordering::Relaxed)
    }

    /// Returns total number of `invalidateFilter` triggers (including player signals).
    pub fn filter_invalidation_count(&self) -> u64 {
        self.filter_invalidation_count.load(Ordering::Relaxed)
    }

    /// Returns the number of times `playerChanged` was emitted.
    pub fn player_changed_count(&self) -> u64 {
        self.player_changed_count
    }

    /// Returns the number of times `ctxChanged` was emitted.
    pub fn ctx_changed_count(&self) -> u64 {
        self.ctx_changed_count
    }

    /// Returns the number of times `sourceModelChanged1` was emitted.
    pub fn source_model_changed_count(&self) -> u64 {
        self.source_model_changed_count
    }

    /// Collects all source row indices accepted by `filter_accepts_row`.
    pub fn accepted_rows(&self) -> Vec<usize> {
        let Some(model) = &self.source_model else {
            return Vec::new();
        };
        (0..model.row_count())
            .filter(|&idx| i32::try_from(idx).is_ok_and(|row| self.filter_accepts_row(row)))
            .collect()
    }

    /// Returns the number of visible rows after filtering.
    pub fn row_count(&self) -> usize {
        self.accepted_rows().len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_type_discriminants_match_upstream_static_asserts() {
        assert_eq!(ControlType::Reserved0x1F as i32, 0x1F);
        assert_eq!(ControlType::Reserved0x2C as i32, 0x2C);
        assert_eq!(ControlType::Reserved0x3F as i32, 0x3F);
        assert_eq!(ControlType::NavigationButtons as i32, 0x28);
        assert_eq!(ControlType::ProgramButton as i32, 0x29);
        assert_eq!(ControlType::NavigationBox as i32, 0x2A);
        assert_eq!(ControlType::try_from(0x22), Ok(ControlType::TeletextButtons));
        assert!(ControlType::try_from(0x999).is_err());
    }

    #[test]
    fn accepts_all_rows_when_dependencies_or_variant_are_missing() {
        let model = ControlListModel::from_values(vec![
            VlcValue::Int(ControlType::NavigationButtons as i32 as i64),
            VlcValue::Int(ControlType::TeletextButtons as i32 as i64),
            VlcValue::Void,
        ]);

        let mut filter = ControlListFilter::new();
        // Missing model, player, and ctx -> accepts all.
        assert!(filter.filter_accepts_row(0));

        filter.set_source_model(Some(model));
        assert_eq!(filter.source_model_changed_count(), 1);
        // Still missing player and ctx -> accepts all.
        assert!(filter.filter_accepts_row(0));
        assert!(filter.filter_accepts_row(1));

        // Bind player and ctx with all capabilities false -> invalid variant row still accepted.
        filter.set_player(Some(PlayerController::new()));
        filter.set_ctx(Some(MainCtx::new(false)));
        assert!(!filter.filter_accepts_row(0));
        assert!(!filter.filter_accepts_row(1));
        assert!(filter.filter_accepts_row(2));
        assert!(filter.filter_accepts_row(99));
    }

    #[test]
    fn filters_five_media_dependent_controls_accurately() {
        let model = ControlListModel::new(vec![
            ControlType::PlayButton,        // 0: always visible
            ControlType::NavigationButtons, // 1: has_menu || has_programs || teletext
            ControlType::NavigationBox,     // 2: interactive
            ControlType::BookmarkButton,    // 3: media_library || chapters || titles
            ControlType::ProgramButton,     // 4: has_programs
            ControlType::TeletextButtons,   // 5: teletext
        ]);

        let player = PlayerController::new();
        let ctx = MainCtx::new(false);
        let mut filter = ControlListFilter::new();
        filter.set_source_model(Some(model));
        filter.set_player(Some(player.clone()));
        filter.set_ctx(Some(ctx.clone()));

        assert_eq!(filter.accepted_rows(), vec![0]);

        player.set_has_programs(true);
        assert_eq!(filter.accepted_rows(), vec![0, 1, 4]);

        player.set_has_programs(false);
        player.set_interactive(true);
        player.set_teletext_available(true);
        assert_eq!(filter.accepted_rows(), vec![0, 1, 2, 5]);

        // BookmarkButton reacts to any of media_library, has_chapters, or has_titles.
        ctx.set_has_media_library(true);
        assert!(filter.filter_accepts_row(3));
        ctx.set_has_media_library(false);
        assert!(!filter.filter_accepts_row(3));
        player.set_has_chapters(true);
        assert!(filter.filter_accepts_row(3));
        player.set_has_chapters(false);
        player.set_has_titles(true);
        assert!(filter.filter_accepts_row(3));
    }

    #[test]
    fn player_and_ctx_signal_lifecycle_and_deduplication() {
        let player_a = PlayerController::new();
        let player_b = PlayerController::new();
        let ctx_a = MainCtx::new(false);

        let mut filter = ControlListFilter::new();
        filter.set_player(Some(player_a.clone()));
        assert_eq!(filter.player_changed_count(), 1);
        assert_eq!(filter.invalidation_count(), 1);
        assert_eq!(filter.filter_invalidation_count(), 0);

        // Setting the exact same player is a no-op.
        filter.set_player(Some(player_a.clone()));
        assert_eq!(filter.player_changed_count(), 1);
        assert_eq!(filter.invalidation_count(), 1);

        // Each of the 4 connected signals triggers invalidateFilter.
        player_a.set_teletext_available(true);
        player_a.set_has_menu(true);
        player_a.set_has_chapters(true);
        player_a.set_has_titles(true);
        assert_eq!(filter.filter_invalidation_count(), 4);
        assert_eq!(filter.invalidation_count(), 5);

        // Switching player disconnects player_a and connects player_b.
        filter.set_player(Some(player_b.clone()));
        assert_eq!(filter.player_changed_count(), 2);
        assert_eq!(filter.invalidation_count(), 6);

        player_a.set_has_menu(false);
        assert_eq!(filter.filter_invalidation_count(), 4);

        player_b.set_has_menu(true);
        assert_eq!(filter.filter_invalidation_count(), 5);

        // set_ctx deduplicates identical context and emits ctxChanged on change.
        filter.set_ctx(Some(ctx_a.clone()));
        filter.set_ctx(Some(ctx_a));
        assert_eq!(filter.ctx_changed_count(), 1);
        filter.set_ctx(None);
        assert_eq!(filter.ctx_changed_count(), 2);
    }
}
