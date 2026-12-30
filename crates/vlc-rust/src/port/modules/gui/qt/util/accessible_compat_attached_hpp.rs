//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/accessible_compat_attached.hpp`.
//!
//! Upstream provenance:
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later
//!
//! Provides the `AccessibleCompatAttached` QML attached-property compatibility
//! layer and widget accessible-identifier helper declared in
//! `accessible_compat_attached.hpp`.

use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// QML element name registered by `QML_NAMED_ELEMENT(AccessibleCompat)`.
pub const QML_NAMED_ELEMENT: &str = "AccessibleCompat";

/// QML uncreatable diagnostic registered by `QML_UNCREATABLE(...)`.
pub const QML_UNCREATABLE_REASON: &str = "Compatibility for accessible";

/// QML property name exposed via `Q_PROPERTY(QString id ...)`.
pub const ACCESSIBLE_ID_PROPERTY: &str = "id";

/// Callback signature corresponding to the Qt signal `void IdChanged()`.
pub type IdChangedSignalHandler = Arc<dyn Fn() + Send + Sync>;

/// Trait representing a widget-like target (`QWidget*`) whose accessible
/// identifier can be updated via `AccessibleCompatAttached::set_widget_id`.
pub trait AccessibleWidget {
    /// Returns the widget's current accessible identifier.
    fn accessible_identifier(&self) -> &str;

    /// Sets the widget's accessible identifier.
    fn set_accessible_identifier(&mut self, id: &str);
}

/// Concrete widget representation implementing [`AccessibleWidget`].
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AccessibleWidgetObject {
    accessible_identifier: String,
}

impl AccessibleWidgetObject {
    /// Creates a widget representation with an empty accessible identifier.
    pub fn new() -> Self {
        Self::default()
    }
}

impl AccessibleWidget for AccessibleWidgetObject {
    fn accessible_identifier(&self) -> &str {
        &self.accessible_identifier
    }

    fn set_accessible_identifier(&mut self, id: &str) {
        self.accessible_identifier.clear();
        self.accessible_identifier.push_str(id);
    }
}

#[derive(Debug, Default)]
struct AccessibleParentState {
    accessible_id: String,
}

/// Shared handle representing a parent `QObject*` whose QML accessible
/// attached state can be read and mutated by [`AccessibleCompatAttached`].
#[derive(Debug, Clone, Default)]
pub struct AccessibleParent {
    state: Arc<Mutex<AccessibleParentState>>,
}

impl AccessibleParent {
    /// Creates a new parent object with an empty accessible identifier.
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads the parent object's current accessible identifier.
    pub fn accessible_id(&self) -> String {
        let guard = self.state.lock().unwrap_or_else(|p| p.into_inner());
        guard.accessible_id.clone()
    }

    /// Updates the parent object's accessible identifier.
    pub fn set_accessible_id(&self, id: &str) {
        let mut guard = self.state.lock().unwrap_or_else(|p| p.into_inner());
        guard.accessible_id.clear();
        guard.accessible_id.push_str(id);
    }
}

/// Attached-property compatibility object mirroring `AccessibleCompatAttached`.
///
/// Declared as `QML_UNCREATABLE("Compatibility for accessible")` and attached
/// to QML/Qt objects via [`AccessibleCompatAttached::qml_attached_properties`].
pub struct AccessibleCompatAttached {
    parent: Option<AccessibleParent>,
    id_changed_count: u64,
    id_changed_listeners: Vec<IdChangedSignalHandler>,
}

impl fmt::Debug for AccessibleCompatAttached {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccessibleCompatAttached")
            .field("parent", &self.parent)
            .field("id_changed_count", &self.id_changed_count)
            .field("listener_count", &self.id_changed_listeners.len())
            .finish()
    }
}

impl Default for AccessibleCompatAttached {
    fn default() -> Self {
        Self::new(None)
    }
}

impl AccessibleCompatAttached {
    /// Constructs an attached object bound to an optional parent (`QObject* parent = nullptr`).
    pub fn new(parent: Option<AccessibleParent>) -> Self {
        Self {
            parent,
            id_changed_count: 0,
            id_changed_listeners: Vec::new(),
        }
    }

    /// Factory method mirroring `AccessibleCompatAttached::qmlAttachedProperties(QObject* parent)`.
    pub fn qml_attached_properties(parent: Option<AccessibleParent>) -> Self {
        Self::new(parent)
    }

    /// Enforces `QML_UNCREATABLE("Compatibility for accessible")` when direct QML
    /// instantiation is attempted.
    pub fn try_create_qml_element() -> VlcResult<Self> {
        Err(VlcError::Unsupported(QML_UNCREATABLE_REASON.to_string()))
    }

    /// Returns the attached parent handle, if present.
    pub fn parent(&self) -> Option<&AccessibleParent> {
        self.parent.as_ref()
    }

    /// Sets the accessible `id` on the attached parent and emits `IdChanged`
    /// (mirrors `void setId(const QString& id)`).
    pub fn set_id(&mut self, id: &str) {
        if let Some(parent) = &self.parent {
            parent.set_accessible_id(id);
            self.emit_id_changed();
        }
    }

    /// Sets the accessible identifier on a widget target
    /// (mirrors `static void setId(QWidget* wd, const QString& id)`).
    pub fn set_widget_id<W: AccessibleWidget + ?Sized>(widget: &mut W, id: &str) {
        widget.set_accessible_identifier(id);
    }

    /// Checked variant of [`Self::set_widget_id`] returning [`VlcError::InvalidArg`]
    /// when a null widget pointer (`None`) is supplied.
    pub fn try_set_widget_id<W: AccessibleWidget + ?Sized>(
        widget: Option<&mut W>,
        id: &str,
    ) -> VlcResult<()> {
        match widget {
            Some(wd) => {
                Self::set_widget_id(wd, id);
                Ok(())
            }
            None => Err(VlcError::InvalidArg(
                "widget pointer must not be null".to_string(),
            )),
        }
    }

    /// Returns the accessible `id` from the attached parent, or an empty string
    /// when no parent is attached (mirrors `QString getId()`).
    pub fn get_id(&self) -> String {
        self.parent
            .as_ref()
            .map(AccessibleParent::accessible_id)
            .unwrap_or_default()
    }

    /// Connects a listener to the `IdChanged()` signal.
    pub fn connect_id_changed(&mut self, handler: IdChangedSignalHandler) {
        self.id_changed_listeners.push(handler);
    }

    /// Returns the total number of times `IdChanged()` has been emitted.
    pub fn id_changed_count(&self) -> u64 {
        self.id_changed_count
    }

    /// Emits the `IdChanged()` signal to all registered listeners.
    pub fn emit_id_changed(&mut self) {
        self.id_changed_count = self.id_changed_count.saturating_add(1);
        for listener in &self.id_changed_listeners {
            listener();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn qml_metadata_and_uncreatable_guard() {
        assert_eq!(QML_NAMED_ELEMENT, "AccessibleCompat");
        assert_eq!(QML_UNCREATABLE_REASON, "Compatibility for accessible");
        assert_eq!(ACCESSIBLE_ID_PROPERTY, "id");

        let err = AccessibleCompatAttached::try_create_qml_element().unwrap_err();
        assert_eq!(
            err,
            VlcError::Unsupported("Compatibility for accessible".to_string())
        );
    }

    #[test]
    fn attached_properties_set_get_and_signal() {
        let parent = AccessibleParent::new();
        let mut attached = AccessibleCompatAttached::qml_attached_properties(Some(parent.clone()));
        let signal_hits = Arc::new(AtomicUsize::new(0));
        let signal_hits_ref = Arc::clone(&signal_hits);

        attached.connect_id_changed(Arc::new(move || {
            signal_hits_ref.fetch_add(1, Ordering::SeqCst);
        }));

        assert_eq!(attached.get_id(), "");
        attached.set_id("main_toolbar_play");
        assert_eq!(attached.get_id(), "main_toolbar_play");
        assert_eq!(parent.accessible_id(), "main_toolbar_play");
        assert_eq!(attached.id_changed_count(), 1);
        assert_eq!(signal_hits.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn null_parent_defaults_cleanly() {
        let mut attached = AccessibleCompatAttached::new(None);
        assert!(attached.parent().is_none());
        assert_eq!(attached.get_id(), "");

        attached.set_id("ignored_without_parent");
        assert_eq!(attached.get_id(), "");
        assert_eq!(attached.id_changed_count(), 0);
    }

    #[test]
    fn widget_static_set_id_and_null_check() {
        let mut widget = AccessibleWidgetObject::new();
        AccessibleCompatAttached::set_widget_id(&mut widget, "volume_slider");
        assert_eq!(widget.accessible_identifier(), "volume_slider");

        AccessibleCompatAttached::try_set_widget_id(Some(&mut widget), "mute_button").unwrap();
        assert_eq!(widget.accessible_identifier(), "mute_button");

        let err = AccessibleCompatAttached::try_set_widget_id::<AccessibleWidgetObject>(
            None,
            "missing",
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
