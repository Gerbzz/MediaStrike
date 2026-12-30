//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/accessible_compat_attached.cpp`
//! (and its companion declaration `modules/gui/qt/util/accessible_compat_attached.hpp`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/util/accessible_compat_attached.cpp`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC / MediaStrike crate)
//!
//! This module provides Qt6/QML accessibility identifier compatibility helpers:
//! - `AccessibleCompatAttached`: QML attached property wrapper (`AccessibleCompat.id`)
//!   bridging to `QQuickAccessibleAttached` when both accessibility and Qt Quick
//!   private APIs are enabled (`!QT_NO_ACCESSIBILITY && QT_QUICK_PRIVATE`).
//! - Widget-level `set_widget_id` forwarding to `setAccessibleIdentifier` when
//!   running on Qt >= 6.9.0.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use crate::prelude::*;

/// QML element name registered via `QML_NAMED_ELEMENT(AccessibleCompat)`.
pub const QML_NAMED_ELEMENT: &str = "AccessibleCompat";

/// QML uncreatable reason registered via `QML_UNCREATABLE("Compatibility for accessible")`.
pub const QML_UNCREATABLE_REASON: &str = "Compatibility for accessible";

/// Minimum Qt version (`6.9.0`) that provides `QWidget::setAccessibleIdentifier`.
pub const ACCESSIBLE_IDENTIFIER_MIN_QT: QtVersion = QtVersion::new(6, 9, 0);

/// Semantic Qt version representation matching `QT_VERSION_CHECK(major, minor, patch)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct QtVersion {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl QtVersion {
    /// Construct a `QtVersion`.
    pub const fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self { major, minor, patch }
    }

    /// Encode version as `QT_VERSION_CHECK(major, minor, patch)` (`(major << 16) | (minor << 8) | patch`).
    pub const fn to_qt_version_check(self) -> u32 {
        ((self.major as u32) << 16) | ((self.minor as u32) << 8) | (self.patch as u32)
    }

    /// Returns `true` when `QT_VERSION >= QT_VERSION_CHECK(6, 9, 0)`.
    pub const fn supports_widget_accessible_identifier(self) -> bool {
        self.to_qt_version_check() >= ACCESSIBLE_IDENTIFIER_MIN_QT.to_qt_version_check()
    }
}

impl Default for QtVersion {
    fn default() -> Self {
        ACCESSIBLE_IDENTIFIER_MIN_QT
    }
}

impl fmt::Display for QtVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Compile/runtime feature gate state mirroring:
/// `#if !defined(QT_NO_ACCESSIBILITY) && defined(QT_QUICK_PRIVATE)` -> `ACCESSIBLE_COMPAT_OK`,
/// plus `QT_VERSION` for widget compatibility.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AccessibleCompatConfig {
    pub accessibility_enabled: bool,
    pub quick_private_available: bool,
    pub qt_version: QtVersion,
}

impl AccessibleCompatConfig {
    /// Construct an explicit configuration.
    pub const fn new(
        accessibility_enabled: bool,
        quick_private_available: bool,
        qt_version: QtVersion,
    ) -> Self {
        Self {
            accessibility_enabled,
            quick_private_available,
            qt_version,
        }
    }

    /// Equivalent to `#ifdef ACCESSIBLE_COMPAT_OK`.
    pub const fn is_accessible_compat_ok(self) -> bool {
        self.accessibility_enabled && self.quick_private_available
    }
}

impl Default for AccessibleCompatConfig {
    fn default() -> Self {
        Self {
            accessibility_enabled: true,
            quick_private_available: true,
            qt_version: ACCESSIBLE_IDENTIFIER_MIN_QT,
        }
    }
}

/// Pure-Rust model of `QQuickAccessibleAttached` attached to a QML `QObject`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct QuickAccessibleAttached {
    id: String,
}

impl QuickAccessibleAttached {
    /// Create a new `QuickAccessibleAttached` with an empty identifier.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the accessible identifier (`QQuickAccessibleAttached::setId`).
    pub fn set_id(&mut self, id: impl Into<String>) {
        self.id = id.into();
    }

    /// Return the accessible identifier (`QQuickAccessibleAttached::id`).
    pub fn id(&self) -> &str {
        &self.id
    }
}

/// Pure-Rust model of a `QObject` parent capable of holding QML attached properties
/// (`qmlAttachedPropertiesObject<QQuickAccessibleAttached>(parent)`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct QmlObjectNode {
    name: String,
    quick_accessible: Option<QuickAccessibleAttached>,
}

impl QmlObjectNode {
    /// Create a new `QmlObjectNode` with an optional debug object name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            quick_accessible: None,
        }
    }

    /// Return the object name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Lazily create and return a mutable reference to the attached `QuickAccessibleAttached`,
    /// mirroring `qmlAttachedPropertiesObject<QQuickAccessibleAttached>(parent())`.
    pub fn qml_attached_quick_accessible_mut(&mut self) -> &mut QuickAccessibleAttached {
        self.quick_accessible
            .get_or_insert_with(QuickAccessibleAttached::new)
    }

    /// Return an immutable reference to the attached `QuickAccessibleAttached`, if attached.
    pub fn qml_attached_quick_accessible(&self) -> Option<&QuickAccessibleAttached> {
        self.quick_accessible.as_ref()
    }
}

/// Trait representing a widget (`QWidget*`) that can receive an accessible identifier.
pub trait AccessibleWidgetTarget {
    /// Set the widget's accessible identifier (`QWidget::setAccessibleIdentifier`).
    fn set_accessible_identifier(&mut self, id: &str);

    /// Read the widget's current accessible identifier, if set.
    fn accessible_identifier(&self) -> Option<&str>;
}

/// Pure-Rust model of a `QWidget` for `AccessibleCompatAttached::setId(QWidget*, const QString&)`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AccessibleWidget {
    accessible_identifier: Option<String>,
}

impl AccessibleWidget {
    /// Create a new widget without an accessible identifier.
    pub fn new() -> Self {
        Self::default()
    }
}

impl AccessibleWidgetTarget for AccessibleWidget {
    fn set_accessible_identifier(&mut self, id: &str) {
        self.accessible_identifier = Some(id.to_owned());
    }

    fn accessible_identifier(&self) -> Option<&str> {
        self.accessible_identifier.as_deref()
    }
}

type IdChangedCallback = Box<dyn FnMut(&str)>;

/// Pure-Rust port of `AccessibleCompatAttached` (`QObject` + `QML_ATTACHED`).
///
/// Mirrors:
/// - `AccessibleCompatAttached::AccessibleCompatAttached(QObject* parent)`
/// - `AccessibleCompatAttached::setId(const QString& id)`
/// - `AccessibleCompatAttached::getId()`
/// - `AccessibleCompatAttached::qmlAttachedProperties(QObject* parent)`
/// - `AccessibleCompatAttached::setId(QWidget* wd, const QString& id)`
pub struct AccessibleCompatAttached {
    parent: Option<Rc<RefCell<QmlObjectNode>>>,
    config: AccessibleCompatConfig,
    id_changed_count: u64,
    id_changed_listeners: Vec<IdChangedCallback>,
}

impl fmt::Debug for AccessibleCompatAttached {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccessibleCompatAttached")
            .field("has_parent", &self.parent.is_some())
            .field("config", &self.config)
            .field("id_changed_count", &self.id_changed_count)
            .field("listener_count", &self.id_changed_listeners.len())
            .finish()
    }
}

impl AccessibleCompatAttached {
    /// Construct an `AccessibleCompatAttached` bound to an optional `parent` `QmlObjectNode`
    /// using default compatibility configuration (`ACCESSIBLE_COMPAT_OK` enabled, Qt >= 6.9.0).
    pub fn new(parent: Option<Rc<RefCell<QmlObjectNode>>>) -> Self {
        Self::with_config(parent, AccessibleCompatConfig::default())
    }

    /// Construct an `AccessibleCompatAttached` with explicit feature/version flags.
    pub fn with_config(
        parent: Option<Rc<RefCell<QmlObjectNode>>>,
        config: AccessibleCompatConfig,
    ) -> Self {
        Self {
            parent,
            config,
            id_changed_count: 0,
            id_changed_listeners: Vec::new(),
        }
    }

    /// Factory method mirroring `AccessibleCompatAttached::qmlAttachedProperties(QObject* parent)`.
    pub fn qml_attached_properties(parent: Option<Rc<RefCell<QmlObjectNode>>>) -> Self {
        Self::new(parent)
    }

    /// Factory method with explicit `AccessibleCompatConfig`.
    pub fn qml_attached_properties_with_config(
        parent: Option<Rc<RefCell<QmlObjectNode>>>,
        config: AccessibleCompatConfig,
    ) -> Self {
        Self::with_config(parent, config)
    }

    /// Return the active configuration.
    pub const fn config(&self) -> AccessibleCompatConfig {
        self.config
    }

    /// Return how many times `IdChanged` has been emitted.
    pub const fn id_changed_count(&self) -> u64 {
        self.id_changed_count
    }

    /// Register a listener invoked whenever `IdChanged` is emitted.
    pub fn connect_id_changed<F>(&mut self, listener: F)
    where
        F: FnMut(&str) + 'static,
    {
        self.id_changed_listeners.push(Box::new(listener));
    }

    /// Port of `AccessibleCompatAttached::setId(const QString& id)`.
    ///
    /// When `ACCESSIBLE_COMPAT_OK` is enabled (`accessibility_enabled && quick_private_available`)
    /// and a parent object is attached, updates the parent's `QuickAccessibleAttached::id` and
    /// emits `IdChanged`. When `ACCESSIBLE_COMPAT_OK` is disabled, performs a no-op.
    pub fn set_id(&mut self, id: impl AsRef<str>) {
        if !self.config.is_accessible_compat_ok() {
            return;
        }
        let id_str = id.as_ref();
        if let Some(parent) = &self.parent {
            parent
                .borrow_mut()
                .qml_attached_quick_accessible_mut()
                .set_id(id_str);
            self.emit_id_changed(id_str);
        }
    }

    /// Checked variant of [`Self::set_id`] returning `VlcError::Unsupported` when
    /// `ACCESSIBLE_COMPAT_OK` is disabled or `VlcError::NoObj` when `parent` is absent.
    pub fn try_set_id(&mut self, id: impl AsRef<str>) -> VlcResult<()> {
        if !self.config.is_accessible_compat_ok() {
            return Err(VlcError::Unsupported(
                "QT_NO_ACCESSIBILITY or missing QT_QUICK_PRIVATE".to_owned(),
            ));
        }
        let Some(parent) = &self.parent else {
            return Err(VlcError::NoObj);
        };
        let id_str = id.as_ref();
        parent
            .borrow_mut()
            .qml_attached_quick_accessible_mut()
            .set_id(id_str);
        self.emit_id_changed(id_str);
        Ok(())
    }

    /// Port of `QString AccessibleCompatAttached::getId()`.
    ///
    /// Returns the attached `QuickAccessibleAttached::id` when `ACCESSIBLE_COMPAT_OK` is active
    /// and a parent is present, or an empty `String` otherwise.
    pub fn get_id(&self) -> String {
        if !self.config.is_accessible_compat_ok() {
            return String::new();
        }
        let Some(parent) = &self.parent else {
            return String::new();
        };
        let mut parent_ref = parent.borrow_mut();
        parent_ref
            .qml_attached_quick_accessible_mut()
            .id()
            .to_owned()
    }

    /// Checked variant of [`Self::get_id`].
    pub fn try_get_id(&self) -> VlcResult<String> {
        if !self.config.is_accessible_compat_ok() {
            return Err(VlcError::Unsupported(
                "QT_NO_ACCESSIBILITY or missing QT_QUICK_PRIVATE".to_owned(),
            ));
        }
        let Some(parent) = &self.parent else {
            return Err(VlcError::NoObj);
        };
        let mut parent_ref = parent.borrow_mut();
        Ok(parent_ref
            .qml_attached_quick_accessible_mut()
            .id()
            .to_owned())
    }

    /// Port of `AccessibleCompatAttached::setId(QWidget* wd, const QString& id)`
    /// for an explicit `QtVersion`.
    ///
    /// Sets the widget's accessible identifier only if `qt_version >= 6.9.0`.
    pub fn set_widget_id_for_qt(
        widget: &mut impl AccessibleWidgetTarget,
        id: &str,
        qt_version: QtVersion,
    ) {
        if qt_version.supports_widget_accessible_identifier() {
            widget.set_accessible_identifier(id);
        }
    }

    /// Convenience overload of [`Self::set_widget_id_for_qt`] using [`ACCESSIBLE_IDENTIFIER_MIN_QT`].
    pub fn set_widget_id(widget: &mut impl AccessibleWidgetTarget, id: &str) {
        Self::set_widget_id_for_qt(widget, id, ACCESSIBLE_IDENTIFIER_MIN_QT);
    }

    fn emit_id_changed(&mut self, id: &str) {
        self.id_changed_count = self.id_changed_count.saturating_add(1);
        for listener in &mut self.id_changed_listeners {
            listener(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn qt_version_gate_matches_qt_6_9_0() {
        assert_eq!(
            QtVersion::new(6, 9, 0).to_qt_version_check(),
            (6 << 16) | (9 << 8)
        );
        assert!(!QtVersion::new(6, 8, 9).supports_widget_accessible_identifier());
        assert!(QtVersion::new(6, 9, 0).supports_widget_accessible_identifier());
        assert!(QtVersion::new(6, 10, 1).supports_widget_accessible_identifier());
    }

    #[test]
    fn attached_set_and_get_id_shares_parent_and_emits_signal() {
        let parent = Rc::new(RefCell::new(QmlObjectNode::new("playButton")));
        let mut attached_a = AccessibleCompatAttached::qml_attached_properties(Some(parent.clone()));
        let attached_b = AccessibleCompatAttached::qml_attached_properties(Some(parent));

        let observed = Rc::new(RefCell::new(Vec::<String>::new()));
        let signal_hits = Rc::new(Cell::new(0u32));
        let observed_cb = observed.clone();
        let hits_cb = signal_hits.clone();
        attached_a.connect_id_changed(move |new_id| {
            observed_cb.borrow_mut().push(new_id.to_owned());
            hits_cb.set(hits_cb.get() + 1);
        });

        assert_eq!(attached_a.get_id(), "");
        attached_a.set_id("main.toolbar.play");
        assert_eq!(attached_a.get_id(), "main.toolbar.play");
        assert_eq!(attached_b.get_id(), "main.toolbar.play");
        assert_eq!(attached_a.id_changed_count(), 1);
        assert_eq!(signal_hits.get(), 1);
        assert_eq!(observed.borrow().as_slice(), &["main.toolbar.play"]);
    }

    #[test]
    fn disabled_compat_is_noop_and_returns_empty() {
        let parent = Rc::new(RefCell::new(QmlObjectNode::new("slider")));
        let disabled = AccessibleCompatConfig::new(false, true, QtVersion::new(6, 9, 0));
        let mut attached =
            AccessibleCompatAttached::qml_attached_properties_with_config(Some(parent), disabled);

        attached.set_id("volume.slider");
        assert_eq!(attached.get_id(), "");
        assert_eq!(attached.id_changed_count(), 0);
        assert!(matches!(
            attached.try_set_id("volume.slider"),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn widget_accessible_identifier_respects_qt_version() {
        let mut old_qt_widget = AccessibleWidget::new();
        AccessibleCompatAttached::set_widget_id_for_qt(
            &mut old_qt_widget,
            "legacy.widget",
            QtVersion::new(6, 8, 2),
        );
        assert_eq!(old_qt_widget.accessible_identifier(), None);

        let mut modern_qt_widget = AccessibleWidget::new();
        AccessibleCompatAttached::set_widget_id(&mut modern_qt_widget, "modern.widget");
        assert_eq!(
            modern_qt_widget.accessible_identifier(),
            Some("modern.widget")
        );
    }

    #[test]
    fn missing_parent_returns_no_obj_in_checked_api() {
        let mut detached = AccessibleCompatAttached::new(None);
        assert_eq!(detached.get_id(), "");
        detached.set_id("ignored");
        assert_eq!(detached.id_changed_count(), 0);
        assert_eq!(detached.try_set_id("x"), Err(VlcError::NoObj));
        assert_eq!(detached.try_get_id(), Err(VlcError::NoObj));
    }
}
