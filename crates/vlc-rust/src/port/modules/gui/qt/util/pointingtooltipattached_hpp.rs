//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/pointingtooltipattached.hpp`.
//!
//! Upstream copyright & license:
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Licensed under the GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option)
//! any later version (GPL-2.0-or-later).
//!
//! Models `PointingToolTipAttached`, a QML attached-property object that shares
//! a single tooltip `instance` across multiple parent items, binding `instance`
//! ownership to the attached item's `QQuickItem` parent when `visible` becomes
//! `true` and forwarding `pos`/`text`/`visible` updates only while bound.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, Weak};

use crate::prelude::*;

/// QML element name registered via `QML_NAMED_ELEMENT(PointingToolTipAttached)`.
pub const QML_ELEMENT_NAME: &str = "PointingToolTipAttached";

/// QML uncreatable diagnostic from `QML_UNCREATABLE(...)`.
pub const QML_UNCREATABLE_REASON: &str = "PointingToolTipAttached is meant to be used as attached.";

/// Whether the type exposes QML attached properties (`QML_HAS_ATTACHED_PROPERTIES`).
pub const QML_HAS_ATTACHED_PROPERTIES: bool = true;

/// 2D floating-point position mirroring `QPointF`.
#[derive(Debug, Copy, Clone, Default, PartialEq)]
pub struct PointF {
    pub x: f64,
    pub y: f64,
}

impl PointF {
    /// Creates a new `PointF` at `(x, y)`.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// Unique object identifier for a `QObject` / `QQuickItem` parent.
pub type ObjectId = u64;

/// Unique identifier for a `QQuickItem` instance (result of `qobject_cast<QQuickItem*>(parent)`).
pub type QuickItemId = u64;

/// Parent reference passed when creating an attached `PointingToolTipAttached`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub enum ParentObject {
    /// No parent (`nullptr`).
    #[default]
    None,
    /// Parent `QObject` that is not a `QQuickItem` (`qobject_cast<QQuickItem*>` returns `nullptr`).
    Object(ObjectId),
    /// Parent `QQuickItem` (`qobject_cast<QQuickItem*>` succeeds with this item ID).
    QuickItem(QuickItemId),
}

impl ParentObject {
    /// Equivalent of `qobject_cast<QQuickItem*>(parent())`.
    pub const fn as_quick_item(self) -> Option<QuickItemId> {
        match self {
            Self::QuickItem(id) => Some(id),
            Self::None | Self::Object(_) => None,
        }
    }
}

/// Dynamic property value transferred via `QQmlProperty` (`QVariant`).
#[derive(Debug, Clone, PartialEq)]
pub enum PropertyValue {
    Point(PointF),
    Bool(bool),
    String(String),
    QuickItem(Option<QuickItemId>),
}

#[derive(Debug, Clone, PartialEq)]
struct PropertyEntry {
    value: PropertyValue,
    writable: bool,
}

/// Target QML tooltip object referenced by `PointingToolTipAttached::m_instance`.
///
/// Mirrors a `QObject` exposing `pos`, `visible`, `text`, and `parent` QML properties.
#[derive(Debug, Clone, PartialEq)]
pub struct TooltipInstance {
    properties: HashMap<String, PropertyEntry>,
}

impl Default for TooltipInstance {
    fn default() -> Self {
        Self::new()
    }
}

impl TooltipInstance {
    /// Creates a tooltip instance with default `pos`, `visible`, `text`, and `parent` properties.
    pub fn new() -> Self {
        let mut properties = HashMap::with_capacity(4);
        properties.insert(
            "pos".to_owned(),
            PropertyEntry {
                value: PropertyValue::Point(PointF::default()),
                writable: true,
            },
        );
        properties.insert(
            "visible".to_owned(),
            PropertyEntry {
                value: PropertyValue::Bool(false),
                writable: true,
            },
        );
        properties.insert(
            "text".to_owned(),
            PropertyEntry {
                value: PropertyValue::String(String::new()),
                writable: true,
            },
        );
        properties.insert(
            "parent".to_owned(),
            PropertyEntry {
                value: PropertyValue::QuickItem(None),
                writable: true,
            },
        );
        Self { properties }
    }

    /// Configures whether a named property is writable (useful for testing property assertions).
    pub fn set_property_writable(&mut self, name: &str, writable: bool) -> bool {
        if let Some(entry) = self.properties.get_mut(name) {
            entry.writable = writable;
            true
        } else {
            false
        }
    }

    /// Removes a property from this instance (making `QQmlProperty::isValid()` false for it).
    pub fn remove_property(&mut self, name: &str) -> bool {
        self.properties.remove(name).is_some()
    }

    /// Reads the current value of a property by name.
    pub fn property(&self, name: &str) -> Option<&PropertyValue> {
        self.properties.get(name).map(|entry| &entry.value)
    }

    /// Returns the current `pos` property value.
    pub fn pos(&self) -> PointF {
        match self.property("pos") {
            Some(PropertyValue::Point(p)) => *p,
            _ => PointF::default(),
        }
    }

    /// Returns the current `visible` property value.
    pub fn visible(&self) -> bool {
        match self.property("visible") {
            Some(PropertyValue::Bool(v)) => *v,
            _ => false,
        }
    }

    /// Returns the current `text` property value.
    pub fn text(&self) -> &str {
        match self.property("text") {
            Some(PropertyValue::String(s)) => s.as_str(),
            _ => "",
        }
    }

    /// Returns the currently bound `parent` quick item ID, if any.
    pub fn parent_item(&self) -> Option<QuickItemId> {
        match self.property("parent") {
            Some(PropertyValue::QuickItem(id)) => *id,
            _ => None,
        }
    }
}

/// Cached handle to a named QML property on a `TooltipInstance`, mirroring `QQmlProperty`.
#[derive(Debug, Clone)]
pub struct QmlProperty {
    target: Weak<Mutex<TooltipInstance>>,
    name: String,
}

impl QmlProperty {
    /// Creates a property handle for `name` on `target`.
    pub fn new(target: Weak<Mutex<TooltipInstance>>, name: impl Into<String>) -> Self {
        Self {
            target,
            name: name.into(),
        }
    }

    /// Returns the property name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Mirrors `QQmlProperty::isValid()`.
    pub fn is_valid(&self) -> bool {
        let Some(strong) = self.target.upgrade() else {
            return false;
        };
        let Ok(guard) = strong.lock() else {
            return false;
        };
        guard.properties.contains_key(&self.name)
    }

    /// Mirrors `QQmlProperty::isWritable()`.
    pub fn is_writable(&self) -> bool {
        let Some(strong) = self.target.upgrade() else {
            return false;
        };
        let Ok(guard) = strong.lock() else {
            return false;
        };
        guard
            .properties
            .get(&self.name)
            .is_some_and(|entry| entry.writable)
    }

    /// Mirrors `QQmlProperty::read()`.
    pub fn read(&self) -> VlcResult<PropertyValue> {
        let strong = self.target.upgrade().ok_or(VlcError::NoObj)?;
        let guard = strong
            .lock()
            .map_err(|_| VlcError::Generic("tooltip instance lock poisoned".to_owned()))?;
        let entry = guard.properties.get(&self.name).ok_or(VlcError::NoVar)?;
        Ok(entry.value.clone())
    }

    /// Mirrors `QQmlProperty::write(value)`.
    pub fn write(&self, value: PropertyValue) -> VlcResult<()> {
        let strong = self.target.upgrade().ok_or(VlcError::NoObj)?;
        let mut guard = strong
            .lock()
            .map_err(|_| VlcError::Generic("tooltip instance lock poisoned".to_owned()))?;
        let entry = guard.properties.get_mut(&self.name).ok_or(VlcError::NoVar)?;
        if !entry.writable {
            return Err(VlcError::BadVar);
        }
        if std::mem::discriminant(&entry.value) != std::mem::discriminant(&value) {
            return Err(VlcError::BadVar);
        }
        entry.value = value;
        Ok(())
    }
}

/// Signals declared on `PointingToolTipAttached`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PointingToolTipSignal {
    InstanceChanged,
    ZChanged,
    PosChanged,
    VisibleChanged,
    TextChanged,
}

/// Shared weak slot mirroring `static inline QPointer<QObject> m_instance`.
///
/// Using an explicit `SharedInstanceSlot` allows sharing across attached objects in a
/// QML engine or isolating state in tests without cross-test interference.
#[derive(Debug, Clone, Default)]
pub struct SharedInstanceSlot {
    inner: Arc<Mutex<Weak<Mutex<TooltipInstance>>>>,
}

impl SharedInstanceSlot {
    /// Creates an empty shared instance slot.
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(Weak::new())),
        }
    }

    /// Returns a strong handle if an instance is currently set and alive.
    pub fn get(&self) -> VlcResult<Option<Arc<Mutex<TooltipInstance>>>> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("shared tooltip slot lock poisoned".to_owned()))?;
        Ok(guard.upgrade())
    }

    /// Stores a weak reference to `instance` (matching `QPointer<QObject>`).
    pub fn set(&self, instance: Option<&Arc<Mutex<TooltipInstance>>>) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("shared tooltip slot lock poisoned".to_owned()))?;
        *guard = instance.map(Arc::downgrade).unwrap_or_default();
        Ok(())
    }
}

fn global_instance_slot() -> &'static SharedInstanceSlot {
    static GLOBAL_INSTANCE: OnceLock<SharedInstanceSlot> = OnceLock::new();
    GLOBAL_INSTANCE.get_or_init(SharedInstanceSlot::new)
}

/// Pure-Rust counterpart of `PointingToolTipAttached`.
///
/// Tracks per-parent `pos`, `visible`, and `text` state together with lazily cached
/// `QmlProperty` handles targeting the shared `instance`.
#[derive(Debug)]
pub struct PointingToolTipAttached {
    shared_instance: SharedInstanceSlot,
    parent: ParentObject,
    pos: PointF,
    visible: bool,
    text: String,
    pos_property: Option<QmlProperty>,
    visible_property: Option<QmlProperty>,
    text_property: Option<QmlProperty>,
    parent_property: Mutex<Option<QmlProperty>>,
    emitted_signals: Vec<PointingToolTipSignal>,
}

impl PointingToolTipAttached {
    /// Creates an attached object bound to `parent` using the global static `m_instance` slot.
    ///
    /// Mirrors `PointingToolTipAttached::qmlAttachedProperties(QObject *parent)`.
    pub fn qml_attached_properties(parent: ParentObject) -> Self {
        Self::with_shared_slot(parent, global_instance_slot().clone())
    }

    /// Creates an attached object bound to `parent` using an explicit `SharedInstanceSlot`.
    pub fn with_shared_slot(parent: ParentObject, shared_instance: SharedInstanceSlot) -> Self {
        Self {
            shared_instance,
            parent,
            pos: PointF::default(),
            visible: false,
            text: String::new(),
            pos_property: None,
            visible_property: None,
            text_property: None,
            parent_property: Mutex::new(None),
            emitted_signals: Vec::new(),
        }
    }

    /// Returns the attached parent object.
    pub const fn parent(&self) -> ParentObject {
        self.parent
    }

    /// Returns the stored `pos` property.
    pub const fn pos(&self) -> PointF {
        self.pos
    }

    /// Returns the stored `visible` property.
    pub const fn visible(&self) -> bool {
        self.visible
    }

    /// Returns the stored `text` property.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Returns the currently live `instance`, if set and not dropped.
    pub fn instance(&self) -> VlcResult<Option<Arc<Mutex<TooltipInstance>>>> {
        self.shared_instance.get()
    }

    /// Returns the signals emitted so far on this attached instance.
    pub fn emitted_signals(&self) -> &[PointingToolTipSignal] {
        &self.emitted_signals
    }

    /// Clears the recorded emitted signals log.
    pub fn clear_signals(&mut self) {
        self.emitted_signals.clear();
    }

    /// Sets the shared `instance`, emits `instanceChanged`, resets cached `QQmlProperty`
    /// handles, and synchronizes `pos`, `text`, and `visible` if the new instance is live.
    pub fn set_instance(
        &mut self,
        instance: Option<&Arc<Mutex<TooltipInstance>>>,
    ) -> VlcResult<()> {
        self.shared_instance.set(instance)?;
        self.emit(PointingToolTipSignal::InstanceChanged);
        self.on_instance_changed()
    }

    /// Runs the `instanceChanged` slot logic: clears cached properties and re-applies
    /// stored `pos`, `text`, and `visible` when `m_instance` is non-null.
    pub fn on_instance_changed(&mut self) -> VlcResult<()> {
        self.pos_property = None;
        self.visible_property = None;
        self.text_property = None;
        {
            let mut parent_prop = self
                .parent_property
                .lock()
                .map_err(|_| VlcError::Generic("parent property cache lock poisoned".to_owned()))?;
            *parent_prop = None;
        }

        if self.shared_instance.get()?.is_some() {
            self.set_pos(self.pos)?;
            self.set_text(self.text.clone())?;
            self.set_visible(self.visible)?;
        }
        Ok(())
    }

    /// Sets `pos` (emitting `posChanged` if modified) and forwards it to `instance` if bound.
    pub fn set_pos(&mut self, point: PointF) -> VlcResult<()> {
        if self.pos != point {
            self.pos = point;
            self.emit(PointingToolTipSignal::PosChanged);
        }

        if self.instance_bound_to_parent()? {
            if self.pos_property.is_none() {
                let instance = self.require_instance()?;
                self.pos_property = Some(QmlProperty::new(Arc::downgrade(&instance), "pos"));
            }
            let prop = self.pos_property.as_ref().ok_or(VlcError::NoVar)?;
            if !prop.is_writable() {
                return Err(VlcError::BadVar);
            }
            prop.write(PropertyValue::Point(point))?;
        }
        Ok(())
    }

    /// Sets `text` (emitting `textChanged` if modified) and forwards it to `instance` if bound.
    pub fn set_text(&mut self, text: impl Into<String>) -> VlcResult<()> {
        let text = text.into();
        if self.text != text {
            self.text = text.clone();
            self.emit(PointingToolTipSignal::TextChanged);
        }

        if self.instance_bound_to_parent()? {
            if self.text_property.is_none() {
                let instance = self.require_instance()?;
                self.text_property = Some(QmlProperty::new(Arc::downgrade(&instance), "text"));
            }
            let prop = self.text_property.as_ref().ok_or(VlcError::NoVar)?;
            if !prop.is_writable() {
                return Err(VlcError::BadVar);
            }
            prop.write(PropertyValue::String(text))?;
        }
        Ok(())
    }

    /// Sets `visible` (emitting `visibleChanged` if modified).
    ///
    /// When `visible` is `true`, binds `instance`'s `parent` property to this attached object's
    /// `QQuickItem` parent, forwards `pos` and `text`, and sets `instance.visible = true`.
    /// When `visible` is `false`, hides `instance` only if `instance` is currently bound to
    /// this attached object's parent.
    pub fn set_visible(&mut self, visible: bool) -> VlcResult<()> {
        if self.visible != visible {
            self.visible = visible;
            self.emit(PointingToolTipSignal::VisibleChanged);
        }

        let instance = self.require_instance()?;
        if self.visible_property.is_none() {
            self.visible_property = Some(QmlProperty::new(Arc::downgrade(&instance), "visible"));
        }
        {
            let vis_prop = self.visible_property.as_ref().ok_or(VlcError::NoVar)?;
            if !vis_prop.is_writable() {
                return Err(VlcError::BadVar);
            }
        }

        if visible {
            {
                let mut parent_prop_guard = self.parent_property.lock().map_err(|_| {
                    VlcError::Generic("parent property cache lock poisoned".to_owned())
                })?;
                if parent_prop_guard.is_none() {
                    *parent_prop_guard =
                        Some(QmlProperty::new(Arc::downgrade(&instance), "parent"));
                }
                let parent_prop = parent_prop_guard.as_ref().ok_or(VlcError::NoVar)?;
                if !parent_prop.is_writable() {
                    return Err(VlcError::BadVar);
                }
                parent_prop.write(PropertyValue::QuickItem(self.parent.as_quick_item()))?;
            }

            self.set_pos(self.pos)?;
            let current_text = self.text.clone();
            self.set_text(current_text)?;

            let vis_prop = self.visible_property.as_ref().ok_or(VlcError::NoVar)?;
            vis_prop.write(PropertyValue::Bool(true))?;
        } else if self.instance_bound_to_parent()? {
            let vis_prop = self.visible_property.as_ref().ok_or(VlcError::NoVar)?;
            vis_prop.write(PropertyValue::Bool(false))?;
        }

        Ok(())
    }

    /// Mirrors `PointingToolTipAttached::instanceBoundToParent() const`.
    ///
    /// Returns `true` iff `m_instance`'s `"parent"` property equals `qobject_cast<QQuickItem*>(parent())`.
    pub fn instance_bound_to_parent(&self) -> VlcResult<bool> {
        let instance = self.require_instance()?;
        let mut parent_prop_guard = self
            .parent_property
            .lock()
            .map_err(|_| VlcError::Generic("parent property cache lock poisoned".to_owned()))?;
        if parent_prop_guard.is_none() {
            *parent_prop_guard = Some(QmlProperty::new(Arc::downgrade(&instance), "parent"));
        }
        let parent_prop = parent_prop_guard.as_ref().ok_or(VlcError::NoVar)?;
        if !parent_prop.is_valid() {
            return Err(VlcError::NoVar);
        }
        let current_parent = match parent_prop.read()? {
            PropertyValue::QuickItem(item) => item,
            _ => return Err(VlcError::BadVar),
        };
        Ok(current_parent == self.parent.as_quick_item())
    }

    fn require_instance(&self) -> VlcResult<Arc<Mutex<TooltipInstance>>> {
        self.shared_instance.get()?.ok_or(VlcError::NoObj)
    }

    fn emit(&mut self, signal: PointingToolTipSignal) {
        self.emitted_signals.push(signal);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_defaults_match_upstream_header() {
        assert_eq!(QML_ELEMENT_NAME, "PointingToolTipAttached");
        assert_eq!(
            QML_UNCREATABLE_REASON,
            "PointingToolTipAttached is meant to be used as attached."
        );
        assert!(QML_HAS_ATTACHED_PROPERTIES);

        let slot = SharedInstanceSlot::new();
        let attached = PointingToolTipAttached::with_shared_slot(ParentObject::QuickItem(7), slot);
        assert_eq!(attached.pos(), PointF::new(0.0, 0.0));
        assert!(!attached.visible());
        assert_eq!(attached.text(), "");
        assert_eq!(attached.parent(), ParentObject::QuickItem(7));
    }

    #[test]
    fn visibility_binds_parent_and_isolates_unrelated_items() {
        let slot = SharedInstanceSlot::new();
        let instance = Arc::new(Mutex::new(TooltipInstance::new()));

        let mut item_a =
            PointingToolTipAttached::with_shared_slot(ParentObject::QuickItem(101), slot.clone());
        let mut item_b =
            PointingToolTipAttached::with_shared_slot(ParentObject::QuickItem(202), slot);

        item_a.set_instance(Some(&instance)).unwrap();
        item_a.set_pos(PointF::new(12.5, 34.0)).unwrap();
        item_a.set_text("Play").unwrap();

        // Not bound yet, so shared instance must still hold defaults.
        {
            let guard = instance.lock().unwrap();
            assert!(!guard.visible());
            assert_eq!(guard.parent_item(), None);
            assert_eq!(guard.pos(), PointF::new(0.0, 0.0));
            assert_eq!(guard.text(), "");
        }

        // Showing item_a binds parent=101 and flushes pos & text.
        item_a.set_visible(true).unwrap();
        {
            let guard = instance.lock().unwrap();
            assert!(guard.visible());
            assert_eq!(guard.parent_item(), Some(101));
            assert_eq!(guard.pos(), PointF::new(12.5, 34.0));
            assert_eq!(guard.text(), "Play");
        }

        // Unbound item_b changing pos/text/visible(false) must not clobber item_a's tooltip.
        item_b.set_pos(PointF::new(99.0, 88.0)).unwrap();
        item_b.set_text("Pause").unwrap();
        item_b.set_visible(false).unwrap();
        {
            let guard = instance.lock().unwrap();
            assert!(guard.visible());
            assert_eq!(guard.parent_item(), Some(101));
            assert_eq!(guard.pos(), PointF::new(12.5, 34.0));
            assert_eq!(guard.text(), "Play");
        }

        // Showing item_b transfers ownership and pushes item_b's values.
        item_b.set_visible(true).unwrap();
        {
            let guard = instance.lock().unwrap();
            assert!(guard.visible());
            assert_eq!(guard.parent_item(), Some(202));
            assert_eq!(guard.pos(), PointF::new(99.0, 88.0));
            assert_eq!(guard.text(), "Pause");
        }

        // Hiding item_a now does not hide item_b's tooltip; hiding item_b does.
        item_a.set_visible(false).unwrap();
        assert!(instance.lock().unwrap().visible());
        item_b.set_visible(false).unwrap();
        assert!(!instance.lock().unwrap().visible());
    }

    #[test]
    fn instance_change_resets_cache_and_resyncs_bound_state() {
        let slot = SharedInstanceSlot::new();
        let old_instance = Arc::new(Mutex::new(TooltipInstance::new()));
        let new_instance = Arc::new(Mutex::new(TooltipInstance::new()));

        let mut attached =
            PointingToolTipAttached::with_shared_slot(ParentObject::QuickItem(55), slot);
        attached.set_instance(Some(&old_instance)).unwrap();
        attached.set_pos(PointF::new(5.0, 10.0)).unwrap();
        attached.set_text("Volume 80%").unwrap();
        attached.set_visible(true).unwrap();
        attached.clear_signals();

        // Switching to a new tooltip instance resets property caches and syncs state.
        attached.set_instance(Some(&new_instance)).unwrap();
        {
            let guard = new_instance.lock().unwrap();
            assert!(guard.visible());
            assert_eq!(guard.parent_item(), Some(55));
            assert_eq!(guard.pos(), PointF::new(5.0, 10.0));
            assert_eq!(guard.text(), "Volume 80%");
        }
        assert!(
            attached
                .emitted_signals()
                .contains(&PointingToolTipSignal::InstanceChanged)
        );

        // Non-change writes do not re-emit change signals.
        attached.clear_signals();
        attached.set_pos(PointF::new(5.0, 10.0)).unwrap();
        attached.set_text("Volume 80%").unwrap();
        attached.set_visible(true).unwrap();
        assert!(attached.emitted_signals().is_empty());
    }

    #[test]
    fn missing_or_non_writable_instance_reports_errors_after_local_update() {
        let slot = SharedInstanceSlot::new();
        let mut attached =
            PointingToolTipAttached::with_shared_slot(ParentObject::Object(9), slot);

        // With no instance set, local state updates & signals emit before NoObj is returned.
        assert_eq!(
            attached.set_pos(PointF::new(3.0, 4.0)),
            Err(VlcError::NoObj)
        );
        assert_eq!(attached.pos(), PointF::new(3.0, 4.0));
        assert_eq!(
            attached.emitted_signals(),
            &[PointingToolTipSignal::PosChanged]
        );

        // Dropping the strong instance invalidates QPointer-style weak reference.
        let temp_instance = Arc::new(Mutex::new(TooltipInstance::new()));
        attached.set_instance(Some(&temp_instance)).unwrap();
        drop(temp_instance);
        assert!(attached.instance().unwrap().is_none());
        assert_eq!(attached.set_visible(true), Err(VlcError::NoObj));

        // Non-writable property fails cleanly with BadVar once bound on set_visible(true).
        let locked_instance = Arc::new(Mutex::new(TooltipInstance::new()));
        locked_instance
            .lock()
            .unwrap()
            .set_property_writable("pos", false);
        let mut attached_locked = PointingToolTipAttached::with_shared_slot(
            ParentObject::QuickItem(1),
            SharedInstanceSlot::new(),
        );
        attached_locked
            .set_instance(Some(&locked_instance))
            .unwrap();
        assert_eq!(attached_locked.set_visible(true), Err(VlcError::BadVar));
    }
}
