//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/player/control_list_filter.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/player/control_list_filter.hpp`
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - Authors: Benjamin Arnaud <bunjee@omega.gg>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) / LGPL-2.1-or-later
//!
//! Provides `ControlListFilter`, a `QSortFilterProxyModel`-style filter over
//! `ControlListModel` that hides media-dependent player controls (navigation
//! buttons/box, bookmarks, programs, and teletext controls) when the active
//! `PlayerController` or `MainCtx` does not support them.

use std::collections::VecDeque;
use std::fmt;

use crate::prelude::*;

/// Item data roles exposed by `ControlListModel` (`ControlListModel::Roles`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum ControlListRole {
    /// Primary control identifier role (`ControlListModel::ID_ROLE = Qt::UserRole`).
    #[default]
    IdRole = 0x0100,
}

/// Control identifiers defined by `ControlListModel::ControlType`.
///
/// Discriminants preserve the upstream enum values so serialized user toolbar
/// configurations remain stable.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(i32)]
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
    AtobButton = 0x0C,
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

    WidgetSpacer = 0x40,
    WidgetSpacerExtend = 0x41,
    WidgetMax = 0x42,
}

impl ControlType {
    /// Converts a raw integer `ID_ROLE` value into a known `ControlType`.
    pub fn from_i32(value: i32) -> VlcResult<Self> {
        match value {
            0x00 => Ok(Self::PlayButton),
            0x01 => Ok(Self::StopButton),
            0x02 => Ok(Self::OpenButton),
            0x03 => Ok(Self::PreviousButton),
            0x04 => Ok(Self::NextButton),
            0x05 => Ok(Self::SlowerButton),
            0x06 => Ok(Self::FasterButton),
            0x07 => Ok(Self::FullscreenButton),
            0x08 => Ok(Self::ExtendedButton),
            0x09 => Ok(Self::PlaylistButton),
            0x0A => Ok(Self::SnapshotButton),
            0x0B => Ok(Self::RecordButton),
            0x0C => Ok(Self::AtobButton),
            0x0D => Ok(Self::FrameNextButton),
            0x0E => Ok(Self::SkipBackButton),
            0x0F => Ok(Self::SkipFwButton),
            0x10 => Ok(Self::QuitButton),
            0x11 => Ok(Self::RandomButton),
            0x12 => Ok(Self::LoopButton),
            0x13 => Ok(Self::InfoButton),
            0x14 => Ok(Self::LangButton),
            0x15 => Ok(Self::MenuButton),
            0x16 => Ok(Self::BackButton),
            0x17 => Ok(Self::ChapterPreviousButton),
            0x18 => Ok(Self::ChapterNextButton),
            0x19 => Ok(Self::ButtonMax),
            0x1A => Ok(Self::PlayerSwitchButton),
            0x1B => Ok(Self::ArtworkInfo),
            0x1C => Ok(Self::PlaybackSpeedButton),
            0x1D => Ok(Self::HighResolutionTimeWidget),
            0x1E => Ok(Self::FramePrevButton),
            0x1F => Ok(Self::Reserved0x1F),
            0x20 => Ok(Self::Splitter),
            0x21 => Ok(Self::Volume),
            0x22 => Ok(Self::TeletextButtons),
            0x23 => Ok(Self::AspectRatioCombobox),
            0x24 => Ok(Self::DvdMenusButton),
            0x25 => Ok(Self::ReverseButton),
            0x26 => Ok(Self::BookmarkButton),
            0x27 => Ok(Self::RendererButton),
            0x28 => Ok(Self::NavigationButtons),
            0x29 => Ok(Self::ProgramButton),
            0x2A => Ok(Self::NavigationBox),
            0x2B => Ok(Self::VolumeLegacy),
            0x40 => Ok(Self::WidgetSpacer),
            0x41 => Ok(Self::WidgetSpacerExtend),
            0x42 => Ok(Self::WidgetMax),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown ControlListModel::ControlType value: {value}"
            ))),
        }
    }

    /// Returns the raw integer discriminant for this control type.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

/// Lightweight model index mirroring `QModelIndex`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ModelIndex {
    pub row: i32,
    pub column: i32,
    pub valid: bool,
}

impl ModelIndex {
    /// Creates a valid `ModelIndex` at `(row, column)`.
    pub const fn new(row: i32, column: i32) -> Self {
        Self {
            row,
            column,
            valid: row >= 0 && column >= 0,
        }
    }

    /// Returns an invalid `QModelIndex()`.
    pub const fn invalid() -> Self {
        Self {
            row: -1,
            column: -1,
            valid: false,
        }
    }
}

/// Row entry stored in `ControlListModel`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ControlModelEntry {
    /// A typed control row carrying a valid `ControlType`.
    Control(ControlType),
    /// A raw integer ID (e.g. reserved or custom control slot).
    RawId(i32),
    /// An empty/invalid variant row (`QVariant()` with `isValid() == false`).
    Invalid,
}

impl From<ControlType> for ControlModelEntry {
    fn from(value: ControlType) -> Self {
        Self::Control(value)
    }
}

/// Pure-Rust representation of `ControlListModel`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ControlListModel {
    entries: Vec<ControlModelEntry>,
}

impl ControlListModel {
    /// Creates an empty `ControlListModel`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a `ControlListModel` populated with typed `ControlType` items.
    pub fn from_controls(controls: impl IntoIterator<Item = ControlType>) -> Self {
        Self {
            entries: controls.into_iter().map(ControlModelEntry::Control).collect(),
        }
    }

    /// Creates a `ControlListModel` from arbitrary `ControlModelEntry` values.
    pub fn from_entries(entries: impl IntoIterator<Item = ControlModelEntry>) -> Self {
        Self {
            entries: entries.into_iter().collect(),
        }
    }

    /// Returns the number of rows in the model (`rowCount`).
    pub fn row_count(&self) -> usize {
        self.entries.len()
    }

    /// Builds a `ModelIndex` for `(row, column)` when within bounds.
    pub fn index(&self, row: i32, column: i32) -> ModelIndex {
        if row >= 0 && column == 0 && (row as usize) < self.entries.len() {
            ModelIndex::new(row, column)
        } else {
            ModelIndex::invalid()
        }
    }

    /// Queries role data for `index`, matching `ControlListModel::data`.
    pub fn data(&self, index: ModelIndex, role: ControlListRole) -> Option<i32> {
        if !index.valid || index.column != 0 || role != ControlListRole::IdRole {
            return None;
        }
        let row = usize::try_from(index.row).ok()?;
        match self.entries.get(row)? {
            ControlModelEntry::Control(kind) => Some(kind.as_i32()),
            ControlModelEntry::RawId(id) => Some(*id),
            ControlModelEntry::Invalid => None,
        }
    }

    /// Returns the slice of underlying model entries.
    pub fn entries(&self) -> &[ControlModelEntry] {
        &self.entries
    }

    /// Replaces the underlying control list.
    pub fn set_controls(&mut self, controls: impl IntoIterator<Item = ControlType>) {
        self.entries = controls.into_iter().map(ControlModelEntry::Control).collect();
    }
}

/// Player capability snapshot matching the `PlayerController` queries used by
/// `ControlListFilter`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PlayerController {
    has_menu: bool,
    has_programs: bool,
    teletext_available: bool,
    interactive: bool,
    has_chapters: bool,
    has_titles: bool,
}

impl PlayerController {
    /// Creates a new `PlayerController` with all capabilities disabled.
    pub fn new() -> Self {
        Self::default()
    }

    pub fn has_menu(&self) -> bool {
        self.has_menu
    }

    pub fn set_has_menu(&mut self, has_menu: bool) {
        self.has_menu = has_menu;
    }

    pub fn has_programs(&self) -> bool {
        self.has_programs
    }

    pub fn set_has_programs(&mut self, has_programs: bool) {
        self.has_programs = has_programs;
    }

    pub fn is_teletext_available(&self) -> bool {
        self.teletext_available
    }

    pub fn set_teletext_available(&mut self, available: bool) {
        self.teletext_available = available;
    }

    pub fn is_interactive(&self) -> bool {
        self.interactive
    }

    pub fn set_interactive(&mut self, interactive: bool) {
        self.interactive = interactive;
    }

    pub fn has_chapters(&self) -> bool {
        self.has_chapters
    }

    pub fn set_has_chapters(&mut self, has_chapters: bool) {
        self.has_chapters = has_chapters;
    }

    pub fn has_titles(&self) -> bool {
        self.has_titles
    }

    pub fn set_has_titles(&mut self, has_titles: bool) {
        self.has_titles = has_titles;
    }
}

/// Main interface context snapshot matching the `MainCtx` queries used by
/// `ControlListFilter`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MainCtx {
    has_media_library: bool,
}

impl MainCtx {
    /// Creates a new `MainCtx` with `has_media_library = false`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a new `MainCtx` with the given media-library availability flag.
    pub fn with_media_library(has_media_library: bool) -> Self {
        Self { has_media_library }
    }

    pub fn has_media_library(&self) -> bool {
        self.has_media_library
    }

    pub fn set_has_media_library(&mut self, has_media_library: bool) {
        self.has_media_library = has_media_library;
    }
}

/// Qt signals declared on `ControlListFilter` and proxy invalidation events.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ControlFilterSignal {
    /// `void playerChanged();`
    PlayerChanged,
    /// `void ctxChanged();`
    CtxChanged,
    /// `void sourceModelChanged1();`
    SourceModelChanged1,
    /// `QSortFilterProxyModel::invalidateFilter()` triggered by connected player signals.
    FilterInvalidated,
    /// `QSortFilterProxyModel::invalidate()` triggered when `setPlayer` changes.
    ModelInvalidated,
}

impl fmt::Display for ControlFilterSignal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::PlayerChanged => "playerChanged()",
            Self::CtxChanged => "ctxChanged()",
            Self::SourceModelChanged1 => "sourceModelChanged1()",
            Self::FilterInvalidated => "invalidateFilter()",
            Self::ModelInvalidated => "invalidate()",
        };
        f.write_str(name)
    }
}

/// Active signal-slot connections attached to `m_player` in `setPlayer`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
struct PlayerConnections {
    teletext_available_changed: bool,
    has_menu_changed: bool,
    has_chapters_changed: bool,
    has_titles_changed: bool,
}

impl PlayerConnections {
    const fn connected() -> Self {
        Self {
            teletext_available_changed: true,
            has_menu_changed: true,
            has_chapters_changed: true,
            has_titles_changed: true,
        }
    }

    const fn disconnected() -> Self {
        Self {
            teletext_available_changed: false,
            has_menu_changed: false,
            has_chapters_changed: false,
            has_titles_changed: false,
        }
    }
}

/// Pure-Rust port of `ControlListFilter` (`modules/gui/qt/player/control_list_filter.hpp`).
///
/// Mirrors all `Q_PROPERTY` bindings (`sourceModel`, `player`, `ctx`),
/// signal emissions (`playerChanged`, `ctxChanged`, `sourceModelChanged1`),
/// player signal connections, and `filterAcceptsRow` row-acceptance rules.
#[derive(Debug, Clone, Default)]
pub struct ControlListFilter {
    source_model: Option<ControlListModel>,
    m_player: Option<PlayerController>,
    m_ctx: Option<MainCtx>,
    player_connections: PlayerConnections,
    signals: VecDeque<ControlFilterSignal>,
    invalidate_count: usize,
    invalidate_filter_count: usize,
}

impl ControlListFilter {
    /// Constructs a new `ControlListFilter` (`explicit ControlListFilter(QObject * parent = nullptr)`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the source `ControlListModel` (`setSourceModel`) and emits
    /// `SourceModelChanged1` when the model changes.
    pub fn set_source_model(&mut self, source_model: Option<ControlListModel>) {
        if self.source_model == source_model {
            return;
        }
        self.source_model = source_model;
        self.signals.push_back(ControlFilterSignal::SourceModelChanged1);
    }

    /// Returns the attached `ControlListModel`, if any (`sourceModel`).
    pub fn source_model(&self) -> Option<&ControlListModel> {
        self.source_model.as_ref()
    }

    /// Returns a mutable reference to the attached `ControlListModel`, if any.
    pub fn source_model_mut(&mut self) -> Option<&mut ControlListModel> {
        self.source_model.as_mut()
    }

    /// Returns the attached `PlayerController`, if any (`player`).
    pub fn player(&self) -> Option<&PlayerController> {
        self.m_player.as_ref()
    }

    /// Returns a mutable reference to the attached `PlayerController`, if any.
    pub fn player_mut(&mut self) -> Option<&mut PlayerController> {
        self.m_player.as_mut()
    }

    /// Sets the active `PlayerController` (`setPlayer`).
    ///
    /// Disconnects any previous player signal bindings, binds
    /// `teletextAvailableChanged`, `hasMenuChanged`, `hasChaptersChanged`, and
    /// `hasTitlesChanged` when `Some`, invalidates the proxy model, and emits
    /// `PlayerChanged`.
    pub fn set_player(&mut self, player: Option<PlayerController>) {
        if self.m_player == player {
            return;
        }

        if self.m_player.is_some() {
            self.player_connections = PlayerConnections::disconnected();
        }

        self.m_player = player;

        if self.m_player.is_some() {
            self.player_connections = PlayerConnections::connected();
        }

        self.invalidate();
        self.signals.push_back(ControlFilterSignal::PlayerChanged);
    }

    /// Returns the attached `MainCtx`, if any (`ctx`).
    pub fn ctx(&self) -> Option<&MainCtx> {
        self.m_ctx.as_ref()
    }

    /// Sets the active `MainCtx` (`setCtx`) and emits `CtxChanged` if changed.
    pub fn set_ctx(&mut self, ctx: Option<MainCtx>) {
        if self.m_ctx == ctx {
            return;
        }
        self.m_ctx = ctx;
        self.signals.push_back(ControlFilterSignal::CtxChanged);
    }

    /// Applies a `PlayerController` property update from a connected signal
    /// (`teletextAvailableChanged`, `hasMenuChanged`, `hasChaptersChanged`, or
    /// `hasTitlesChanged`) and invalidates the filter.
    pub fn notify_player_changed(&mut self, updated: PlayerController) {
        if self.m_player.is_none() {
            return;
        }
        let connected = self.player_connections;
        if connected.teletext_available_changed
            || connected.has_menu_changed
            || connected.has_chapters_changed
            || connected.has_titles_changed
        {
            self.m_player = Some(updated);
            self.invalidate_filter();
        }
    }

    /// Returns whether player capability signals are currently connected.
    pub fn has_player_connections(&self) -> bool {
        self.player_connections == PlayerConnections::connected()
    }

    /// Invalidates both sorting and filtering (`QSortFilterProxyModel::invalidate`).
    pub fn invalidate(&mut self) {
        self.invalidate_count += 1;
        self.signals.push_back(ControlFilterSignal::ModelInvalidated);
    }

    /// Invalidates row filtering (`QSortFilterProxyModel::invalidateFilter`).
    pub fn invalidate_filter(&mut self) {
        self.invalidate_filter_count += 1;
        self.signals.push_back(ControlFilterSignal::FilterInvalidated);
    }

    /// Returns the number of full `invalidate()` calls observed.
    pub fn invalidate_count(&self) -> usize {
        self.invalidate_count
    }

    /// Returns the number of `invalidate_filter()` calls observed.
    pub fn invalidate_filter_count(&self) -> usize {
        self.invalidate_filter_count
    }

    /// Pops the oldest emitted `ControlFilterSignal`, if any.
    pub fn pop_signal(&mut self) -> Option<ControlFilterSignal> {
        self.signals.pop_front()
    }

    /// Drains all pending `ControlFilterSignal` values in emission order.
    pub fn drain_signals(&mut self) -> Vec<ControlFilterSignal> {
        self.signals.drain(..).collect()
    }

    /// Evaluates whether `source_row` should be accepted by the proxy model
    /// (`ControlListFilter::filterAcceptsRow`).
    ///
    /// Returns `true` when `sourceModel`, `m_player`, or `m_ctx` is unset, or
    /// when `ID_ROLE` yields no valid/recognized control variant. Media-bound
    /// controls (`NavigationButtons`, `NavigationBox`, `BookmarkButton`,
    /// `ProgramButton`, `TeletextButtons`) are hidden unless the current
    /// `PlayerController` / `MainCtx` supports them.
    pub fn filter_accepts_row(&self, source_row: i32, _source_parent: Option<&ModelIndex>) -> bool {
        let (Some(model), Some(player), Some(ctx)) =
            (self.source_model(), self.m_player.as_ref(), self.m_ctx.as_ref())
        else {
            return true;
        };

        let index = model.index(source_row, 0);
        let Some(raw_id) = model.data(index, ControlListRole::IdRole) else {
            return true;
        };

        let Ok(control_type) = ControlType::from_i32(raw_id) else {
            return true;
        };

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

    /// Returns the source row indices accepted by `filter_accepts_row`.
    pub fn accepted_rows(&self) -> Vec<usize> {
        let Some(model) = self.source_model() else {
            return Vec::new();
        };
        (0..model.row_count())
            .filter(|&row| self.filter_accepts_row(row as i32, None))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_all_rows_when_dependencies_are_missing() {
        let model = ControlListModel::from_controls([
            ControlType::PlayButton,
            ControlType::NavigationButtons,
            ControlType::NavigationBox,
            ControlType::BookmarkButton,
            ControlType::ProgramButton,
            ControlType::TeletextButtons,
        ]);

        let mut filter = ControlListFilter::new();
        filter.set_source_model(Some(model));
        assert_eq!(filter.accepted_rows(), vec![0, 1, 2, 3, 4, 5]);

        filter.set_player(Some(PlayerController::new()));
        assert_eq!(filter.accepted_rows(), vec![0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn filters_media_dependent_controls_against_player_and_ctx() {
        let model = ControlListModel::from_controls([
            ControlType::PlayButton,
            ControlType::NavigationButtons,
            ControlType::NavigationBox,
            ControlType::BookmarkButton,
            ControlType::ProgramButton,
            ControlType::TeletextButtons,
        ]);

        let mut filter = ControlListFilter::new();
        filter.set_source_model(Some(model));
        filter.set_player(Some(PlayerController::new()));
        filter.set_ctx(Some(MainCtx::new()));

        // Only PlayButton passes when all player/ctx capabilities are false.
        assert_eq!(filter.accepted_rows(), vec![0]);

        // Enabling media library exposes BookmarkButton without chapters/titles.
        filter.set_ctx(Some(MainCtx::with_media_library(true)));
        assert_eq!(filter.accepted_rows(), vec![0, 3]);

        // Enabling programs exposes NavigationButtons and ProgramButton.
        let mut player = PlayerController::new();
        player.set_has_programs(true);
        player.set_interactive(true);
        filter.notify_player_changed(player);
        assert_eq!(filter.accepted_rows(), vec![0, 1, 2, 3, 4]);

        // Enabling teletext exposes TeletextButtons as well.
        let mut player_tt = filter.player().cloned().unwrap();
        player_tt.set_teletext_available(true);
        filter.notify_player_changed(player_tt);
        assert_eq!(filter.accepted_rows(), vec![0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn handles_invalid_and_unmapped_entries_safely() {
        let model = ControlListModel::from_entries([
            ControlModelEntry::Invalid,
            ControlModelEntry::RawId(0x7FFF),
            ControlModelEntry::Control(ControlType::TeletextButtons),
        ]);

        let mut filter = ControlListFilter::new();
        filter.set_source_model(Some(model));
        filter.set_player(Some(PlayerController::new()));
        filter.set_ctx(Some(MainCtx::new()));

        // Invalid variant and unknown IDs default to accepted (`true`), while
        // TeletextButtons is rejected when teletext is unavailable.
        assert!(filter.filter_accepts_row(0, None));
        assert!(filter.filter_accepts_row(1, None));
        assert!(!filter.filter_accepts_row(2, None));
        assert!(filter.filter_accepts_row(-1, None));
    }

    #[test]
    fn emits_signals_and_deduplicates_identical_setters() {
        let mut filter = ControlListFilter::new();
        let model = ControlListModel::from_controls([ControlType::PlayButton]);
        let player = PlayerController::new();
        let ctx = MainCtx::new();

        filter.set_source_model(Some(model.clone()));
        filter.set_source_model(Some(model));

        filter.set_player(Some(player.clone()));
        filter.set_player(Some(player));
        assert!(filter.has_player_connections());

        filter.set_ctx(Some(ctx.clone()));
        filter.set_ctx(Some(ctx));

        let signals = filter.drain_signals();
        assert_eq!(
            signals,
            vec![
                ControlFilterSignal::SourceModelChanged1,
                ControlFilterSignal::ModelInvalidated,
                ControlFilterSignal::PlayerChanged,
                ControlFilterSignal::CtxChanged,
            ]
        );
        assert_eq!(filter.invalidate_count(), 1);
    }
}
