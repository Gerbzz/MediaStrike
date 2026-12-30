//! Pure-Rust port of `videolan/vlc` header `modules/gui/qt/dialogs/epg/EPGWidget.hpp`
//! (and its corresponding class contract in `modules/gui/qt/dialogs/epg/EPGWidget.cpp`).
//!
//! Provenance:
//! - Upstream file: `modules/gui/qt/dialogs/epg/EPGWidget.hpp`
//! - Upstream copyright: Copyright (C) 2009-2010 VideoLAN (Ludovic Fauvet)
//! - Upstream license: GPL-2.0-or-later (within VLC media player, alongside LGPL-2.1-or-later core headers)

use std::collections::BTreeSet;

use crate::prelude::*;

/// Stacked widget index for the active EPG timeline view (`EPGWidget::EPGVIEW_WIDGET`).
pub const EPGVIEW_WIDGET: usize = 0;

/// Stacked widget index for the empty-state notice (`EPGWidget::NOEPG_WIDGET`).
pub const NOEPG_WIDGET: usize = 1;

/// Default zoom slider level applied during `EPGWidget` construction.
pub const DEFAULT_ZOOM_LEVEL: i32 = 1;

/// Divisor applied to the integer zoom level (`scale = level as f64 / 20.0`).
pub const ZOOM_SCALE_DIVISOR: f64 = 20.0;

/// Minimum width in pixels enforced on the channels sidebar (`EPGChannels`).
pub const CHANNELS_MIN_WIDTH: u32 = 100;

/// Number of entries in `enum input_item_type_e` (`ITEM_TYPE_NUMBER`).
pub const ITEM_TYPE_NUMBER: usize = 8;

/// Stacked page selector mirroring the anonymous enum in `EPGWidget`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum EpgWidgetPage {
    EpgViewWidget = EPGVIEW_WIDGET,
    #[default]
    NoEpgWidget = NOEPG_WIDGET,
}

impl EpgWidgetPage {
    /// Returns the zero-based `QStackedWidget` index for this page.
    pub const fn as_index(self) -> usize {
        self as usize
    }

    /// Converts a `QStackedWidget` index into an [`EpgWidgetPage`].
    pub fn from_index(index: usize) -> VlcResult<Self> {
        match index {
            EPGVIEW_WIDGET => Ok(Self::EpgViewWidget),
            NOEPG_WIDGET => Ok(Self::NoEpgWidget),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid EPGWidget stacked page index: {index}"
            ))),
        }
    }
}

/// Mirror of `enum input_item_type_e` from `include/vlc_input_item.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum InputItemType {
    #[default]
    Unknown = 0,
    File = 1,
    Directory = 2,
    Disc = 3,
    Card = 4,
    Stream = 5,
    Playlist = 6,
    Node = 7,
}

/// Single EPG program event extracted from `vlc_epg_event_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpgEvent {
    pub id: u16,
    pub start_epoch_sec: i64,
    pub duration_sec: u32,
    pub name: String,
    pub short_description: String,
    pub description: String,
    pub rating: u8,
}

impl EpgEvent {
    /// Creates a new EPG event record.
    pub fn new(id: u16, start_epoch_sec: i64, duration_sec: u32, name: impl Into<String>) -> Self {
        Self {
            id,
            start_epoch_sec,
            duration_sec,
            name: name.into(),
            short_description: String::new(),
            description: String::new(),
            rating: 0,
        }
    }

    /// Returns the event start time converted to `VlcTick`.
    pub const fn start_tick(&self) -> VlcTick {
        vlc_tick_from_sec(self.start_epoch_sec)
    }

    /// Returns the event duration converted to `VlcTick`.
    pub const fn duration_tick(&self) -> VlcTick {
        vlc_tick_from_sec(self.duration_sec as i64)
    }

    /// Returns the event end timestamp in Unix epoch seconds.
    pub const fn end_epoch_sec(&self) -> i64 {
        self.start_epoch_sec.saturating_add(self.duration_sec as i64)
    }
}

/// Mirror of a `vlc_epg_t` table belonging to an input item.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcEpg {
    pub id: u32,
    pub source_id: u16,
    pub name: String,
    pub events: Vec<EpgEvent>,
    pub current_event_id: Option<u16>,
}

impl VlcEpg {
    /// Creates an EPG table with the given program ID and channel name.
    pub fn new(id: u32, source_id: u16, name: impl Into<String>) -> Self {
        Self {
            id,
            source_id,
            name: name.into(),
            events: Vec::new(),
            current_event_id: None,
        }
    }
}

/// Subset of `input_item_t` fields consumed by `EPGWidget::updateEPG`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EpgInputItem {
    pub name: String,
    pub item_type: InputItemType,
    pub epg: Vec<VlcEpg>,
    pub epg_time: i64,
}

impl EpgInputItem {
    /// Creates a new input item descriptor for EPG updates.
    pub fn new(name: impl Into<String>, item_type: InputItemType) -> Self {
        Self {
            name: name.into(),
            item_type,
            epg: Vec::new(),
            epg_time: 0,
        }
    }
}

/// Lightweight model of `EPGItem` emitted by `itemSelectionChanged(EPGItem *)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpgItem {
    pub event_id: u16,
    pub program_id: i32,
    pub channel_name: String,
    pub title: String,
    pub start_epoch_sec: i64,
    pub duration_sec: u32,
    pub is_current: bool,
}

/// Signals emitted by `EPGWidget` (`signals:` section in `EPGWidget.hpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EpgWidgetSignal {
    /// Emitted when item focus changes or when `reset()` clears selection (`NULL`).
    ItemSelectionChanged(Option<EpgItem>),
    /// Emitted when a channel/program is activated (`programActivated(int)`).
    ProgramActivated(i32),
}

/// Model of the `EPGRuler` timeline header widget.
#[derive(Debug, Clone, PartialEq)]
pub struct EpgRuler {
    pub scale: f64,
    pub offset: i32,
    pub range_start_sec: i64,
    pub range_end_sec: i64,
}

impl Default for EpgRuler {
    fn default() -> Self {
        Self {
            scale: 1.0,
            offset: 0,
            range_start_sec: 0,
            range_end_sec: 0,
        }
    }
}

impl EpgRuler {
    /// Sets the horizontal zoom scale (`EPGRuler::setScale`).
    pub fn set_scale(&mut self, scale: f64) {
        self.scale = scale;
    }

    /// Sets the horizontal scroll offset (`EPGRuler::setOffset`).
    pub fn set_offset(&mut self, offset: i32) {
        self.offset = offset;
    }

    /// Sets the visible timeline bounds (`EPGRuler::setRange`).
    pub fn set_range(&mut self, start_sec: i64, end_sec: i64) {
        self.range_start_sec = start_sec;
        self.range_end_sec = end_sec.max(start_sec);
    }
}

/// Model of the `EPGChannels` vertical channel list widget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpgChannels {
    pub minimum_width: u32,
    pub offset: i32,
    pub programs: Vec<String>,
}

impl Default for EpgChannels {
    fn default() -> Self {
        Self {
            minimum_width: CHANNELS_MIN_WIDTH,
            offset: 0,
            programs: Vec::new(),
        }
    }
}

impl EpgChannels {
    /// Clears all channel/program labels (`EPGChannels::reset`).
    pub fn reset(&mut self) {
        self.programs.clear();
        self.offset = 0;
    }

    /// Sets the minimum widget width in pixels (`QWidget::setMinimumWidth`).
    pub fn set_minimum_width(&mut self, width: u32) {
        self.minimum_width = width;
    }

    /// Sets the vertical scroll offset (`EPGChannels::setOffset`).
    pub fn set_offset(&mut self, offset: i32) {
        self.offset = offset;
    }

    /// Registers a channel/program entry if not already present (`EPGChannels::addProgram`).
    pub fn add_program(&mut self, name: impl Into<String>) {
        let name = name.into();
        if !self.programs.iter().any(|existing| existing == &name) {
            self.programs.push(name);
        }
    }
}

/// Model of the `EPGView` graphics view displaying EPG items and time bounds.
#[derive(Debug, Clone, PartialEq)]
pub struct EpgView {
    pub scale: f64,
    pub epg_time_sec: Option<i64>,
    pub items: Vec<EpgItem>,
    pub range_start_sec: i64,
    pub range_end_sec: i64,
    pub horizontal_scroll: i32,
    pub vertical_scroll: i32,
    pub cleaned_up: bool,
}

impl Default for EpgView {
    fn default() -> Self {
        Self {
            scale: 1.0,
            epg_time_sec: None,
            items: Vec::new(),
            range_start_sec: 0,
            range_end_sec: 0,
            horizontal_scroll: 0,
            vertical_scroll: 0,
            cleaned_up: false,
        }
    }
}

impl EpgView {
    /// Clears EPG items and resets timeline metadata (`EPGView::reset`).
    pub fn reset(&mut self) {
        self.items.clear();
        self.epg_time_sec = None;
        self.range_start_sec = 0;
        self.range_end_sec = 0;
        self.horizontal_scroll = 0;
        self.vertical_scroll = 0;
        self.cleaned_up = false;
    }

    /// Updates the horizontal timeline scale (`EPGView::setScale`).
    pub fn set_scale(&mut self, scale: f64) {
        self.scale = scale;
    }

    /// Updates the current stream/EPG reference time (`EPGView::setEpgTime`).
    pub fn set_epg_time(&mut self, epg_time_sec: Option<i64>) {
        self.epg_time_sec = epg_time_sec;
    }

    /// Returns true when at least one valid EPG item is present (`EPGView::hasValidData`).
    pub fn has_valid_data(&self) -> bool {
        !self.items.is_empty()
    }

    /// Removes stale/expired state after an EPG refresh (`EPGView::cleanup`).
    pub fn cleanup(&mut self) {
        if let Some(now_sec) = self.epg_time_sec {
            self.items
                .retain(|item| item.start_epoch_sec.saturating_add(item.duration_sec as i64) >= now_sec);
        }
        self.cleaned_up = true;
    }

    /// Replaces/refreshes EPG items from `input_item_t::pp_epg`, returning any newly
    /// discovered channel names so `EPGWidget` can forward `programAdded` to `EPGChannels`.
    pub fn update_epg(&mut self, epg_tables: &[VlcEpg]) -> Vec<String> {
        self.items.clear();
        self.cleaned_up = false;

        let mut added_channels = Vec::new();
        let mut seen_channels = BTreeSet::new();
        let mut min_start: Option<i64> = None;
        let mut max_end: Option<i64> = None;

        for table in epg_tables {
            if !table.events.is_empty() && seen_channels.insert(table.name.clone()) {
                added_channels.push(table.name.clone());
            }

            for event in &table.events {
                let end_sec = event.end_epoch_sec();
                min_start = Some(min_start.map_or(event.start_epoch_sec, |m| m.min(event.start_epoch_sec)));
                max_end = Some(max_end.map_or(end_sec, |m| m.max(end_sec)));

                self.items.push(EpgItem {
                    event_id: event.id,
                    program_id: table.id as i32,
                    channel_name: table.name.clone(),
                    title: event.name.clone(),
                    start_epoch_sec: event.start_epoch_sec,
                    duration_sec: event.duration_sec,
                    is_current: table.current_event_id == Some(event.id),
                });
            }
        }

        if let (Some(start), Some(end)) = (min_start, max_end) {
            self.range_start_sec = start;
            self.range_end_sec = end;
        } else {
            self.range_start_sec = 0;
            self.range_end_sec = 0;
        }

        added_channels
    }
}

/// Model of `QStackedWidget *rootWidget` inside `EPGWidget`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackedWidgetState {
    current_index: usize,
}

impl Default for StackedWidgetState {
    fn default() -> Self {
        Self {
            current_index: NOEPG_WIDGET,
        }
    }
}

impl StackedWidgetState {
    /// Returns the active page index (`QStackedWidget::currentIndex`).
    pub const fn current_index(&self) -> usize {
        self.current_index
    }

    /// Returns the active page enum variant.
    pub fn current_page(&self) -> VlcResult<EpgWidgetPage> {
        EpgWidgetPage::from_index(self.current_index)
    }

    /// Switches the visible page (`QStackedWidget::setCurrentIndex`).
    pub fn set_current_index(&mut self, index: usize) {
        self.current_index = if index == EPGVIEW_WIDGET {
            EPGVIEW_WIDGET
        } else {
            NOEPG_WIDGET
        };
    }
}

/// Pure-Rust port of `EPGWidget` (`modules/gui/qt/dialogs/epg/EPGWidget.hpp`).
///
/// Coordinates the timeline ruler (`m_ruler_widget`), EPG canvas (`m_epg_view`),
/// channel list (`m_channels_widget`), and stacked empty-state switcher (`root_widget`),
/// while tracking input source type changes and emitted Qt-style signals.
#[derive(Debug, Clone, PartialEq)]
pub struct EpgWidget {
    m_ruler_widget: EpgRuler,
    m_epg_view: EpgView,
    m_channels_widget: EpgChannels,
    root_widget: StackedWidgetState,
    i_event_source_type: InputItemType,
    b_input_type_known: bool,
    signals: Vec<EpgWidgetSignal>,
}

impl Default for EpgWidget {
    fn default() -> Self {
        Self::new()
    }
}

impl EpgWidget {
    /// Constructs a new `EPGWidget` (`EPGWidget::EPGWidget`).
    ///
    /// Initializes unknown input source state, enforces the 100px minimum width
    /// on `EPGChannels`, sets zoom level `1`, and selects `NOEPG_WIDGET`.
    pub fn new() -> Self {
        let mut widget = Self {
            m_ruler_widget: EpgRuler::default(),
            m_epg_view: EpgView::default(),
            m_channels_widget: EpgChannels::default(),
            root_widget: StackedWidgetState::default(),
            i_event_source_type: InputItemType::Unknown,
            b_input_type_known: false,
            signals: Vec::new(),
        };
        widget.m_channels_widget.set_minimum_width(CHANNELS_MIN_WIDTH);
        widget.set_zoom(DEFAULT_ZOOM_LEVEL);
        widget.root_widget.set_current_index(NOEPG_WIDGET);
        widget
    }

    /// Clears channel and timeline state and emits `itemSelectionChanged(None)` (`EPGWidget::reset`).
    pub fn reset(&mut self) {
        self.m_channels_widget.reset();
        self.m_epg_view.reset();
        self.signals.push(EpgWidgetSignal::ItemSelectionChanged(None));
    }

    /// Public slot: updates zoom scale (`scale = level as f64 / 20.0`) on view and ruler (`EPGWidget::setZoom`).
    pub fn set_zoom(&mut self, level: i32) {
        let scale = (level as f64) / ZOOM_SCALE_DIVISOR;
        self.m_epg_view.set_scale(scale);
        self.m_ruler_widget.set_scale(scale);
    }

    /// Public slot: refreshes EPG state from an optional `input_item_t` (`EPGWidget::updateEPG`).
    ///
    /// If `input_item` is `None`, returns without modifying state. If the input item's
    /// [`InputItemType`] has changed since the previous known update, resets the view
    /// before populating new EPG tables and toggling `root_widget` between
    /// `EPGVIEW_WIDGET` and `NOEPG_WIDGET`.
    pub fn update_epg(&mut self, input_item: Option<&EpgInputItem>) {
        let Some(item) = input_item else {
            return;
        };

        if self.b_input_type_known && item.item_type != self.i_event_source_type {
            self.m_epg_view.reset();
            self.m_channels_widget.reset();
        }
        self.i_event_source_type = item.item_type;
        self.b_input_type_known = true;

        let added_channels = self.m_epg_view.update_epg(&item.epg);
        for channel in added_channels {
            self.m_channels_widget.add_program(channel);
        }
        self.m_ruler_widget
            .set_range(self.m_epg_view.range_start_sec, self.m_epg_view.range_end_sec);

        let epg_time = if item.epg_time != 0 {
            Some(item.epg_time)
        } else {
            None
        };
        self.m_epg_view.set_epg_time(epg_time);

        let target_page = if self.m_epg_view.has_valid_data() {
            EPGVIEW_WIDGET
        } else {
            NOEPG_WIDGET
        };
        self.root_widget.set_current_index(target_page);

        self.m_epg_view.cleanup();
    }

    /// Public slot: emits `programActivated(id)` (`EPGWidget::activateProgram`).
    pub fn activate_program(&mut self, id: i32) {
        self.signals.push(EpgWidgetSignal::ProgramActivated(id));
    }

    /// Forwards horizontal scrollbar updates from `EPGView` to `EPGRuler::setOffset`.
    pub fn scroll_horizontal(&mut self, offset: i32) {
        self.m_epg_view.horizontal_scroll = offset;
        self.m_ruler_widget.set_offset(offset);
    }

    /// Forwards vertical scrollbar updates from `EPGView` to `EPGChannels::setOffset`.
    pub fn scroll_vertical(&mut self, offset: i32) {
        self.m_epg_view.vertical_scroll = offset;
        self.m_channels_widget.set_offset(offset);
    }

    /// Forwards `EPGView::itemFocused` to `EPGWidget::itemSelectionChanged`.
    pub fn focus_item(&mut self, item: Option<EpgItem>) {
        self.signals.push(EpgWidgetSignal::ItemSelectionChanged(item));
    }

    /// Returns the active stacked page index (`EPGVIEW_WIDGET` or `NOEPG_WIDGET`).
    pub const fn current_page_index(&self) -> usize {
        self.root_widget.current_index()
    }

    /// Returns the active stacked page enum.
    pub fn current_page(&self) -> VlcResult<EpgWidgetPage> {
        self.root_widget.current_page()
    }

    /// Returns a reference to the internal `EPGRuler`.
    pub const fn ruler_widget(&self) -> &EpgRuler {
        &self.m_ruler_widget
    }

    /// Returns a reference to the internal `EPGView`.
    pub const fn epg_view(&self) -> &EpgView {
        &self.m_epg_view
    }

    /// Returns a reference to the internal `EPGChannels`.
    pub const fn channels_widget(&self) -> &EpgChannels {
        &self.m_channels_widget
    }

    /// Returns the last observed `enum input_item_type_e` (`i_event_source_type`).
    pub const fn event_source_type(&self) -> InputItemType {
        self.i_event_source_type
    }

    /// Returns whether an input item type has been recorded (`b_input_type_known`).
    pub const fn is_input_type_known(&self) -> bool {
        self.b_input_type_known
    }

    /// Returns all recorded signals emitted since creation or the last `take_signals()`.
    pub fn emitted_signals(&self) -> &[EpgWidgetSignal] {
        &self.signals
    }

    /// Drains and returns all recorded signals.
    pub fn take_signals(&mut self) -> Vec<EpgWidgetSignal> {
        std::mem::take(&mut self.signals)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_initializes_defaults_and_noepg_page() {
        let widget = EpgWidget::new();

        assert_eq!(widget.current_page_index(), NOEPG_WIDGET);
        assert_eq!(widget.current_page(), Ok(EpgWidgetPage::NoEpgWidget));
        assert!(!widget.is_input_type_known());
        assert_eq!(widget.event_source_type(), InputItemType::Unknown);
        assert_eq!(widget.channels_widget().minimum_width, CHANNELS_MIN_WIDTH);
        assert!((widget.epg_view().scale - 0.05).abs() < f64::EPSILON);
        assert!((widget.ruler_widget().scale - 0.05).abs() < f64::EPSILON);
        assert!(widget.emitted_signals().is_empty());
    }

    #[test]
    fn set_zoom_updates_view_and_ruler_scales() {
        let mut widget = EpgWidget::new();
        widget.set_zoom(40);

        assert!((widget.epg_view().scale - 2.0).abs() < f64::EPSILON);
        assert!((widget.ruler_widget().scale - 2.0).abs() < f64::EPSILON);

        widget.scroll_horizontal(125);
        widget.scroll_vertical(42);
        assert_eq!(widget.ruler_widget().offset, 125);
        assert_eq!(widget.channels_widget().offset, 42);
    }

    #[test]
    fn update_epg_switches_pages_and_resets_on_type_change() {
        let mut widget = EpgWidget::new();

        // Null input is a safe no-op.
        widget.update_epg(None);
        assert!(!widget.is_input_type_known());
        assert_eq!(widget.current_page_index(), NOEPG_WIDGET);

        // Valid EPG data activates EPGVIEW_WIDGET and syncs ruler/channels.
        let mut stream_item = EpgInputItem::new("DVB-T Mux", InputItemType::Stream);
        stream_item.epg_time = 1_700_000_100;
        let mut ch1 = VlcEpg::new(101, 1, "Channel One");
        let ev1 = EpgEvent::new(1, 1_700_000_000, 1800, "Evening News");
        assert_eq!(ev1.start_tick(), vlc_tick_from_sec(1_700_000_000));
        ch1.events.push(ev1);
        ch1.current_event_id = Some(1);
        stream_item.epg.push(ch1);

        widget.update_epg(Some(&stream_item));
        assert!(widget.is_input_type_known());
        assert_eq!(widget.event_source_type(), InputItemType::Stream);
        assert_eq!(widget.current_page_index(), EPGVIEW_WIDGET);
        assert_eq!(widget.channels_widget().programs, vec!["Channel One"]);
        assert_eq!(widget.ruler_widget().range_start_sec, 1_700_000_000);
        assert_eq!(widget.ruler_widget().range_end_sec, 1_700_001_800);
        assert_eq!(widget.epg_view().epg_time_sec, Some(1_700_000_100));
        assert!(widget.epg_view().cleaned_up);

        // Switching input item type resets previous EPG data and updates to empty page.
        let empty_file = EpgInputItem::new("local.ts", InputItemType::File);
        widget.update_epg(Some(&empty_file));
        assert_eq!(widget.event_source_type(), InputItemType::File);
        assert_eq!(widget.current_page_index(), NOEPG_WIDGET);
        assert!(widget.channels_widget().programs.is_empty());
        assert!(!widget.epg_view().has_valid_data());
    }

    #[test]
    fn reset_and_activate_program_emit_expected_signals() {
        let mut widget = EpgWidget::new();

        widget.activate_program(1042);
        widget.reset();

        let signals = widget.take_signals();
        assert_eq!(
            signals,
            vec![
                EpgWidgetSignal::ProgramActivated(1042),
                EpgWidgetSignal::ItemSelectionChanged(None),
            ]
        );
        assert!(widget.emitted_signals().is_empty());
    }
}
