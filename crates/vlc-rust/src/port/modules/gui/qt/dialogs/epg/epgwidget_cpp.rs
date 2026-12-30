//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/epg/EPGWidget.cpp`
//! (and its paired class declaration `modules/gui/qt/dialogs/epg/EPGWidget.hpp`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2009-2010 VideoLAN (Authors: Ludovic Fauvet <etix@l0cal.com>)
//! - Upstream `modules/gui/qt/dialogs/epg/EPGWidget.cpp` is licensed under
//!   GPL-2.0-or-later; associated `include/vlc_epg.h` and `include/vlc_input_item.h`
//!   definitions are licensed under LGPL-2.1-or-later.
//!
//! This module provides a self-contained, safe pure-Rust state machine and widget
//! controller for VLC's Electronic Program Guide (`EPGWidget`), coordinating the
//! timeline ruler (`EPGRuler`), channel list (`EPGChannels`), EPG grid (`EPGView`),
//! stacked view switching (`EPGVIEW_WIDGET` / `NOEPG_WIDGET`), zoom scaling,
//! input-type change resets, and signal propagation.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use crate::prelude::*;

/// Minimum width (in pixels) enforced on `EPGChannels` by `EPGWidget::EPGWidget`.
pub const EPG_CHANNELS_MIN_WIDTH: i32 = 100;

/// Default zoom divisor used in `EPGWidget::setZoom(int level)`: `scale = level / 20.0`.
pub const EPG_ZOOM_SCALE_DIVISOR: f64 = 20.0;

/// Default zoom level applied during `EPGWidget` construction.
pub const EPG_DEFAULT_ZOOM_LEVEL: i32 = 1;

/// Placeholder label shown in `NOEPG_WIDGET` (`qtr("No EPG Data Available")`).
pub const NO_EPG_LABEL_TEXT: &str = "No EPG Data Available";

/// Stacked widget page indices matching `EPGWidget` enum (`EPGVIEW_WIDGET`, `NOEPG_WIDGET`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum EpgWidgetPage {
    /// Index 0: container holding `EPGRuler`, `EPGChannels`, and `EPGView`.
    EpgView = 0,
    /// Index 1: centered `"No EPG Data Available"` fallback label.
    #[default]
    NoEpg = 1,
}

impl EpgWidgetPage {
    /// Returns the numeric `QStackedWidget` page index (`0` or `1`).
    pub const fn index(self) -> usize {
        self as usize
    }
}

/// Input item types mirroring `enum input_item_type_e` (`include/vlc_input_item.h`).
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
    Number = 8,
}

/// Key/value metadata entry on a `vlc_epg_event_t` (`description_items`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EpgDescriptionItem {
    pub key: String,
    pub value: String,
}

/// EPG event record mirroring `vlc_epg_event_t` (`include/vlc_epg.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EpgEvent {
    /// Start timestamp as Unix epoch seconds (`i_start`).
    pub start_secs: i64,
    /// Event duration in seconds (`i_duration`).
    pub duration_secs: u32,
    /// Unique event ID within the event set (`i_id`).
    pub id: u16,
    pub name: String,
    pub short_description: String,
    pub description: String,
    pub description_items: Vec<EpgDescriptionItem>,
    /// Parental control rating (`i_rating`), `0` when undefined.
    pub rating: u8,
}

impl EpgEvent {
    /// Creates a new `EpgEvent` with the required ID, epoch start, and duration.
    pub fn new(id: u16, start_secs: i64, duration_secs: u32, name: impl Into<String>) -> Self {
        Self {
            start_secs,
            duration_secs,
            id,
            name: name.into(),
            short_description: String::new(),
            description: String::new(),
            description_items: Vec::new(),
            rating: 0,
        }
    }

    /// Returns the end timestamp in Unix epoch seconds (saturating on overflow).
    pub const fn end_secs(&self) -> i64 {
        self.start_secs.saturating_add(self.duration_secs as i64)
    }

    /// Converts the event duration to `VlcTick` microseconds.
    pub const fn duration_tick(&self) -> VlcTick {
        vlc_tick_from_sec(self.duration_secs as i64)
    }
}

/// EPG table mirroring `vlc_epg_t` (`include/vlc_epg.h`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcEpg {
    pub name: String,
    /// Unique table identifier (`i_id`).
    pub id: u32,
    /// Channel / program reference ID (`i_source_id`).
    pub source_id: u16,
    pub events: Vec<EpgEvent>,
    /// Whether this table holds present/following entries (`b_present`).
    pub present: bool,
    /// Optional index into `events` corresponding to `p_current`.
    pub current_index: Option<usize>,
}

impl VlcEpg {
    pub fn new(id: u32, source_id: u16, name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            id,
            source_id,
            events: Vec::new(),
            present: false,
            current_index: None,
        }
    }

    pub fn add_event(&mut self, event: EpgEvent) {
        self.events.push(event);
    }

    pub fn current_event(&self) -> Option<&EpgEvent> {
        self.current_index.and_then(|idx| self.events.get(idx))
    }
}

/// Mutex-protected EPG payload of `input_item_t`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InputItemEpgData {
    pub epg: Vec<VlcEpg>,
    /// EPG timedate as Unix epoch seconds (`i_epg_time`, `0` when unset).
    pub epg_time_secs: i64,
}

/// Subset of `input_item_t` consumed by `EPGWidget::updateEPG`.
#[derive(Debug)]
pub struct InputItem {
    pub item_type: InputItemType,
    lock: Mutex<InputItemEpgData>,
}

impl InputItem {
    /// Creates an `InputItem` with the given source type, EPG tables, and EPG timestamp.
    pub fn new(item_type: InputItemType, epg: Vec<VlcEpg>, epg_time_secs: i64) -> Self {
        Self {
            item_type,
            lock: Mutex::new(InputItemEpgData { epg, epg_time_secs }),
        }
    }

    /// Replaces the item's EPG data under its lock.
    pub fn set_epg_data(&self, epg: Vec<VlcEpg>, epg_time_secs: i64) -> VlcResult<()> {
        let mut guard = self
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("input item lock poisoned".to_owned()))?;
        guard.epg = epg;
        guard.epg_time_secs = epg_time_secs;
        Ok(())
    }
}

/// Focused/selected EPG event item (`EPGItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EpgItem {
    pub source_id: u16,
    pub event_id: u16,
    pub start_secs: i64,
    pub duration_secs: u32,
    pub name: String,
    pub description: String,
    pub rating: u8,
}

impl EpgItem {
    pub fn from_event(source_id: u16, ev: &EpgEvent) -> Self {
        Self {
            source_id,
            event_id: ev.id,
            start_secs: ev.start_secs,
            duration_secs: ev.duration_secs,
            name: ev.name.clone(),
            description: if ev.description.is_empty() {
                ev.short_description.clone()
            } else {
                ev.description.clone()
            },
            rating: ev.rating,
        }
    }

    pub const fn end_secs(&self) -> i64 {
        self.start_secs.saturating_add(self.duration_secs as i64)
    }

    pub const fn ends_before(&self, time_secs: i64) -> bool {
        self.end_secs() <= time_secs
    }
}

/// Channel/program descriptor (`EPGProgram`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EpgProgram {
    pub source_id: u16,
    pub name: String,
}

/// Horizontal timeline ruler (`EPGRuler`).
#[derive(Debug, Clone, PartialEq)]
pub struct EpgRuler {
    scale: f64,
    range_start_secs: Option<i64>,
    range_end_secs: Option<i64>,
    offset: i32,
}

impl Default for EpgRuler {
    fn default() -> Self {
        Self {
            scale: 1.0,
            range_start_secs: None,
            range_end_secs: None,
            offset: 0,
        }
    }
}

impl EpgRuler {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_scale(&mut self, scale: f64) {
        self.scale = scale;
    }

    pub fn scale(&self) -> f64 {
        self.scale
    }

    pub fn set_range(&mut self, start_secs: Option<i64>, end_secs: Option<i64>) {
        self.range_start_secs = start_secs;
        self.range_end_secs = end_secs;
    }

    pub fn range(&self) -> (Option<i64>, Option<i64>) {
        (self.range_start_secs, self.range_end_secs)
    }

    pub fn set_offset(&mut self, offset: i32) {
        self.offset = offset;
    }

    pub fn offset(&self) -> i32 {
        self.offset
    }
}

/// Channel sidebar widget (`EPGChannels`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EpgChannels {
    minimum_width: i32,
    offset: i32,
    programs: Vec<EpgProgram>,
}

impl EpgChannels {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_minimum_width(&mut self, width: i32) {
        self.minimum_width = width;
    }

    pub fn minimum_width(&self) -> i32 {
        self.minimum_width
    }

    pub fn set_offset(&mut self, offset: i32) {
        self.offset = offset;
    }

    pub fn offset(&self) -> i32 {
        self.offset
    }

    pub fn add_program(&mut self, program: EpgProgram) {
        if !self
            .programs
            .iter()
            .any(|p| p.source_id == program.source_id)
        {
            self.programs.push(program);
        }
    }

    pub fn programs(&self) -> &[EpgProgram] {
        &self.programs
    }

    pub fn reset(&mut self) {
        self.programs.clear();
        self.offset = 0;
    }
}

/// Size policy hint mirroring `QSizePolicy` on `EPGView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SizePolicy {
    Fixed,
    Expanding,
}

/// Result returned by `EpgView::update_epg` so `EpgWidget` can propagate Qt-style signals.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
struct EpgViewUpdateSignals {
    added_programs: Vec<EpgProgram>,
    range_changed: Option<(Option<i64>, Option<i64>)>,
}

/// Main EPG timeline scene/view (`EPGView`).
#[derive(Debug, Clone, PartialEq)]
pub struct EpgView {
    scale_factor: f64,
    epg_time_secs: Option<i64>,
    start_time_secs: Option<i64>,
    max_time_secs: Option<i64>,
    horizontal_scroll: i32,
    vertical_scroll: i32,
    horizontal_policy: SizePolicy,
    vertical_policy: SizePolicy,
    programs: BTreeMap<u16, (EpgProgram, Vec<EpgItem>)>,
    focused_item: Option<EpgItem>,
}

impl Default for EpgView {
    fn default() -> Self {
        Self {
            scale_factor: 1.0,
            epg_time_secs: None,
            start_time_secs: None,
            max_time_secs: None,
            horizontal_scroll: 0,
            vertical_scroll: 0,
            horizontal_policy: SizePolicy::Fixed,
            vertical_policy: SizePolicy::Fixed,
            programs: BTreeMap::new(),
            focused_item: None,
        }
    }
}

impl EpgView {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_size_policy(&mut self, horizontal: SizePolicy, vertical: SizePolicy) {
        self.horizontal_policy = horizontal;
        self.vertical_policy = vertical;
    }

    pub fn size_policy(&self) -> (SizePolicy, SizePolicy) {
        (self.horizontal_policy, self.vertical_policy)
    }

    pub fn set_scale(&mut self, scale_factor: f64) {
        self.scale_factor = scale_factor;
    }

    pub fn scale(&self) -> f64 {
        self.scale_factor
    }

    pub fn set_epg_time(&mut self, time_secs: Option<i64>) {
        self.epg_time_secs = time_secs;
    }

    pub fn epg_time(&self) -> Option<i64> {
        self.epg_time_secs
    }

    pub fn start_time(&self) -> Option<i64> {
        self.start_time_secs
    }

    pub fn max_time(&self) -> Option<i64> {
        self.max_time_secs
    }

    pub fn has_valid_data(&self) -> bool {
        !self.programs.is_empty()
            && self
                .programs
                .values()
                .any(|(_, items)| !items.is_empty())
    }

    pub fn reset(&mut self) {
        self.programs.clear();
        self.start_time_secs = None;
        self.max_time_secs = None;
        self.epg_time_secs = None;
        self.focused_item = None;
    }

    pub fn cleanup(&mut self) {
        if let Some(epg_now) = self.epg_time_secs {
            let mut empty_keys = Vec::new();
            for (&source_id, (_, items)) in &mut self.programs {
                items.retain(|item| !item.ends_before(epg_now));
                if items.is_empty() {
                    empty_keys.push(source_id);
                }
            }
            for key in empty_keys {
                self.programs.remove(&key);
            }
            self.recompute_range();
        }
    }

    pub fn items_for_program(&self, source_id: u16) -> &[EpgItem] {
        self.programs
            .get(&source_id)
            .map(|(_, items)| items.as_slice())
            .unwrap_or(&[])
    }

    pub fn focused_item(&self) -> Option<&EpgItem> {
        self.focused_item.as_ref()
    }

    fn update_epg(&mut self, epg_tables: &[VlcEpg]) -> EpgViewUpdateSignals {
        let mut signals = EpgViewUpdateSignals::default();
        let prev_range = (self.start_time_secs, self.max_time_secs);

        for table in epg_tables {
            let prog = EpgProgram {
                source_id: table.source_id,
                name: if table.name.is_empty() {
                    format!("Channel {}", table.source_id)
                } else {
                    table.name.clone()
                },
            };

            let is_new = !self.programs.contains_key(&table.source_id);
            let entry = self
                .programs
                .entry(table.source_id)
                .or_insert_with(|| (prog.clone(), Vec::new()));

            if !table.name.is_empty() {
                entry.0.name = table.name.clone();
            }
            if is_new {
                signals.added_programs.push(entry.0.clone());
            }

            let mut existing_ids: BTreeSet<(u16, i64)> = entry
                .1
                .iter()
                .map(|it| (it.event_id, it.start_secs))
                .collect();

            for ev in &table.events {
                if ev.duration_secs == 0 {
                    continue;
                }
                let item = EpgItem::from_event(table.source_id, ev);
                if existing_ids.insert((item.event_id, item.start_secs)) {
                    entry.1.push(item);
                } else if let Some(existing) = entry
                    .1
                    .iter_mut()
                    .find(|it| it.event_id == item.event_id && it.start_secs == item.start_secs)
                {
                    *existing = item;
                }
            }

            entry.1.sort_by_key(|it| (it.start_secs, it.event_id));
        }

        self.recompute_range();
        let next_range = (self.start_time_secs, self.max_time_secs);
        if next_range != prev_range {
            signals.range_changed = Some(next_range);
        }
        signals
    }

    fn recompute_range(&mut self) {
        let mut min_start: Option<i64> = None;
        let mut max_end: Option<i64> = None;

        for (_, items) in self.programs.values() {
            for item in items {
                let end = item.end_secs();
                min_start = Some(match min_start {
                    Some(cur) => cur.min(item.start_secs),
                    None => item.start_secs,
                });
                max_end = Some(match max_end {
                    Some(cur) => cur.max(end),
                    None => end,
                });
            }
        }

        self.start_time_secs = min_start;
        self.max_time_secs = max_end;
    }
}

/// Grid layout coordinates recorded during `EPGWidget` construction.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EpgGridLayoutSpec {
    pub ruler_cell: (usize, usize),
    pub channels_cell: (usize, usize),
    pub view_cell: (usize, usize),
    pub spacing: i32,
}

impl Default for EpgGridLayoutSpec {
    fn default() -> Self {
        Self {
            ruler_cell: (0, 1),
            channels_cell: (1, 0),
            view_cell: (1, 1),
            spacing: 0,
        }
    }
}

/// Pure-Rust port of `EPGWidget` (`modules/gui/qt/dialogs/epg/EPGWidget.cpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct EpgWidget {
    ruler_widget: EpgRuler,
    epg_view: EpgView,
    channels_widget: EpgChannels,
    current_page: EpgWidgetPage,
    layout_spec: EpgGridLayoutSpec,
    no_epg_label: String,
    event_source_type: InputItemType,
    input_type_known: bool,
    emitted_selection_changes: Vec<Option<EpgItem>>,
    emitted_program_activations: Vec<i32>,
}

impl Default for EpgWidget {
    fn default() -> Self {
        Self::new()
    }
}

impl EpgWidget {
    /// Constructs a new `EpgWidget`, matching `EPGWidget::EPGWidget(QWidget *parent)`.
    pub fn new() -> Self {
        let mut channels_widget = EpgChannels::new();
        channels_widget.set_minimum_width(EPG_CHANNELS_MIN_WIDTH);

        let mut epg_view = EpgView::new();
        epg_view.set_size_policy(SizePolicy::Expanding, SizePolicy::Expanding);

        let ruler_widget = EpgRuler::new();

        let mut widget = Self {
            ruler_widget,
            epg_view,
            channels_widget,
            current_page: EpgWidgetPage::NoEpg,
            layout_spec: EpgGridLayoutSpec::default(),
            no_epg_label: NO_EPG_LABEL_TEXT.to_owned(),
            event_source_type: InputItemType::Unknown,
            input_type_known: false,
            emitted_selection_changes: Vec::new(),
            emitted_program_activations: Vec::new(),
        };
        widget.set_zoom(EPG_DEFAULT_ZOOM_LEVEL);
        widget
    }

    /// Resets channels and view and emits `itemSelectionChanged(None)` (`EPGWidget::reset()`).
    pub fn reset(&mut self) {
        self.channels_widget.reset();
        self.epg_view.reset();
        self.emitted_selection_changes.push(None);
    }

    /// Sets zoom scale on both `EPGView` and `EPGRuler` (`scale = level / 20.0`).
    pub fn set_zoom(&mut self, level: i32) {
        let scale = f64::from(level) / EPG_ZOOM_SCALE_DIVISOR;
        self.epg_view.set_scale(scale);
        self.ruler_widget.set_scale(scale);
    }

    /// Updates EPG contents from an optional `InputItem` (`EPGWidget::updateEPG(input_item_t *)`).
    ///
    /// Returns `Ok(())` on success (or when `input_item` is `None`), or `Err` if the
    /// input item's mutex is poisoned.
    pub fn try_update_epg(&mut self, input_item: Option<&InputItem>) -> VlcResult<()> {
        let Some(item) = input_item else {
            return Ok(());
        };

        // Flush EPG data if the input item type changed since the last known input.
        if self.input_type_known && item.item_type != self.event_source_type {
            self.epg_view.reset();
        }
        self.event_source_type = item.item_type;
        self.input_type_known = true;

        let signals = {
            let guard = item
                .lock
                .lock()
                .map_err(|_| VlcError::Generic("input item lock poisoned".to_owned()))?;
            let sigs = self.epg_view.update_epg(&guard.epg);
            let epg_time = if guard.epg_time_secs != 0 {
                Some(guard.epg_time_secs)
            } else {
                None
            };
            self.epg_view.set_epg_time(epg_time);
            sigs
        };

        // Propagate connected signals (`programAdded` -> `addProgram`, `rangeChanged` -> `setRange`).
        for prog in signals.added_programs {
            self.channels_widget.add_program(prog);
        }
        if let Some((start, end)) = signals.range_changed {
            self.ruler_widget.set_range(start, end);
        }

        // Toggle stacked widget view between EPG grid and "No EPG Data Available".
        self.current_page = if self.epg_view.has_valid_data() {
            EpgWidgetPage::EpgView
        } else {
            EpgWidgetPage::NoEpg
        };

        self.epg_view.cleanup();
        self.ruler_widget
            .set_range(self.epg_view.start_time(), self.epg_view.max_time());

        Ok(())
    }

    /// Infallible wrapper mirroring C++ `void EPGWidget::updateEPG(input_item_t *)`.
    pub fn update_epg(&mut self, input_item: Option<&InputItem>) {
        let _ = self.try_update_epg(input_item);
    }

    /// Slot `EPGWidget::activateProgram(int id)` emitting `programActivated(id)`.
    pub fn activate_program(&mut self, id: i32) {
        self.emitted_program_activations.push(id);
    }

    /// Simulates horizontal scrollbar `valueChanged` connected to `EPGRuler::setOffset`.
    pub fn set_horizontal_scroll(&mut self, offset: i32) {
        self.epg_view.horizontal_scroll = offset;
        self.ruler_widget.set_offset(offset);
    }

    /// Simulates vertical scrollbar `valueChanged` connected to `EPGChannels::setOffset`.
    pub fn set_vertical_scroll(&mut self, offset: i32) {
        self.epg_view.vertical_scroll = offset;
        self.channels_widget.set_offset(offset);
    }

    /// Simulates `EPGView::itemFocused` connected to `EPGWidget::itemSelectionChanged`.
    pub fn focus_item(&mut self, item: Option<EpgItem>) {
        self.epg_view.focused_item = item.clone();
        self.emitted_selection_changes.push(item);
    }

    pub fn current_page(&self) -> EpgWidgetPage {
        self.current_page
    }

    pub fn ruler(&self) -> &EpgRuler {
        &self.ruler_widget
    }

    pub fn view(&self) -> &EpgView {
        &self.epg_view
    }

    pub fn channels(&self) -> &EpgChannels {
        &self.channels_widget
    }

    pub fn layout_spec(&self) -> EpgGridLayoutSpec {
        self.layout_spec
    }

    pub fn no_epg_label(&self) -> &str {
        &self.no_epg_label
    }

    pub fn event_source_type(&self) -> InputItemType {
        self.event_source_type
    }

    pub fn is_input_type_known(&self) -> bool {
        self.input_type_known
    }

    pub fn drain_selection_changes(&mut self) -> Vec<Option<EpgItem>> {
        std::mem::take(&mut self.emitted_selection_changes)
    }

    pub fn drain_program_activations(&mut self) -> Vec<i32> {
        std::mem::take(&mut self.emitted_program_activations)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_initializes_defaults_zoom_and_connections() {
        let mut widget = EpgWidget::new();

        assert_eq!(widget.current_page(), EpgWidgetPage::NoEpg);
        assert_eq!(widget.current_page().index(), 1);
        assert!(!widget.is_input_type_known());
        assert_eq!(widget.event_source_type(), InputItemType::Unknown);
        assert_eq!(widget.channels().minimum_width(), 100);
        assert_eq!(
            widget.view().size_policy(),
            (SizePolicy::Expanding, SizePolicy::Expanding)
        );
        assert_eq!(widget.no_epg_label(), "No EPG Data Available");
        assert!((widget.view().scale() - 0.05).abs() < 1e-12);
        assert!((widget.ruler().scale() - 0.05).abs() < 1e-12);

        widget.set_zoom(40);
        assert!((widget.view().scale() - 2.0).abs() < 1e-12);
        assert!((widget.ruler().scale() - 2.0).abs() < 1e-12);

        widget.set_horizontal_scroll(125);
        widget.set_vertical_scroll(60);
        assert_eq!(widget.ruler().offset(), 125);
        assert_eq!(widget.channels().offset(), 60);
    }

    #[test]
    fn update_epg_populates_channels_ruler_and_toggles_page() {
        let mut widget = EpgWidget::new();

        // Passing None is a no-op.
        widget.update_epg(None);
        assert!(!widget.is_input_type_known());
        assert_eq!(widget.current_page(), EpgWidgetPage::NoEpg);

        let mut epg = VlcEpg::new(1, 101, "News HD");
        let ev1 = EpgEvent::new(10, 1_700_000_000, 1800, "Morning Brief");
        let ev2 = EpgEvent::new(11, 1_700_001_800, 3600, "Midday Report");
        assert_eq!(ev1.duration_tick(), vlc_tick_from_sec(1800));
        epg.add_event(ev1);
        epg.add_event(ev2);

        let item = InputItem::new(InputItemType::Stream, vec![epg], 1_700_000_500);
        widget.try_update_epg(Some(&item)).expect("update succeeds");

        assert!(widget.is_input_type_known());
        assert_eq!(widget.event_source_type(), InputItemType::Stream);
        assert_eq!(widget.current_page(), EpgWidgetPage::EpgView);
        assert_eq!(widget.current_page().index(), 0);
        assert_eq!(widget.channels().programs().len(), 1);
        assert_eq!(widget.channels().programs()[0].name, "News HD");
        assert_eq!(
            widget.ruler().range(),
            (Some(1_700_000_000), Some(1_700_005_400))
        );
        assert_eq!(widget.view().epg_time(), Some(1_700_000_500));
    }

    #[test]
    fn input_type_change_resets_view_and_switches_back_to_no_epg() {
        let mut widget = EpgWidget::new();

        let mut epg = VlcEpg::new(1, 200, "Channel A");
        epg.add_event(EpgEvent::new(1, 10_000, 600, "Show 1"));
        let stream_item = InputItem::new(InputItemType::Stream, vec![epg], 10_100);
        widget.update_epg(Some(&stream_item));
        assert_eq!(widget.current_page(), EpgWidgetPage::EpgView);
        assert_eq!(widget.view().items_for_program(200).len(), 1);

        // Switching input type to File with empty EPG flushes stale EPGView data.
        let file_item = InputItem::new(InputItemType::File, Vec::new(), 0);
        widget.update_epg(Some(&file_item));
        assert_eq!(widget.event_source_type(), InputItemType::File);
        assert_eq!(widget.current_page(), EpgWidgetPage::NoEpg);
        assert!(widget.view().items_for_program(200).is_empty());
    }

    #[test]
    fn reset_and_signals_emit_expected_events() {
        let mut widget = EpgWidget::new();
        let item = EpgItem::from_event(10, &EpgEvent::new(7, 500, 300, "Feature"));

        widget.focus_item(Some(item.clone()));
        widget.activate_program(10);
        widget.reset();

        assert_eq!(
            widget.drain_selection_changes(),
            vec![Some(item), None]
        );
        assert_eq!(widget.drain_program_activations(), vec![10]);
        assert!(widget.channels().programs().is_empty());
        assert!(!widget.view().has_valid_data());
    }
}
