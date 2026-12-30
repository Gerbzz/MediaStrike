//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/mainctx_submodels.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/maininterface/mainctx_submodels.cpp` (Copyright (C) 2025 VLC authors and VideoLAN)
//! - Companion declarations: `modules/gui/qt/maininterface/mainctx_submodels.hpp` (Copyright (C) 2023 VLC authors and VideoLAN)
//! - License: GPL-2.0-or-later (compatible with project LGPL-2.1-or-later / GPL-2.0-or-later provenance)

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

#[allow(unused_imports)]
use crate::prelude::*;

/// Default side panel logical width in density-independent pixels (`dp`).
pub const DEFAULT_SIDE_PANEL_WIDTH_DP: f64 = 120.0;

/// Default side panel visibility (`m_visible = true`).
pub const DEFAULT_SIDE_PANEL_VISIBLE: bool = true;

/// Default side panel docked state (`m_docked = false`).
pub const DEFAULT_SIDE_PANEL_DOCKED: bool = false;

/// Qt `qFuzzyCompare(double, double)` scale factor (`1e12`).
const QT_FUZZY_SCALE: f64 = 1_000_000_000_000.0;

/// Mirrors Qt's `qFuzzyCompare(double p1, double p2)`.
pub fn q_fuzzy_compare(p1: f64, p2: f64) -> bool {
    if p1.is_nan() || p2.is_nan() {
        return false;
    }
    (p1 - p2).abs() * QT_FUZZY_SCALE <= p1.abs().min(p2.abs())
}

/// Mirrors `MainCtx::dp(const double px, const double scale)` (`std::round(px * scale)`).
pub fn main_ctx_dp(px: f64, scale: f64) -> f64 {
    (px * scale).round()
}

/// Badge state displayed on a side panel (`SidePanelCtx::BadgeType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum BadgeType {
    #[default]
    BadgeNone = 0,
    BadgeNeutral = 1,
    BadgePositive = 2,
    BadgeNegative = 3,
}

type ScaleChangedCallback = Arc<Mutex<Box<dyn FnMut() + Send>>>;
type WeakScaleChangedCallback = Weak<Mutex<Box<dyn FnMut() + Send>>>;

struct MainCtxScaleInner {
    scale_bits: AtomicU64,
    scale_changed_listeners: Mutex<Vec<WeakScaleChangedCallback>>,
}

/// Shared interface scale factor provider modeling the `MainCtx` dependency of
/// `SidePanelCtx` (`getIntfScaleFactor()`, `dp()`, and `intfScaleFactorChanged`).
#[derive(Clone)]
pub struct MainCtxScale {
    inner: Arc<MainCtxScaleInner>,
}

impl Default for MainCtxScale {
    fn default() -> Self {
        Self {
            inner: Arc::new(MainCtxScaleInner {
                scale_bits: AtomicU64::new(1.0_f64.to_bits()),
                scale_changed_listeners: Mutex::new(Vec::new()),
            }),
        }
    }
}

impl fmt::Debug for MainCtxScale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MainCtxScale")
            .field("intf_scale_factor", &self.intf_scale_factor())
            .finish()
    }
}

impl MainCtxScale {
    /// Creates a new `MainCtxScale` with a strictly positive, finite scale factor.
    pub fn new(intf_scale_factor: f64) -> VlcResult<Self> {
        if !intf_scale_factor.is_finite() || intf_scale_factor <= 0.0 {
            return Err(VlcError::InvalidArg(
                "intfScaleFactor must be finite and greater than 0.0".to_string(),
            ));
        }
        Ok(Self {
            inner: Arc::new(MainCtxScaleInner {
                scale_bits: AtomicU64::new(intf_scale_factor.to_bits()),
                scale_changed_listeners: Mutex::new(Vec::new()),
            }),
        })
    }

    /// Returns the current interface scale factor (`MainCtx::getIntfScaleFactor`).
    pub fn intf_scale_factor(&self) -> f64 {
        f64::from_bits(self.inner.scale_bits.load(Ordering::Acquire))
    }

    /// Converts density-independent pixels (`px`) to scaled physical pixels (`MainCtx::dp`).
    pub fn dp(&self, px: f64) -> f64 {
        main_ctx_dp(px, self.intf_scale_factor())
    }

    /// Updates the interface scale factor and notifies connected `SidePanelCtx` instances
    /// via `intfScaleFactorChanged` when the value changes.
    pub fn set_intf_scale_factor(&self, scale: f64) -> VlcResult<bool> {
        if !scale.is_finite() || scale <= 0.0 {
            return Err(VlcError::InvalidArg(
                "intfScaleFactor must be finite and greater than 0.0".to_string(),
            ));
        }
        let current = self.intf_scale_factor();
        if q_fuzzy_compare(current, scale) {
            return Ok(false);
        }
        self.inner.scale_bits.store(scale.to_bits(), Ordering::Release);

        let active_callbacks: Vec<ScaleChangedCallback> = {
            let mut guard = self
                .inner
                .scale_changed_listeners
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            let mut live = Vec::with_capacity(guard.len());
            guard.retain(|weak_cb| {
                if let Some(cb) = weak_cb.upgrade() {
                    live.push(cb);
                    true
                } else {
                    false
                }
            });
            live
        };

        for cb in active_callbacks {
            let mut fn_guard = cb.lock().unwrap_or_else(|e| e.into_inner());
            (*fn_guard)();
        }
        Ok(true)
    }

    fn connect_scale_changed(&self, callback: WeakScaleChangedCallback) {
        let mut guard = self
            .inner
            .scale_changed_listeners
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        guard.push(callback);
    }
}

type BoolCallback = Arc<Mutex<Box<dyn FnMut(bool) + Send>>>;
type WidthCallback = Arc<Mutex<Box<dyn FnMut(f64) + Send>>>;
type BadgeCallback = Arc<Mutex<Box<dyn FnMut(BadgeType) + Send>>>;

struct SidePanelState {
    ctx: MainCtxScale,
    visible: bool,
    docked: bool,
    badge: BadgeType,
    width_dp: f64,
}

#[derive(Default)]
struct SidePanelListeners {
    visible_changed: Vec<BoolCallback>,
    docked_changed: Vec<BoolCallback>,
    width_changed: Vec<WidthCallback>,
    badge_changed: Vec<BadgeCallback>,
}

/// Side panel UI submodel context (`SidePanelCtx`).
///
/// Tracks `visible`, `docked`, `badge`, and DPI-scaled `width` properties, and
/// automatically emits `widthChanged(width())` when the associated `MainCtxScale`
/// emits `intfScaleFactorChanged`.
#[derive(Clone)]
pub struct SidePanelCtx {
    state: Arc<Mutex<SidePanelState>>,
    listeners: Arc<Mutex<SidePanelListeners>>,
    _scale_connection: ScaleChangedCallback,
}

impl fmt::Debug for SidePanelCtx {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let width_px = state.ctx.dp(state.width_dp);
        f.debug_struct("SidePanelCtx")
            .field("visible", &state.visible)
            .field("docked", &state.docked)
            .field("badge", &state.badge)
            .field("width_dp", &state.width_dp)
            .field("width", &width_px)
            .field("intf_scale_factor", &state.ctx.intf_scale_factor())
            .finish()
    }
}

impl SidePanelCtx {
    /// Constructs a new `SidePanelCtx` attached to `ctx`, matching
    /// `SidePanelCtx::SidePanelCtx(MainCtx* ctx, QObject* parent)`.
    pub fn new(ctx: MainCtxScale) -> Self {
        let state = Arc::new(Mutex::new(SidePanelState {
            ctx: ctx.clone(),
            visible: DEFAULT_SIDE_PANEL_VISIBLE,
            docked: DEFAULT_SIDE_PANEL_DOCKED,
            badge: BadgeType::BadgeNone,
            width_dp: DEFAULT_SIDE_PANEL_WIDTH_DP,
        }));
        let listeners = Arc::new(Mutex::new(SidePanelListeners::default()));

        let weak_state = Arc::downgrade(&state);
        let weak_listeners = Arc::downgrade(&listeners);
        let scale_connection: ScaleChangedCallback = Arc::new(Mutex::new(Box::new(move || {
            let (Some(state_arc), Some(listeners_arc)) =
                (weak_state.upgrade(), weak_listeners.upgrade())
            else {
                return;
            };
            let current_width = {
                let s = state_arc.lock().unwrap_or_else(|e| e.into_inner());
                s.ctx.dp(s.width_dp)
            };
            Self::emit_width_changed(&listeners_arc, current_width);
        })));

        ctx.connect_scale_changed(Arc::downgrade(&scale_connection));

        Self {
            state,
            listeners,
            _scale_connection: scale_connection,
        }
    }

    /// Checked constructor mirroring `assert(m_ctx)` in `SidePanelCtx::SidePanelCtx`.
    pub fn try_new(ctx: Option<MainCtxScale>) -> VlcResult<Self> {
        match ctx {
            Some(c) => Ok(Self::new(c)),
            None => Err(VlcError::InvalidArg(
                "SidePanelCtx requires a non-null MainCtxScale".to_string(),
            )),
        }
    }

    /// Returns whether the side panel is docked (`SidePanelCtx::isDocked`).
    pub fn is_docked(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .docked
    }

    /// Returns whether the side panel is visible (`SidePanelCtx::isVisible`).
    pub fn is_visible(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .visible
    }

    /// Returns the current badge state (`SidePanelCtx::badge`).
    pub fn badge(&self) -> BadgeType {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .badge
    }

    /// Returns the stored unscaled width in `dp` (`m_width`).
    pub fn width_dp(&self) -> f64 {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .width_dp
    }

    /// Returns the DPI-scaled side panel width (`SidePanelCtx::width` -> `m_ctx->dp(m_width)`).
    pub fn width(&self) -> f64 {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.ctx.dp(state.width_dp)
    }

    /// Sets the docked state and emits `dockedChanged(value)` if it changed (`SidePanelCtx::setDocked`).
    pub fn set_docked(&self, value: bool) -> bool {
        {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if value == state.docked {
                return false;
            }
            state.docked = value;
        }
        let callbacks = {
            let guard = self.listeners.lock().unwrap_or_else(|e| e.into_inner());
            guard.docked_changed.clone()
        };
        for cb in callbacks {
            let mut f = cb.lock().unwrap_or_else(|e| e.into_inner());
            (*f)(value);
        }
        true
    }

    /// Sets the visibility and emits `visibleChanged(value)` if it changed (`SidePanelCtx::setVisible`).
    pub fn set_visible(&self, value: bool) -> bool {
        {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if value == state.visible {
                return false;
            }
            state.visible = value;
        }
        let callbacks = {
            let guard = self.listeners.lock().unwrap_or_else(|e| e.into_inner());
            guard.visible_changed.clone()
        };
        for cb in callbacks {
            let mut f = cb.lock().unwrap_or_else(|e| e.into_inner());
            (*f)(value);
        }
        true
    }

    /// Sets the scaled width (`SidePanelCtx::setWidth`), converting to unscaled `dp`,
    /// comparing with `qFuzzyCompare`, and emitting `widthChanged(width())` on change.
    pub fn set_width(&self, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        let new_scaled_width = {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let scale = state.ctx.intf_scale_factor();
            if !scale.is_finite() || scale <= 0.0 {
                return false;
            }
            let unscaled_value = value / scale;
            if q_fuzzy_compare(state.width_dp, unscaled_value) {
                return false;
            }
            state.width_dp = unscaled_value;
            state.ctx.dp(state.width_dp)
        };
        Self::emit_width_changed(&self.listeners, new_scaled_width);
        true
    }

    /// Sets the badge state and emits `badgeChanged(badge)` if it changed (`SidePanelCtx::setBadge`).
    pub fn set_badge(&self, badge: BadgeType) -> bool {
        {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if state.badge == badge {
                return false;
            }
            state.badge = badge;
        }
        let callbacks = {
            let guard = self.listeners.lock().unwrap_or_else(|e| e.into_inner());
            guard.badge_changed.clone()
        };
        for cb in callbacks {
            let mut f = cb.lock().unwrap_or_else(|e| e.into_inner());
            (*f)(badge);
        }
        true
    }

    /// Connects a listener to the `visibleChanged(bool)` signal.
    pub fn on_visible_changed<F>(&self, cb: F)
    where
        F: FnMut(bool) + Send + 'static,
    {
        let mut guard = self.listeners.lock().unwrap_or_else(|e| e.into_inner());
        guard.visible_changed.push(Arc::new(Mutex::new(Box::new(cb))));
    }

    /// Connects a listener to the `dockedChanged(bool)` signal.
    pub fn on_docked_changed<F>(&self, cb: F)
    where
        F: FnMut(bool) + Send + 'static,
    {
        let mut guard = self.listeners.lock().unwrap_or_else(|e| e.into_inner());
        guard.docked_changed.push(Arc::new(Mutex::new(Box::new(cb))));
    }

    /// Connects a listener to the `widthChanged(double)` signal.
    pub fn on_width_changed<F>(&self, cb: F)
    where
        F: FnMut(f64) + Send + 'static,
    {
        let mut guard = self.listeners.lock().unwrap_or_else(|e| e.into_inner());
        guard.width_changed.push(Arc::new(Mutex::new(Box::new(cb))));
    }

    /// Connects a listener to the `badgeChanged(BadgeType)` signal.
    pub fn on_badge_changed<F>(&self, cb: F)
    where
        F: FnMut(BadgeType) + Send + 'static,
    {
        let mut guard = self.listeners.lock().unwrap_or_else(|e| e.into_inner());
        guard.badge_changed.push(Arc::new(Mutex::new(Box::new(cb))));
    }

    fn emit_width_changed(listeners: &Arc<Mutex<SidePanelListeners>>, width: f64) {
        let callbacks = {
            let guard = listeners.lock().unwrap_or_else(|e| e.into_inner());
            guard.width_changed.clone()
        };
        for cb in callbacks {
            let mut f = cb.lock().unwrap_or_else(|e| e.into_inner());
            (*f)(width);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_defaults_and_null_ctx_rejection() {
        assert_eq!(
            SidePanelCtx::try_new(None).unwrap_err(),
            VlcError::InvalidArg("SidePanelCtx requires a non-null MainCtxScale".to_string())
        );
        assert!(MainCtxScale::new(0.0).is_err());
        assert!(MainCtxScale::new(-1.0).is_err());
        assert!(MainCtxScale::new(f64::NAN).is_err());

        let panel = SidePanelCtx::new(MainCtxScale::default());
        assert!(panel.is_visible());
        assert!(!panel.is_docked());
        assert_eq!(panel.badge(), BadgeType::BadgeNone);
        assert_eq!(panel.width_dp(), 120.0);
        assert_eq!(panel.width(), 120.0);
    }

    #[test]
    fn test_docked_visible_badge_emit_only_on_change() {
        let panel = SidePanelCtx::new(MainCtxScale::default());
        let docked_events = Arc::new(Mutex::new(Vec::new()));
        let visible_events = Arc::new(Mutex::new(Vec::new()));
        let badge_events = Arc::new(Mutex::new(Vec::new()));

        let docked_log = Arc::clone(&docked_events);
        panel.on_docked_changed(move |v| docked_log.lock().unwrap().push(v));
        let visible_log = Arc::clone(&visible_events);
        panel.on_visible_changed(move |v| visible_log.lock().unwrap().push(v));
        let badge_log = Arc::clone(&badge_events);
        panel.on_badge_changed(move |b| badge_log.lock().unwrap().push(b));

        assert!(!panel.set_docked(false));
        assert!(panel.set_docked(true));
        assert!(!panel.set_docked(true));
        assert!(panel.is_docked());

        assert!(!panel.set_visible(true));
        assert!(panel.set_visible(false));
        assert!(!panel.set_visible(false));
        assert!(!panel.is_visible());

        assert!(!panel.set_badge(BadgeType::BadgeNone));
        assert!(panel.set_badge(BadgeType::BadgePositive));
        assert!(!panel.set_badge(BadgeType::BadgePositive));
        assert_eq!(panel.badge(), BadgeType::BadgePositive);

        assert_eq!(&*docked_events.lock().unwrap(), &[true]);
        assert_eq!(&*visible_events.lock().unwrap(), &[false]);
        assert_eq!(&*badge_events.lock().unwrap(), &[BadgeType::BadgePositive]);
    }

    #[test]
    fn test_set_width_scaling_and_fuzzy_compare() {
        assert!(q_fuzzy_compare(120.0, 120.0));
        assert!(q_fuzzy_compare(120.0, 120.0 + 1e-13));
        assert!(!q_fuzzy_compare(120.0, 121.0));
        assert!(q_fuzzy_compare(0.0, 0.0));
        assert!(!q_fuzzy_compare(f64::NAN, 1.0));

        let ctx = MainCtxScale::new(1.5).unwrap();
        let panel = SidePanelCtx::new(ctx);
        let width_events = Arc::new(Mutex::new(Vec::new()));
        let width_log = Arc::clone(&width_events);
        panel.on_width_changed(move |w| width_log.lock().unwrap().push(w));

        assert_eq!(panel.width(), 180.0);
        assert!(!panel.set_width(180.0));
        assert!(panel.set_width(225.0));
        assert!((panel.width_dp() - 150.0).abs() < 1e-12);
        assert_eq!(panel.width(), 225.0);
        assert!(!panel.set_width(225.0));
        assert!(!panel.set_width(f64::NAN));

        assert_eq!(&*width_events.lock().unwrap(), &[225.0]);
    }

    #[test]
    fn test_scale_factor_change_emits_width_changed_until_dropped() {
        let ctx = MainCtxScale::new(1.0).unwrap();
        let panel = SidePanelCtx::new(ctx.clone());
        let width_events = Arc::new(Mutex::new(Vec::new()));
        let width_log = Arc::clone(&width_events);
        panel.on_width_changed(move |w| width_log.lock().unwrap().push(w));

        assert!(ctx.set_intf_scale_factor(2.0).unwrap());
        assert_eq!(panel.width(), 240.0);
        assert!(!ctx.set_intf_scale_factor(2.0).unwrap());

        drop(panel);
        assert!(ctx.set_intf_scale_factor(1.25).unwrap());
        assert_eq!(&*width_events.lock().unwrap(), &[240.0]);
    }
}
