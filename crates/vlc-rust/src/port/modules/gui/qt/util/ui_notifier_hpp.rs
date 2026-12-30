//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/ui_notifier.hpp`
//! (with behavioral contracts aligned with `modules/gui/qt/util/ui_notifier.cpp`).
//!
//! Upstream copyright and license provenance:
//! Copyright (C) 2025 the VideoLAN team
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::fmt;

use crate::prelude::*;

/// Notification categories emitted by [`UINotifier`], mirroring `UINotifier::ID`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum NotificationId {
    /// Interface scale factor changed (`UINotifier::Scale`).
    Scale = 0,
    /// Minimal view mode toggled on (`UINotifier::MinimalView`).
    MinimalView = 1,
}

/// Upstream-compatible type alias for `UINotifier::ID`.
#[allow(non_camel_case_types)]
pub type ID = NotificationId;

impl NotificationId {
    /// Returns a stable human-readable identifier string for this notification ID.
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

impl TryFrom<u32> for NotificationId {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Scale),
            1 => Ok(Self::MinimalView),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown UINotifier::ID value: {value}"
            ))),
        }
    }
}

/// Payload emitted by the `showNotification(ID id, const QString &text)` signal.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NotificationEvent {
    pub id: NotificationId,
    pub text: String,
}

impl NotificationEvent {
    /// Creates a new notification event.
    pub fn new(id: NotificationId, text: impl Into<String>) -> Self {
        Self {
            id,
            text: text.into(),
        }
    }
}

/// Marker type representing a QML engine handle in [`UINotifier::create`].
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct QmlEngine;

/// Marker type representing a QJSEngine handle in [`UINotifier::create`].
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct JsEngine;

/// Minimal pure-Rust representation of `MainCtx` state observed by [`UINotifier`].
#[derive(Debug, Clone, PartialEq)]
pub struct MainCtx {
    intf_scale_factor: f64,
    minimal_view: bool,
}

impl Default for MainCtx {
    fn default() -> Self {
        Self {
            intf_scale_factor: 1.0,
            minimal_view: false,
        }
    }
}

impl MainCtx {
    /// Constructs a [`MainCtx`] with validated scale factor and minimal-view flag.
    pub fn new(intf_scale_factor: f64, minimal_view: bool) -> VlcResult<Self> {
        let mut ctx = Self {
            intf_scale_factor: 1.0,
            minimal_view,
        };
        ctx.set_intf_scale_factor(intf_scale_factor)?;
        Ok(ctx)
    }

    /// Returns the current interface scale factor (`MainCtx::getIntfScaleFactor`).
    pub fn intf_scale_factor(&self) -> f64 {
        self.intf_scale_factor
    }

    /// Updates the interface scale factor after validating that it is finite and positive.
    pub fn set_intf_scale_factor(&mut self, scale_factor: f64) -> VlcResult<()> {
        if !scale_factor.is_finite() || scale_factor <= 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "interface scale factor must be finite and > 0, got {scale_factor}"
            )));
        }
        self.intf_scale_factor = scale_factor;
        Ok(())
    }

    /// Returns whether minimal view mode is active (`MainCtx::isMinimalView`).
    pub fn is_minimal_view(&self) -> bool {
        self.minimal_view
    }

    /// Sets minimal view mode state.
    pub fn set_minimal_view(&mut self, minimal_view: bool) {
        self.minimal_view = minimal_view;
    }
}

type NotificationListener = Box<dyn FnMut(NotificationId, &str) + Send>;

/// Emits UI overlay notifications in response to `MainCtx` state changes.
///
/// Mirrors `UINotifier` from `modules/gui/qt/util/ui_notifier.hpp`.
pub struct UINotifier {
    ctx: MainCtx,
    notifications_setup: bool,
    scale_notifications_enabled: bool,
    minimal_view_notifications_enabled: bool,
    history: Vec<NotificationEvent>,
    listeners: Vec<NotificationListener>,
}

impl fmt::Debug for UINotifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UINotifier")
            .field("ctx", &self.ctx)
            .field("notifications_setup", &self.notifications_setup)
            .field("scale_notifications_enabled", &self.scale_notifications_enabled)
            .field(
                "minimal_view_notifications_enabled",
                &self.minimal_view_notifications_enabled,
            )
            .field("history", &self.history)
            .field("listener_count", &self.listeners.len())
            .finish()
    }
}

impl UINotifier {
    /// Constructs a new [`UINotifier`] bound to `ctx` and sets up notifications.
    ///
    /// Mirrors `UINotifier::UINotifier(MainCtx *ctx, QObject *parent = nullptr)`.
    pub fn new(ctx: MainCtx) -> Self {
        let mut notifier = Self {
            ctx,
            notifications_setup: false,
            scale_notifications_enabled: false,
            minimal_view_notifications_enabled: false,
            history: Vec::new(),
            listeners: Vec::new(),
        };
        notifier.setup_notifications();
        notifier
    }

    /// Factory constructor mirroring `UINotifier::create(QQmlEngine*, QJSEngine*)`.
    ///
    /// Returns [`VlcError::NoObj`] if no `MainCtx` instance is available.
    pub fn create(
        _qml_engine: Option<&QmlEngine>,
        _js_engine: Option<&JsEngine>,
        ctx: Option<MainCtx>,
    ) -> VlcResult<Self> {
        let ctx = ctx.ok_or(VlcError::NoObj)?;
        Ok(Self::new(ctx))
    }

    /// Returns a read-only reference to the bound [`MainCtx`].
    pub fn ctx(&self) -> &MainCtx {
        &self.ctx
    }

    /// Returns whether `setupNotifications()` has been executed.
    pub fn is_configured(&self) -> bool {
        self.notifications_setup
    }

    /// Connects a callback slot to the `showNotification(ID id, const QString &text)` signal.
    pub fn connect_show_notification<F>(&mut self, listener: F)
    where
        F: FnMut(NotificationId, &str) + Send + 'static,
    {
        self.listeners.push(Box::new(listener));
    }

    /// Emits `showNotification(id, text)` to all connected listeners and appends to history.
    pub fn show_notification(&mut self, id: NotificationId, text: impl Into<String>) {
        let text = text.into();
        for listener in &mut self.listeners {
            listener(id, &text);
        }
        self.history.push(NotificationEvent::new(id, text));
    }

    /// Handles `MainCtx::intfScaleFactorChanged`, updating `ctx` and emitting
    /// `NotificationId::Scale` with `"Scale: <percent>%"`.
    pub fn notify_scale_factor_changed(&mut self, scale_factor: f64) -> VlcResult<()> {
        self.ctx.set_intf_scale_factor(scale_factor)?;
        if self.scale_notifications_enabled {
            let pct = format_scale_percent(self.ctx.intf_scale_factor() * 100.0);
            self.show_notification(NotificationId::Scale, format!("Scale: {pct}%"));
        }
        Ok(())
    }

    /// Handles `MainCtx::mainInterfaceModesChanged`, updating `ctx` and emitting
    /// `NotificationId::MinimalView` when minimal view is active.
    pub fn notify_main_interface_modes_changed(&mut self, minimal_view: bool) {
        self.ctx.set_minimal_view(minimal_view);
        if self.minimal_view_notifications_enabled && self.ctx.is_minimal_view() {
            self.show_notification(NotificationId::MinimalView, "Minimal View");
        }
    }

    /// Returns all emitted notification events recorded so far.
    pub fn notifications(&self) -> &[NotificationEvent] {
        &self.history
    }

    /// Drains and returns all recorded notification events.
    pub fn take_notifications(&mut self) -> Vec<NotificationEvent> {
        std::mem::take(&mut self.history)
    }

    /// Clears recorded notification events without removing connected listeners.
    pub fn clear_notifications(&mut self) {
        self.history.clear();
    }

    /// Configures internal signal connections (`UINotifier::setupNotifications`).
    fn setup_notifications(&mut self) {
        self.notifications_setup = true;
        self.scale_notifications_enabled = true;
        self.minimal_view_notifications_enabled = true;
    }
}

/// Formats percentage values similarly to `QString::number(val, 'g', 6)` without
/// trailing decimal zeroes for clean integer/half-step percentages.
fn format_scale_percent(percent: f64) -> String {
    let rounded = (percent * 1000.0).round() / 1000.0;
    let formatted = format!("{rounded:.3}");
    let trimmed = formatted.trim_end_matches('0').trim_end_matches('.');
    if trimmed.is_empty() || trimmed == "-0" {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn notification_id_conversions_and_alias() {
        assert_eq!(ID::Scale as u32, 0);
        assert_eq!(ID::MinimalView as u32, 1);
        assert_eq!(NotificationId::try_from(0), Ok(NotificationId::Scale));
        assert_eq!(NotificationId::try_from(1), Ok(NotificationId::MinimalView));
        assert!(matches!(
            NotificationId::try_from(2),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(NotificationId::Scale.to_string(), "Scale");
        assert_eq!(NotificationId::MinimalView.to_string(), "MinimalView");
    }

    #[test]
    fn create_requires_main_ctx_and_configures_notifier() {
        let qml = QmlEngine;
        let js = JsEngine;

        let missing = UINotifier::create(Some(&qml), Some(&js), None);
        assert_eq!(missing.unwrap_err(), VlcError::NoObj);

        let ctx = MainCtx::new(1.0, false).expect("valid MainCtx");
        let notifier = UINotifier::create(Some(&qml), Some(&js), Some(ctx)).expect("created");
        assert!(notifier.is_configured());
        assert_eq!(notifier.ctx().intf_scale_factor(), 1.0);
        assert!(!notifier.ctx().is_minimal_view());
    }

    #[test]
    fn scale_factor_notifications_and_validation() {
        let mut notifier = UINotifier::new(MainCtx::default());
        let received = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&received);
        notifier.connect_show_notification(move |id, text| {
            sink.lock()
                .expect("mutex poisoned")
                .push((id, text.to_string()));
        });

        notifier
            .notify_scale_factor_changed(1.5)
            .expect("valid scale 1.5");
        notifier
            .notify_scale_factor_changed(1.255)
            .expect("valid scale 1.255");

        assert!(matches!(
            notifier.notify_scale_factor_changed(0.0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            notifier.notify_scale_factor_changed(f64::NAN),
            Err(VlcError::InvalidArg(_))
        ));

        let expected = vec![
            (NotificationId::Scale, "Scale: 150%".to_string()),
            (NotificationId::Scale, "Scale: 125.5%".to_string()),
        ];
        assert_eq!(
            *received.lock().expect("mutex poisoned"),
            expected
        );
        assert_eq!(notifier.notifications().len(), 2);
        assert_eq!(notifier.ctx().intf_scale_factor(), 1.255);
    }

    #[test]
    fn minimal_view_emits_only_when_enabled() {
        let mut notifier = UINotifier::new(MainCtx::default());

        notifier.notify_main_interface_modes_changed(false);
        assert!(notifier.notifications().is_empty());

        notifier.notify_main_interface_modes_changed(true);
        let events = notifier.take_notifications();
        assert_eq!(
            events,
            vec![NotificationEvent::new(
                NotificationId::MinimalView,
                "Minimal View"
            )]
        );
        assert!(notifier.ctx().is_minimal_view());
        assert!(notifier.notifications().is_empty());
    }
}
