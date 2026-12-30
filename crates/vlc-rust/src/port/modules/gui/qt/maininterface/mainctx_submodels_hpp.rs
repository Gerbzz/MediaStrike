//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/mainctx_submodels.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/maininterface/mainctx_submodels.hpp` (paired with `mainctx_submodels.cpp`)
//! - Copyright (C) 2023-2025 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VideoLAN provenance)

use std::collections::BTreeMap;
use std::fmt;

use crate::prelude::{VlcError, VlcResult};

/// Default unscaled side-panel width in density-independent pixels (dp).
pub const DEFAULT_SIDE_PANEL_WIDTH_DP: f64 = 120.0;

type Listener<E> = Box<dyn FnMut(&E) + Send>;

/// Synchronous signal dispatcher replacing Qt `signals:` / `emit` delivery.
pub struct SignalEmitter<E> {
    next_id: usize,
    listeners: Vec<(usize, Listener<E>)>,
}

impl<E> Default for SignalEmitter<E> {
    fn default() -> Self {
        Self {
            next_id: 0,
            listeners: Vec::new(),
        }
    }
}

impl<E> fmt::Debug for SignalEmitter<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SignalEmitter")
            .field("listener_count", &self.listeners.len())
            .finish()
    }
}

impl<E> SignalEmitter<E> {
    /// Registers a listener callback and returns its handle ID for [`Self::disconnect`].
    pub fn connect(&mut self, listener: impl FnMut(&E) + Send + 'static) -> usize {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.listeners.push((id, Box::new(listener)));
        id
    }

    /// Removes a previously registered listener by handle ID.
    pub fn disconnect(&mut self, id: usize) -> bool {
        let before = self.listeners.len();
        self.listeners.retain(|(entry_id, _)| *entry_id != id);
        self.listeners.len() != before
    }

    /// Dispatches `event` synchronously to all connected listeners in registration order.
    pub fn emit(&mut self, event: &E) {
        for (_, listener) in &mut self.listeners {
            listener(event);
        }
    }
}

/// Sort direction mirroring `Qt::SortOrder`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SortOrder {
    AscendingOrder,
    #[default]
    DescendingOrder,
}

/// Lightweight pure-Rust representation of `QJSValue` for [`SortCtx`] models.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum JsValue {
    #[default]
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<JsValue>),
    Object(BTreeMap<String, JsValue>),
}

impl JsValue {
    /// Returns `true` if this value is a JS array (`QJSValue::isArray`).
    pub fn is_array(&self) -> bool {
        matches!(self, Self::Array(_))
    }

    /// Reads a named property (`QJSValue::property`), supporting `Array.length` and `Object` keys.
    pub fn property(&self, name: &str) -> JsValue {
        match self {
            Self::Array(items) if name == "length" => JsValue::Number(items.len() as f64),
            Self::Object(map) => map.get(name).cloned().unwrap_or(JsValue::Undefined),
            _ => JsValue::Undefined,
        }
    }

    /// Converts this value to an integer (`QJSValue::toInt`).
    pub fn to_int(&self) -> i64 {
        match self {
            Self::Number(n) if n.is_finite() => *n as i64,
            Self::Bool(b) => i64::from(*b),
            Self::String(s) => s.trim().parse::<i64>().unwrap_or(0),
            _ => 0,
        }
    }

    /// Strict JS equality (`QJSValue::strictlyEquals`): `NaN !== NaN`, `-0 === +0`, no coercion.
    pub fn strictly_equals(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Undefined, Self::Undefined) | (Self::Null, Self::Null) => true,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::Number(a), Self::Number(b)) => a == b,
            (Self::String(a), Self::String(b)) => a == b,
            (Self::Array(a), Self::Array(b)) => {
                a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| x.strictly_equals(y))
            }
            (Self::Object(a), Self::Object(b)) => {
                a.len() == b.len()
                    && a.iter()
                        .zip(b.iter())
                        .all(|((ka, va), (kb, vb))| ka == kb && va.strictly_equals(vb))
            }
            _ => false,
        }
    }
}

/// Signals emitted by [`SearchCtx`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchCtxEvent {
    AskShow,
    PatternChanged(String),
    AvailableChanged(bool),
}

/// Search bar state submodel (`SearchCtx` in `mainctx_submodels.hpp`).
#[derive(Debug, Default)]
pub struct SearchCtx {
    pattern: String,
    available: bool,
    signals: SignalEmitter<SearchCtxEvent>,
}

impl SearchCtx {
    /// Creates a new [`SearchCtx`] with an empty pattern and `available = false`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Current search pattern (`SearchCtx::pattern`).
    pub fn pattern(&self) -> &str {
        &self.pattern
    }

    /// Updates the search pattern, emitting [`SearchCtxEvent::PatternChanged`] if changed.
    pub fn set_pattern(&mut self, value: impl Into<String>) -> bool {
        let next = value.into();
        if self.pattern == next {
            return false;
        }
        self.pattern = next;
        let event = SearchCtxEvent::PatternChanged(self.pattern.clone());
        self.signals.emit(&event);
        true
    }

    /// Whether search is currently available (`SearchCtx::available`).
    pub fn available(&self) -> bool {
        self.available
    }

    /// Updates availability, emitting [`SearchCtxEvent::AvailableChanged`] if changed.
    pub fn set_available(&mut self, value: bool) -> bool {
        if self.available == value {
            return false;
        }
        self.available = value;
        self.signals.emit(&SearchCtxEvent::AvailableChanged(value));
        true
    }

    /// Emits [`SearchCtxEvent::AskShow`].
    pub fn ask_show(&mut self) {
        self.signals.emit(&SearchCtxEvent::AskShow);
    }

    /// Connects a signal listener and returns its handle ID.
    pub fn connect(&mut self, listener: impl FnMut(&SearchCtxEvent) + Send + 'static) -> usize {
        self.signals.connect(listener)
    }

    /// Disconnects a signal listener by handle ID.
    pub fn disconnect(&mut self, id: usize) -> bool {
        self.signals.disconnect(id)
    }
}

/// Signals emitted by [`SortCtx`].
#[derive(Debug, Clone, PartialEq)]
pub enum SortCtxEvent {
    AskShow,
    AvailableChanged(bool),
    ModelChanged(JsValue),
    CriteriaChanged(String),
    OrderChanged(SortOrder),
}

/// Sort state submodel (`SortCtx` in `mainctx_submodels.hpp`).
#[derive(Debug, Default)]
pub struct SortCtx {
    model: JsValue,
    criteria: String,
    order: SortOrder,
    available: bool,
    signals: SignalEmitter<SortCtxEvent>,
}

impl SortCtx {
    /// Creates a new [`SortCtx`] with `DescendingOrder` and `available = false`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Current sort model (`SortCtx::getModel`).
    pub fn model(&self) -> &JsValue {
        &self.model
    }

    /// Updates the sort model (`SortCtx::setModel`), emitting `ModelChanged` and updating `available`.
    pub fn set_model(&mut self, value: JsValue) -> bool {
        if self.model.strictly_equals(&value) {
            return false;
        }
        self.model = value;
        let event = SortCtxEvent::ModelChanged(self.model.clone());
        self.signals.emit(&event);

        let is_available = self.model.is_array() && self.model.property("length").to_int() > 0;
        self.set_available(is_available);
        true
    }

    /// Current sort criteria key (`SortCtx::getCriteria`).
    pub fn criteria(&self) -> &str {
        &self.criteria
    }

    /// Updates the sort criteria (`SortCtx::setCriteria`), emitting `CriteriaChanged` if changed.
    pub fn set_criteria(&mut self, value: impl Into<String>) -> bool {
        let next = value.into();
        if self.criteria == next {
            return false;
        }
        self.criteria = next;
        let event = SortCtxEvent::CriteriaChanged(self.criteria.clone());
        self.signals.emit(&event);
        true
    }

    /// Whether sorting is currently available (`SortCtx::getAvailable`).
    pub fn available(&self) -> bool {
        self.available
    }

    /// Updates availability (`SortCtx::setAvailable`), emitting `AvailableChanged` if changed.
    pub fn set_available(&mut self, value: bool) -> bool {
        if self.available == value {
            return false;
        }
        self.available = value;
        self.signals.emit(&SortCtxEvent::AvailableChanged(value));
        true
    }

    /// Current sort order (`SortCtx::order`).
    pub fn order(&self) -> SortOrder {
        self.order
    }

    /// Updates the sort order, emitting `OrderChanged` if changed.
    pub fn set_order(&mut self, value: SortOrder) -> bool {
        if self.order == value {
            return false;
        }
        self.order = value;
        self.signals.emit(&SortCtxEvent::OrderChanged(value));
        true
    }

    /// Emits [`SortCtxEvent::AskShow`].
    pub fn ask_show(&mut self) {
        self.signals.emit(&SortCtxEvent::AskShow);
    }

    /// Connects a signal listener and returns its handle ID.
    pub fn connect(&mut self, listener: impl FnMut(&SortCtxEvent) + Send + 'static) -> usize {
        self.signals.connect(listener)
    }

    /// Disconnects a signal listener by handle ID.
    pub fn disconnect(&mut self, id: usize) -> bool {
        self.signals.disconnect(id)
    }
}

/// Visual badge state for [`SidePanelCtx`] (`SidePanelCtx::BadgeType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum BadgeType {
    #[default]
    BadgeNone,
    BadgeNeutral,
    BadgePositive,
    BadgeNegative,
}

/// Signals emitted by [`SidePanelCtx`].
#[derive(Debug, Clone, PartialEq)]
pub enum SidePanelCtxEvent {
    VisibleChanged(bool),
    DockedChanged(bool),
    WidthChanged(f64),
    BadgeChanged(BadgeType),
}

/// Mirrors Qt's `qFuzzyCompare(double, double)` relative epsilon comparison.
fn fuzzy_compare(p1: f64, p2: f64) -> bool {
    (p1 - p2).abs() * 1_000_000_000_000.0 <= p1.abs().min(p2.abs())
}

/// Side-panel state submodel (`SidePanelCtx` in `mainctx_submodels.hpp`).
#[derive(Debug)]
pub struct SidePanelCtx {
    intf_scale_factor: f64,
    visible: bool,
    docked: bool,
    badge: BadgeType,
    /// Unscaled width in density-independent pixels (dp).
    width_dp: f64,
    signals: SignalEmitter<SidePanelCtxEvent>,
}

impl Default for SidePanelCtx {
    fn default() -> Self {
        Self {
            intf_scale_factor: 1.0,
            visible: true,
            docked: false,
            badge: BadgeType::BadgeNone,
            width_dp: DEFAULT_SIDE_PANEL_WIDTH_DP,
            signals: SignalEmitter::default(),
        }
    }
}

impl SidePanelCtx {
    /// Creates a [`SidePanelCtx`] bound to a positive finite interface scale factor.
    pub fn new(intf_scale_factor: f64) -> VlcResult<Self> {
        if !intf_scale_factor.is_finite() || intf_scale_factor <= 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid interface scale factor: {intf_scale_factor}"
            )));
        }
        Ok(Self {
            intf_scale_factor,
            ..Self::default()
        })
    }

    /// Returns whether the side panel is docked (`SidePanelCtx::isDocked`).
    pub fn is_docked(&self) -> bool {
        self.docked
    }

    /// Returns whether the side panel is visible (`SidePanelCtx::isVisible`).
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Returns the current badge type (`SidePanelCtx::badge`).
    pub fn badge(&self) -> BadgeType {
        self.badge
    }

    /// Returns the scaled panel width in logical pixels (`m_ctx->dp(m_width)`).
    pub fn width(&self) -> f64 {
        self.width_dp * self.intf_scale_factor
    }

    /// Returns the stored unscaled panel width in dp.
    pub fn unscaled_width_dp(&self) -> f64 {
        self.width_dp
    }

    /// Returns the active interface scale factor (`MainCtx::getIntfScaleFactor`).
    pub fn intf_scale_factor(&self) -> f64 {
        self.intf_scale_factor
    }

    /// Updates the interface scale factor, emitting `WidthChanged` if the scale changed.
    pub fn set_intf_scale_factor(&mut self, scale: f64) -> VlcResult<bool> {
        if !scale.is_finite() || scale <= 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid interface scale factor: {scale}"
            )));
        }
        if fuzzy_compare(self.intf_scale_factor, scale) {
            return Ok(false);
        }
        self.intf_scale_factor = scale;
        let scaled = self.width();
        self.signals.emit(&SidePanelCtxEvent::WidthChanged(scaled));
        Ok(true)
    }

    /// Sets docked state (`SidePanelCtx::setDocked`), emitting `DockedChanged` if changed.
    pub fn set_docked(&mut self, value: bool) -> bool {
        if value == self.docked {
            return false;
        }
        self.docked = value;
        self.signals.emit(&SidePanelCtxEvent::DockedChanged(value));
        true
    }

    /// Sets visibility (`SidePanelCtx::setVisible`), emitting `VisibleChanged` if changed.
    pub fn set_visible(&mut self, value: bool) -> bool {
        if value == self.visible {
            return false;
        }
        self.visible = value;
        self.signals.emit(&SidePanelCtxEvent::VisibleChanged(value));
        true
    }

    /// Sets scaled width (`SidePanelCtx::setWidth`), converting to dp and emitting `WidthChanged`.
    pub fn set_width(&mut self, value: f64) -> VlcResult<bool> {
        if !value.is_finite() {
            return Err(VlcError::InvalidArg(format!(
                "side panel width must be finite: {value}"
            )));
        }
        let unscaled_value = value / self.intf_scale_factor;
        if fuzzy_compare(self.width_dp, unscaled_value) {
            return Ok(false);
        }
        self.width_dp = unscaled_value;
        let scaled = self.width();
        self.signals.emit(&SidePanelCtxEvent::WidthChanged(scaled));
        Ok(true)
    }

    /// Sets the badge type (`SidePanelCtx::setBadge`), emitting `BadgeChanged` if changed.
    pub fn set_badge(&mut self, badge: BadgeType) -> bool {
        if self.badge == badge {
            return false;
        }
        self.badge = badge;
        self.signals.emit(&SidePanelCtxEvent::BadgeChanged(badge));
        true
    }

    /// Connects a signal listener and returns its handle ID.
    pub fn connect(&mut self, listener: impl FnMut(&SidePanelCtxEvent) + Send + 'static) -> usize {
        self.signals.connect(listener)
    }

    /// Disconnects a signal listener by handle ID.
    pub fn disconnect(&mut self, id: usize) -> bool {
        self.signals.disconnect(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn search_ctx_tracks_pattern_availability_and_signals() {
        let mut ctx = SearchCtx::new();
        assert_eq!(ctx.pattern(), "");
        assert!(!ctx.available());

        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        let id = ctx.connect(move |ev| {
            sink.lock().expect("lock poisoned").push(ev.clone());
        });

        assert!(ctx.set_pattern("opus"));
        assert!(!ctx.set_pattern("opus"));
        assert!(ctx.set_available(true));
        assert!(!ctx.set_available(true));
        ctx.ask_show();

        assert!(ctx.disconnect(id));
        assert!(ctx.set_pattern("flac"));

        let recorded = events.lock().expect("lock poisoned").clone();
        assert_eq!(
            recorded,
            vec![
                SearchCtxEvent::PatternChanged("opus".to_string()),
                SearchCtxEvent::AvailableChanged(true),
                SearchCtxEvent::AskShow,
            ]
        );
    }

    #[test]
    fn sort_ctx_updates_model_and_derives_availability() {
        let mut ctx = SortCtx::new();
        assert_eq!(ctx.order(), SortOrder::DescendingOrder);
        assert!(!ctx.available());

        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        ctx.connect(move |ev| {
            sink.lock().expect("lock poisoned").push(ev.clone());
        });

        let empty_arr = JsValue::Array(Vec::new());
        assert!(ctx.set_model(empty_arr.clone()));
        assert!(!ctx.available());
        assert!(!ctx.set_model(empty_arr));

        let populated = JsValue::Array(vec![JsValue::String("title".to_string())]);
        assert!(ctx.set_model(populated.clone()));
        assert!(ctx.available());

        // NaN !== NaN under JS strict equality.
        assert!(ctx.set_model(JsValue::Number(f64::NAN)));
        assert!(!ctx.available());
        assert!(ctx.set_model(JsValue::Number(f64::NAN)));

        assert!(ctx.set_criteria("duration"));
        assert!(ctx.set_order(SortOrder::AscendingOrder));
        ctx.ask_show();

        let recorded = events.lock().expect("lock poisoned").clone();
        assert_eq!(recorded.len(), 9);
        assert_eq!(recorded[0], SortCtxEvent::ModelChanged(JsValue::Array(Vec::new())));
        assert_eq!(recorded[1], SortCtxEvent::ModelChanged(populated));
        assert_eq!(recorded[2], SortCtxEvent::AvailableChanged(true));
        assert!(matches!(
            recorded[3],
            SortCtxEvent::ModelChanged(JsValue::Number(n)) if n.is_nan()
        ));
        assert_eq!(recorded[4], SortCtxEvent::AvailableChanged(false));
        assert!(matches!(
            recorded[5],
            SortCtxEvent::ModelChanged(JsValue::Number(n)) if n.is_nan()
        ));
        assert_eq!(
            recorded[6..],
            [
                SortCtxEvent::CriteriaChanged("duration".to_string()),
                SortCtxEvent::OrderChanged(SortOrder::AscendingOrder),
                SortCtxEvent::AskShow,
            ]
        );
    }

    #[test]
    fn side_panel_ctx_defaults_and_state_transitions() {
        let mut panel = SidePanelCtx::default();
        assert!(panel.is_visible());
        assert!(!panel.is_docked());
        assert_eq!(panel.badge(), BadgeType::BadgeNone);
        assert_eq!(panel.width(), 120.0);

        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        panel.connect(move |ev| {
            sink.lock().expect("lock poisoned").push(ev.clone());
        });

        assert!(!panel.set_visible(true));
        assert!(panel.set_visible(false));
        assert!(panel.set_docked(true));
        assert!(!panel.set_docked(true));
        assert!(panel.set_badge(BadgeType::BadgePositive));
        assert!(!panel.set_badge(BadgeType::BadgePositive));

        let recorded = events.lock().expect("lock poisoned").clone();
        assert_eq!(
            recorded,
            vec![
                SidePanelCtxEvent::VisibleChanged(false),
                SidePanelCtxEvent::DockedChanged(true),
                SidePanelCtxEvent::BadgeChanged(BadgeType::BadgePositive),
            ]
        );
    }

    #[test]
    fn side_panel_ctx_dp_scaling_and_validation() {
        assert!(SidePanelCtx::new(0.0).is_err());
        assert!(SidePanelCtx::new(-1.5).is_err());
        assert!(SidePanelCtx::new(f64::NAN).is_err());

        let mut panel = SidePanelCtx::new(2.0).expect("valid scale");
        assert_eq!(panel.width(), 240.0);

        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        panel.connect(move |ev| {
            sink.lock().expect("lock poisoned").push(ev.clone());
        });

        assert!(panel.set_width(300.0).expect("finite width"));
        assert_eq!(panel.unscaled_width_dp(), 150.0);
        assert_eq!(panel.width(), 300.0);
        assert!(!panel.set_width(300.0).expect("fuzzy equal"));

        assert!(panel.set_intf_scale_factor(1.5).expect("valid scale"));
        assert_eq!(panel.width(), 225.0);
        assert!(panel.set_width(f64::INFINITY).is_err());
        assert!(panel.set_intf_scale_factor(0.0).is_err());

        let recorded = events.lock().expect("lock poisoned").clone();
        assert_eq!(
            recorded,
            vec![
                SidePanelCtxEvent::WidthChanged(300.0),
                SidePanelCtxEvent::WidthChanged(225.0),
            ]
        );
    }
}
