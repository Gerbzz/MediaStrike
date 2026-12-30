//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/ui_notifier.cpp`
//! (with companion declarations from `modules/gui/qt/util/ui_notifier.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/util/ui_notifier.cpp`
//! - Copyright (C) 2025 the VideoLAN team
//! - License: `GPL-2.0-or-later` (distributed in `videolan/vlc` under
//!   `LGPL-2.1-or-later` / `GPL-2.0-or-later`).
//!
//! Bridges `MainCtx` state change signals (`intfScaleFactorChanged`,
//! `mainInterfaceModesChanged`) to transient UI notification events
//! (`showNotification(ID, text)`).

use std::fmt;

use crate::prelude::*;

/// Notification category identifier mirroring `UINotifier::ID`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u32)]
pub enum NotificationId {
    /// Interface scale percentage notification (`UINotifier::Scale`).
    Scale = 0,
    /// Minimal view mode notification (`UINotifier::MinimalView`).
    MinimalView = 1,
}

impl NotificationId {
    /// All defined `UINotifier::ID` variants in declaration order.
    pub const ALL: [Self; 2] = [Self::Scale, Self::MinimalView];

    /// Stable symbolic name matching the upstream `Q_ENUM(ID)` enumerator.
    #[inline]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Scale => "Scale",
            Self::MinimalView => "MinimalView",
        }
    }
}

impl fmt::Display for NotificationId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Signal payload emitted by `UINotifier::showNotification(ID id, const QString &text)`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct UiNotification {
    pub id: NotificationId,
    pub text: String,
}

impl UiNotification {
    /// Constructs a new notification with the given identifier and localized text.
    pub fn new(id: NotificationId, text: impl Into<String>) -> Self {
        Self {
            id,
            text: text.into(),
        }
    }
}

/// `MainCtx` signals observed by [`UiNotifier::setup_notifications`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MainCtxSignal {
    /// Mirrors `MainCtx::intfScaleFactorChanged`.
    IntfScaleFactorChanged,
    /// Mirrors `MainCtx::mainInterfaceModesChanged`.
    MainInterfaceModesChanged,
}

/// Minimal `MainCtx` read interface consumed by [`UiNotifier`].
///
/// Mirrors `MainCtx::getIntfScaleFactor()` and `MainCtx::isMinimalView()`.
pub trait MainCtxContext {
    /// Returns the current interface scale factor (`MainCtx::getIntfScaleFactor()`).
    fn intf_scale_factor(&self) -> f64;

    /// Returns `true` when minimal view mode is active (`MainCtx::isMinimalView()`).
    fn is_minimal_view(&self) -> bool;
}

/// Concrete in-memory `MainCtx` state implementing [`MainCtxContext`].
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct BasicMainCtx {
    pub intf_scale_factor: f64,
    pub minimal_view: bool,
}

impl Default for BasicMainCtx {
    fn default() -> Self {
        Self {
            intf_scale_factor: 1.0,
            minimal_view: false,
        }
    }
}

impl BasicMainCtx {
    /// Creates a new `BasicMainCtx` with the given scale factor and minimal-view flag.
    pub const fn new(intf_scale_factor: f64, minimal_view: bool) -> Self {
        Self {
            intf_scale_factor,
            minimal_view,
        }
    }
}

impl MainCtxContext for BasicMainCtx {
    #[inline]
    fn intf_scale_factor(&self) -> f64 {
        self.intf_scale_factor
    }

    #[inline]
    fn is_minimal_view(&self) -> bool {
        self.minimal_view
    }
}

/// Formats a floating-point number identically to `QString::number(double)`
/// (default `'g'` format, precision 6 significant digits, without trailing
/// fractional zeros).
pub fn format_qt_number(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_string();
    }
    if value.is_infinite() {
        return if value.is_sign_negative() {
            "-inf".to_string()
        } else {
            "inf".to_string()
        };
    }
    if value == 0.0 {
        return "0".to_string();
    }

    const PRECISION: i32 = 6;
    let abs = value.abs();
    let exp = abs.log10().floor() as i32;
    let scale = 10_f64.powi(PRECISION - 1 - exp);
    let rounded_mantissa = (abs * scale).round();

    let (eff_exp, eff_abs) = if rounded_mantissa >= 10_f64.powi(PRECISION) {
        let next_exp = exp + 1;
        let next_val = (rounded_mantissa / 10.0) / 10_f64.powi(PRECISION - 1 - next_exp);
        (next_exp, next_val)
    } else {
        (exp, rounded_mantissa / scale)
    };

    let signed = if value.is_sign_negative() {
        -eff_abs
    } else {
        eff_abs
    };

    if (-4..PRECISION).contains(&eff_exp) {
        let decimals = (PRECISION - 1 - eff_exp).max(0) as usize;
        let mut out = format!("{signed:.decimals$}");
        trim_trailing_decimal_zeros(&mut out);
        if out == "-0" {
            return "0".to_string();
        }
        out
    } else {
        let mantissa = signed / 10_f64.powi(eff_exp);
        let decimals = (PRECISION - 1) as usize;
        let mut mantissa_str = format!("{mantissa:.decimals$}");
        trim_trailing_decimal_zeros(&mut mantissa_str);
        let sign = if eff_exp >= 0 { '+' } else { '-' };
        format!("{mantissa_str}e{sign}{:02}", eff_exp.abs())
    }
}

fn trim_trailing_decimal_zeros(s: &mut String) {
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
}

/// Formats the scale change notification message (`qtr("Scale: %1%").arg(scale)`).
pub fn format_scale_notification(intf_scale_factor: f64) -> String {
    let scale = format_qt_number(intf_scale_factor * 100.0);
    format!("Scale: {scale}%")
}

/// Callback type receiving emitted [`UiNotification`] events.
pub type NotificationListener = Box<dyn FnMut(&UiNotification)>;

/// Pure-Rust port of `UINotifier`.
///
/// Observes a [`MainCtxContext`] (`m_ctx`) and emits [`UiNotification`] events
/// when interface scale or interface mode signals are delivered.
pub struct UiNotifier<C: MainCtxContext> {
    ctx: C,
    notifications_connected: bool,
    emitted: Vec<UiNotification>,
    listeners: Vec<NotificationListener>,
}

impl<C: MainCtxContext + fmt::Debug> fmt::Debug for UiNotifier<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UiNotifier")
            .field("ctx", &self.ctx)
            .field("notifications_connected", &self.notifications_connected)
            .field("emitted", &self.emitted)
            .field("listener_count", &self.listeners.len())
            .finish()
    }
}

impl<C: MainCtxContext> UiNotifier<C> {
    /// Mirrors `UINotifier::create(QQmlEngine*, QJSEngine*)`.
    ///
    /// Upstream acquires `MainCtx::getInstance()` and asserts it is non-null.
    /// In pure Rust, missing singleton state returns `Err(VlcError::NoObj)`.
    pub fn create(ctx: Option<C>) -> VlcResult<Self> {
        let ctx = ctx.ok_or(VlcError::NoObj)?;
        Ok(Self::new(ctx))
    }

    /// Mirrors `UINotifier::UINotifier(MainCtx *ctx, QObject *parent)`.
    ///
    /// Stores `m_ctx` and invokes `setupNotifications()`.
    pub fn new(ctx: C) -> Self {
        let mut notifier = Self {
            ctx,
            notifications_connected: false,
            emitted: Vec::new(),
            listeners: Vec::new(),
        };
        notifier.setup_notifications();
        notifier
    }

    /// Mirrors `UINotifier::setupNotifications()`.
    ///
    /// Wires handlers for `MainCtx::intfScaleFactorChanged` and
    /// `MainCtx::mainInterfaceModesChanged`.
    pub fn setup_notifications(&mut self) {
        self.notifications_connected = true;
    }

    /// Returns `true` after `setupNotifications()` has connected the `MainCtx` handlers.
    #[inline]
    pub const fn is_connected(&self) -> bool {
        self.notifications_connected
    }

    /// Returns a shared reference to the underlying `MainCtx`.
    #[inline]
    pub const fn ctx(&self) -> &C {
        &self.ctx
    }

    /// Returns a mutable reference to the underlying `MainCtx`.
    #[inline]
    pub fn ctx_mut(&mut self) -> &mut C {
        &mut self.ctx
    }

    /// Registers a listener invoked whenever `showNotification` is emitted.
    pub fn connect_show_notification<F>(&mut self, listener: F)
    where
        F: FnMut(&UiNotification) + 'static,
    {
        self.listeners.push(Box::new(listener));
    }

    /// Dispatches a `MainCtx` signal to the connected notification slots.
    pub fn handle_signal(&mut self, signal: MainCtxSignal) -> Option<UiNotification> {
        if !self.notifications_connected {
            return None;
        }
        match signal {
            MainCtxSignal::IntfScaleFactorChanged => Some(self.on_intf_scale_factor_changed()),
            MainCtxSignal::MainInterfaceModesChanged => self.on_main_interface_modes_changed(),
        }
    }

    /// Slot connected to `MainCtx::intfScaleFactorChanged`.
    pub fn on_intf_scale_factor_changed(&mut self) -> UiNotification {
        let text = format_scale_notification(self.ctx.intf_scale_factor());
        let notification = UiNotification::new(NotificationId::Scale, text);
        self.emit_show_notification(notification.clone());
        notification
    }

    /// Slot connected to `MainCtx::mainInterfaceModesChanged`.
    pub fn on_main_interface_modes_changed(&mut self) -> Option<UiNotification> {
        if self.ctx.is_minimal_view() {
            let notification = UiNotification::new(NotificationId::MinimalView, "Minimal View");
            self.emit_show_notification(notification.clone());
            Some(notification)
        } else {
            None
        }
    }

    /// Returns all notifications emitted so far.
    #[inline]
    pub fn notifications(&self) -> &[UiNotification] {
        &self.emitted
    }

    /// Drains and returns all buffered notifications emitted so far.
    pub fn take_notifications(&mut self) -> Vec<UiNotification> {
        std::mem::take(&mut self.emitted)
    }

    /// Clears the buffered notification history.
    pub fn clear_notifications(&mut self) {
        self.emitted.clear();
    }

    fn emit_show_notification(&mut self, notification: UiNotification) {
        for listener in &mut self.listeners {
            listener(&notification);
        }
        self.emitted.push(notification);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_requires_main_ctx_instance() {
        let err = UiNotifier::<BasicMainCtx>::create(None).unwrap_err();
        assert_eq!(err, VlcError::NoObj);

        let notifier = UiNotifier::create(Some(BasicMainCtx::new(1.25, false))).unwrap();
        assert!(notifier.is_connected());
        assert_eq!(notifier.ctx().intf_scale_factor(), 1.25);
        assert!(notifier.notifications().is_empty());
    }

    #[test]
    fn scale_factor_signal_formats_percentage_without_float_noise() {
        let mut notifier = UiNotifier::new(BasicMainCtx::new(1.15, false));
        let mut observed = Vec::new();
        // Verify formatting across typical Qt scale factors including 1.15 (IEEE-754 114.99999999999999).
        let n1 = notifier.handle_signal(MainCtxSignal::IntfScaleFactorChanged).unwrap();
        observed.push(n1.clone());
        assert_eq!(n1.id, NotificationId::Scale);
        assert_eq!(n1.text, "Scale: 115%");

        notifier.ctx_mut().intf_scale_factor = 1.125;
        let n2 = notifier.handle_signal(MainCtxSignal::IntfScaleFactorChanged).unwrap();
        observed.push(n2.clone());
        assert_eq!(n2.text, "Scale: 112.5%");

        notifier.ctx_mut().intf_scale_factor = 0.3;
        let n3 = notifier.handle_signal(MainCtxSignal::IntfScaleFactorChanged).unwrap();
        observed.push(n3.clone());
        assert_eq!(n3.text, "Scale: 30%");

        assert_eq!(notifier.take_notifications(), observed);
        assert!(notifier.notifications().is_empty());
    }

    #[test]
    fn minimal_view_signal_emits_only_when_minimal_view_active() {
        let mut notifier = UiNotifier::new(BasicMainCtx::new(1.0, false));
        let callback_count = std::rc::Rc::new(std::cell::Cell::new(0usize));
        let last_seen = std::rc::Rc::new(std::cell::RefCell::new(None::<UiNotification>));
        let callback_count_clone = std::rc::Rc::clone(&callback_count);
        let last_seen_clone = std::rc::Rc::clone(&last_seen);
        notifier.connect_show_notification(move |note| {
            callback_count_clone.set(callback_count_clone.get() + 1);
            *last_seen_clone.borrow_mut() = Some(note.clone());
        });

        assert_eq!(
            notifier.handle_signal(MainCtxSignal::MainInterfaceModesChanged),
            None
        );
        assert_eq!(callback_count.get(), 0);
        assert!(last_seen.borrow().is_none());

        notifier.ctx_mut().minimal_view = true;
        let note = notifier
            .handle_signal(MainCtxSignal::MainInterfaceModesChanged)
            .unwrap();
        assert_eq!(callback_count.get(), 1);
        assert_eq!(note.id, NotificationId::MinimalView);
        assert_eq!(note.text, "Minimal View");
        assert_eq!(last_seen.borrow().as_ref(), Some(&note));
        assert_eq!(notifier.notifications(), &[note]);
    }

    #[test]
    fn qt_number_formatting_handles_rounding_and_exponents() {
        assert_eq!(format_qt_number(0.0), "0");
        assert_eq!(format_qt_number(-0.0), "0");
        assert_eq!(format_qt_number(100.0), "100");
        assert_eq!(format_qt_number(133.3333333), "133.333");
        assert_eq!(format_qt_number(999_999.9), "1e+06");
        assert_eq!(format_qt_number(0.00001), "1e-05");
        assert!(format_qt_number(f64::NAN) == "nan");
        assert_eq!(format_qt_number(f64::INFINITY), "inf");
        assert_eq!(format_qt_number(f64::NEG_INFINITY), "-inf");
    }
}
