//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/widgets/native/navigation_attached.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/qt/widgets/native/navigation_attached.cpp`
//!   (and companion declarations in `navigation_attached.hpp`)
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing)
//!
//! Implements QML attached keyboard-navigation properties (`NavigationAttached`),
//! generic directional focus traversal with JS action overrides and parent
//! fallback, and default key press/release event dispatching via `KeyHelper`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

use crate::prelude::*;

/// Qt focus reason constants (`Qt::FocusReason`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum QtFocusReason {
    MouseFocusReason = 0,
    TabFocusReason = 1,
    BacktabFocusReason = 2,
    ActiveWindowFocusReason = 3,
    PopupFocusReason = 4,
    ShortcutFocusReason = 5,
    MenuBarFocusReason = 6,
    OtherFocusReason = 7,
    #[default]
    NoFocusReason = 8,
}

/// Qt event type discriminant mirrored for `QKeyEvent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QEventType {
    #[default]
    None,
    KeyPress,
    KeyRelease,
}

/// Bitmask of `Qt::KeyboardModifiers` values.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QtKeyboardModifiers(pub u32);

impl QtKeyboardModifiers {
    pub const NO_MODIFIER: Self = Self(0x0000_0000);
    pub const SHIFT_MODIFIER: Self = Self(0x0200_0000);
    pub const CONTROL_MODIFIER: Self = Self(0x0400_0000);
    pub const ALT_MODIFIER: Self = Self(0x0800_0000);
    pub const META_MODIFIER: Self = Self(0x1000_0000);
    pub const KEYPAD_MODIFIER: Self = Self(0x2000_0000);

    pub const fn from_bits(bits: i32) -> Self {
        Self(bits as u32)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// Subset of `Qt::Key` constants referenced by `KeyHelper`.
pub mod qt_key {
    pub const KEY_ESCAPE: i32 = 0x0100_0000;
    pub const KEY_BACKSPACE: i32 = 0x0100_0003;
    pub const KEY_RETURN: i32 = 0x0100_0004;
    pub const KEY_ENTER: i32 = 0x0100_0005;
    pub const KEY_LEFT: i32 = 0x0100_0012;
    pub const KEY_UP: i32 = 0x0100_0013;
    pub const KEY_RIGHT: i32 = 0x0100_0014;
    pub const KEY_DOWN: i32 = 0x0100_0015;
    pub const KEY_PAGE_UP: i32 = 0x0100_0016;
    pub const KEY_PAGE_DOWN: i32 = 0x0100_0017;
    pub const KEY_BACK: i32 = 0x0100_0061;
    pub const KEY_CANCEL: i32 = 0x0101_0001;
}

/// Subset of `QKeySequence::StandardKey` used by `KeyHelper` navigation matching.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum StandardKey {
    MoveToPreviousChar,
    MoveToNextChar,
    MoveToPreviousLine,
    MoveToNextLine,
    Back,
    Cancel,
}

/// Minimal pure-Rust representation of Qt's `QKeyEvent`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QKeyEvent {
    pub event_type: QEventType,
    pub key: i32,
    pub modifiers: QtKeyboardModifiers,
    pub text: String,
    pub is_auto_repeat: bool,
    pub count: u16,
}

impl QKeyEvent {
    /// Constructs a `QKeyEvent` matching Qt's `QKeyEvent(Type, key, modifiers, text, autorep, count)`.
    pub fn new(
        event_type: QEventType,
        key: i32,
        modifiers: QtKeyboardModifiers,
        text: impl Into<String>,
        is_auto_repeat: bool,
        count: u16,
    ) -> Self {
        Self {
            event_type,
            key,
            modifiers,
            text: text.into(),
            is_auto_repeat,
            count,
        }
    }

    pub const fn key(&self) -> i32 {
        self.key
    }

    pub const fn modifiers(&self) -> QtKeyboardModifiers {
        self.modifiers
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub const fn is_auto_repeat(&self) -> bool {
        self.is_auto_repeat
    }

    pub const fn count(&self) -> u16 {
        self.count
    }

    /// Evaluates standard `QKeySequence` bindings used by navigation keys.
    pub const fn matches(&self, key_seq: StandardKey) -> bool {
        let no_mod = self.modifiers.bits() == QtKeyboardModifiers::NO_MODIFIER.bits();
        match key_seq {
            StandardKey::MoveToPreviousChar => self.key == qt_key::KEY_LEFT && no_mod,
            StandardKey::MoveToNextChar => self.key == qt_key::KEY_RIGHT && no_mod,
            StandardKey::MoveToPreviousLine => self.key == qt_key::KEY_UP && no_mod,
            StandardKey::MoveToNextLine => self.key == qt_key::KEY_DOWN && no_mod,
            StandardKey::Back => {
                (self.key == qt_key::KEY_BACK && no_mod)
                    || (self.key == qt_key::KEY_LEFT
                        && self.modifiers.bits() == QtKeyboardModifiers::ALT_MODIFIER.bits())
            }
            StandardKey::Cancel => self.key == qt_key::KEY_ESCAPE && no_mod,
        }
    }
}

/// Static key-matching helpers from `KeyHelper` (`util/keyhelper.hpp`).
pub struct KeyHelper;

impl KeyHelper {
    pub const fn match_left(event: &QKeyEvent) -> bool {
        event.key() == qt_key::KEY_LEFT || event.matches(StandardKey::MoveToPreviousChar)
    }

    pub const fn match_right(event: &QKeyEvent) -> bool {
        event.key() == qt_key::KEY_RIGHT || event.matches(StandardKey::MoveToNextChar)
    }

    pub const fn match_up(event: &QKeyEvent) -> bool {
        event.key() == qt_key::KEY_UP || event.matches(StandardKey::MoveToPreviousLine)
    }

    pub const fn match_down(event: &QKeyEvent) -> bool {
        event.key() == qt_key::KEY_DOWN || event.matches(StandardKey::MoveToNextLine)
    }

    pub const fn match_cancel(event: &QKeyEvent) -> bool {
        event.key() == qt_key::KEY_BACKSPACE
            || event.key() == qt_key::KEY_BACK
            || event.key() == qt_key::KEY_CANCEL
            || event.matches(StandardKey::Back)
            || event.matches(StandardKey::Cancel)
    }
}

/// Dynamic property bag mimicking `QObject::property(...)` / `setProperty(...)`
/// for QML `KeyEvent` objects passed into `NavigationAttached`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct QmlObject {
    properties: HashMap<String, VlcValue>,
}

impl QmlObject {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_property(&mut self, name: impl Into<String>, value: VlcValue) {
        self.properties.insert(name.into(), value);
    }

    pub fn property(&self, name: &str) -> Option<&VlcValue> {
        self.properties.get(name)
    }

    pub fn prop_to_int(&self, name: &str) -> i32 {
        match self.properties.get(name) {
            Some(VlcValue::Int(v)) => *v as i32,
            Some(VlcValue::Bool(b)) => i32::from(*b),
            Some(VlcValue::Float(f)) => *f as i32,
            Some(VlcValue::String(s)) => s.trim().parse::<i32>().unwrap_or(0),
            _ => 0,
        }
    }

    pub fn prop_to_bool(&self, name: &str) -> bool {
        match self.properties.get(name) {
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(v)) => *v != 0,
            Some(VlcValue::Float(f)) => *f != 0.0,
            Some(VlcValue::String(s)) => {
                !s.is_empty() && s != "0" && !s.eq_ignore_ascii_case("false")
            }
            _ => false,
        }
    }

    pub fn prop_to_string(&self, name: &str) -> String {
        match self.properties.get(name) {
            Some(VlcValue::String(s)) => s.clone(),
            Some(VlcValue::Int(v)) => v.to_string(),
            Some(VlcValue::Float(f)) => f.to_string(),
            Some(VlcValue::Bool(b)) => b.to_string(),
            _ => String::new(),
        }
    }
}

/// JavaScript value returned from `QJSValue::call()`.
#[derive(Debug, Clone, PartialEq)]
pub enum JsValue {
    Undefined,
    Null,
    Bool(bool),
    Int(i64),
    Number(f64),
    String(String),
}

impl JsValue {
    pub const fn is_undefined(&self) -> bool {
        matches!(self, Self::Undefined)
    }

    pub const fn is_bool(&self) -> bool {
        matches!(self, Self::Bool(_))
    }

    pub fn to_bool(&self) -> bool {
        match self {
            Self::Undefined | Self::Null => false,
            Self::Bool(b) => *b,
            Self::Int(v) => *v != 0,
            Self::Number(v) => *v != 0.0 && !v.is_nan(),
            Self::String(s) => !s.is_empty(),
        }
    }
}

/// Representation of `QJSValue` for attached navigation action callbacks.
#[derive(Clone, Default)]
pub enum QJsValue {
    #[default]
    UndefinedValue,
    Value(JsValue),
    Callable(Rc<dyn Fn() -> JsValue>),
}

impl QJsValue {
    /// Creates a callable `QJsValue` wrapping a Rust closure.
    pub fn callable<F>(func: F) -> Self
    where
        F: Fn() -> JsValue + 'static,
    {
        Self::Callable(Rc::new(func))
    }

    pub fn is_callable(&self) -> bool {
        matches!(self, Self::Callable(_))
    }

    pub fn call(&self) -> JsValue {
        match self {
            Self::Callable(func) => func(),
            Self::Value(v) => v.clone(),
            Self::UndefinedValue => JsValue::Undefined,
        }
    }
}

impl fmt::Debug for QJsValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UndefinedValue => f.write_str("QJsValue::UndefinedValue"),
            Self::Value(v) => f.debug_tuple("QJsValue::Value").field(v).finish(),
            Self::Callable(_) => f.write_str("QJsValue::Callable(<fn>)"),
        }
    }
}

pub type QuickItemRef = Rc<RefCell<QuickItem>>;
pub type NavigationAttachedRef = Rc<RefCell<NavigationAttached>>;

/// Minimal pure-Rust representation of `QQuickItem` needed by `NavigationAttached`.
#[derive(Debug, Clone)]
pub struct QuickItem {
    name: String,
    visible: bool,
    enabled: bool,
    active_focus: bool,
    focus_reason: Option<QtFocusReason>,
    properties: HashMap<String, VlcValue>,
    attached_navigation: Option<NavigationAttachedRef>,
}

impl Default for QuickItem {
    fn default() -> Self {
        Self {
            name: String::new(),
            visible: true,
            enabled: true,
            active_focus: false,
            focus_reason: None,
            properties: HashMap::new(),
            attached_navigation: None,
        }
    }
}

impl QuickItem {
    pub fn new(name: impl Into<String>) -> QuickItemRef {
        Rc::new(RefCell::new(Self {
            name: name.into(),
            ..Self::default()
        }))
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub const fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub const fn has_active_focus(&self) -> bool {
        self.active_focus
    }

    pub const fn focus_reason(&self) -> Option<QtFocusReason> {
        self.focus_reason
    }

    /// Mirrors `QQuickItem::forceActiveFocus(Qt::FocusReason reason)`.
    pub fn force_active_focus(&mut self, reason: QtFocusReason) {
        self.active_focus = true;
        self.focus_reason = Some(reason);
    }

    pub fn set_property(&mut self, name: impl Into<String>, value: VlcValue) {
        self.properties.insert(name.into(), value);
    }

    pub fn property(&self, name: &str) -> Option<&VlcValue> {
        self.properties.get(name)
    }

    pub fn attached_navigation(&self) -> Option<NavigationAttachedRef> {
        self.attached_navigation.clone()
    }

    pub fn set_attached_navigation(&mut self, nav: NavigationAttachedRef) {
        self.attached_navigation = Some(nav);
    }
}

/// Signals declared on `NavigationAttached` in `navigation_attached.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum NavigationSignal {
    NavigableChanged,
    ParentItemChanged,
    UpItemChanged,
    UpActionChanged,
    DownItemChanged,
    DownActionChanged,
    LeftItemChanged,
    LeftActionChanged,
    RightItemChanged,
    RightActionChanged,
    CancelItemChanged,
    CancelActionChanged,
}

/// Traversal directions corresponding to the five `defaultNavigation*` slots.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
enum NavigationDirection {
    Up,
    Down,
    Left,
    Right,
    Cancel,
}

/// Port of `NavigationAttached` (`modules/gui/qt/widgets/native/navigation_attached.hpp/.cpp`).
#[derive(Clone)]
pub struct NavigationAttached {
    navigable: bool,
    parent_item: Option<QuickItemRef>,
    up_item: Option<QuickItemRef>,
    up_action: QJsValue,
    down_item: Option<QuickItemRef>,
    down_action: QJsValue,
    left_item: Option<QuickItemRef>,
    left_action: QJsValue,
    right_item: Option<QuickItemRef>,
    right_action: QJsValue,
    cancel_item: Option<QuickItemRef>,
    cancel_action: QJsValue,
    emitted_signals: Vec<NavigationSignal>,
    signal_listeners: Vec<Rc<dyn Fn(NavigationSignal)>>,
}

impl Default for NavigationAttached {
    fn default() -> Self {
        Self::new(None)
    }
}

impl fmt::Debug for NavigationAttached {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NavigationAttached")
            .field("navigable", &self.navigable)
            .field("has_parent_item", &self.parent_item.is_some())
            .field("has_up_item", &self.up_item.is_some())
            .field("up_action", &self.up_action)
            .field("has_down_item", &self.down_item.is_some())
            .field("down_action", &self.down_action)
            .field("has_left_item", &self.left_item.is_some())
            .field("left_action", &self.left_action)
            .field("has_right_item", &self.right_item.is_some())
            .field("right_action", &self.right_action)
            .field("has_cancel_item", &self.cancel_item.is_some())
            .field("cancel_action", &self.cancel_action)
            .field("emitted_signals", &self.emitted_signals)
            .finish()
    }
}

impl NavigationAttached {
    /// Port of `NavigationAttached::NavigationAttached(QObject *parent)`.
    pub fn new(parent: Option<QuickItemRef>) -> Self {
        let _ = parent;
        Self {
            navigable: true,
            parent_item: None,
            up_item: None,
            up_action: QJsValue::UndefinedValue,
            down_item: None,
            down_action: QJsValue::UndefinedValue,
            left_item: None,
            left_action: QJsValue::UndefinedValue,
            right_item: None,
            right_action: QJsValue::UndefinedValue,
            cancel_item: None,
            cancel_action: QJsValue::UndefinedValue,
            emitted_signals: Vec::new(),
            signal_listeners: Vec::new(),
        }
    }

    /// Port of `NavigationAttached::qmlAttachedProperties(QObject *parent)`.
    pub fn qml_attached_properties(parent: Option<QuickItemRef>) -> NavigationAttachedRef {
        let attached = Rc::new(RefCell::new(Self::new(parent.clone())));
        if let Some(item) = parent {
            item.borrow_mut().set_attached_navigation(attached.clone());
        }
        attached
    }

    /// Attaches a `NavigationAttached` instance to `item` (or returns the existing one).
    pub fn attach_to(item: &QuickItemRef) -> NavigationAttachedRef {
        if let Some(existing) = item.borrow().attached_navigation() {
            return existing;
        }
        Self::qml_attached_properties(Some(item.clone()))
    }

    fn emit_signal(&mut self, sig: NavigationSignal) {
        self.emitted_signals.push(sig);
        for listener in &self.signal_listeners {
            listener(sig);
        }
    }

    pub fn emitted_signals(&self) -> &[NavigationSignal] {
        &self.emitted_signals
    }

    pub fn clear_emitted_signals(&mut self) {
        self.emitted_signals.clear();
    }

    pub fn connect_signal<F>(&mut self, listener: F)
    where
        F: Fn(NavigationSignal) + 'static,
    {
        self.signal_listeners.push(Rc::new(listener));
    }

    pub const fn get_navigable(&self) -> bool {
        self.navigable
    }

    pub fn set_navigable(&mut self, val: bool) {
        self.navigable = val;
        self.emit_signal(NavigationSignal::NavigableChanged);
    }

    pub fn get_parent_item(&self) -> Option<QuickItemRef> {
        self.parent_item.clone()
    }

    pub fn set_parent_item(&mut self, val: Option<QuickItemRef>) {
        self.parent_item = val;
        self.emit_signal(NavigationSignal::ParentItemChanged);
    }

    pub fn get_up_item(&self) -> Option<QuickItemRef> {
        self.up_item.clone()
    }

    pub fn set_up_item(&mut self, val: Option<QuickItemRef>) {
        self.up_item = val;
        self.emit_signal(NavigationSignal::UpItemChanged);
    }

    pub fn get_up_action(&self) -> &QJsValue {
        &self.up_action
    }

    pub fn set_up_action(&mut self, val: QJsValue) {
        self.up_action = val;
        self.emit_signal(NavigationSignal::UpActionChanged);
    }

    pub fn get_down_item(&self) -> Option<QuickItemRef> {
        self.down_item.clone()
    }

    pub fn set_down_item(&mut self, val: Option<QuickItemRef>) {
        self.down_item = val;
        self.emit_signal(NavigationSignal::DownItemChanged);
    }

    pub fn get_down_action(&self) -> &QJsValue {
        &self.down_action
    }

    pub fn set_down_action(&mut self, val: QJsValue) {
        self.down_action = val;
        self.emit_signal(NavigationSignal::DownActionChanged);
    }

    pub fn get_left_item(&self) -> Option<QuickItemRef> {
        self.left_item.clone()
    }

    pub fn set_left_item(&mut self, val: Option<QuickItemRef>) {
        self.left_item = val;
        self.emit_signal(NavigationSignal::LeftItemChanged);
    }

    pub fn get_left_action(&self) -> &QJsValue {
        &self.left_action
    }

    pub fn set_left_action(&mut self, val: QJsValue) {
        self.left_action = val;
        self.emit_signal(NavigationSignal::LeftActionChanged);
    }

    pub fn get_right_item(&self) -> Option<QuickItemRef> {
        self.right_item.clone()
    }

    pub fn set_right_item(&mut self, val: Option<QuickItemRef>) {
        self.right_item = val;
        self.emit_signal(NavigationSignal::RightItemChanged);
    }

    pub fn get_right_action(&self) -> &QJsValue {
        &self.right_action
    }

    pub fn set_right_action(&mut self, val: QJsValue) {
        self.right_action = val;
        self.emit_signal(NavigationSignal::RightActionChanged);
    }

    pub fn get_cancel_item(&self) -> Option<QuickItemRef> {
        self.cancel_item.clone()
    }

    pub fn set_cancel_item(&mut self, val: Option<QuickItemRef>) {
        self.cancel_item = val;
        self.emit_signal(NavigationSignal::CancelItemChanged);
    }

    pub fn get_cancel_action(&self) -> &QJsValue {
        &self.cancel_action
    }

    pub fn set_cancel_action(&mut self, val: QJsValue) {
        self.cancel_action = val;
        self.emit_signal(NavigationSignal::CancelActionChanged);
    }

    /// Port of `NavigationAttached::defaultNavigationGeneric(...)`.
    fn default_navigation_generic(&mut self, dir: NavigationDirection) -> bool {
        let (js_callback, direction_item, reason) = match dir {
            NavigationDirection::Up => (
                self.up_action.clone(),
                self.up_item.clone(),
                QtFocusReason::BacktabFocusReason,
            ),
            NavigationDirection::Down => (
                self.down_action.clone(),
                self.down_item.clone(),
                QtFocusReason::TabFocusReason,
            ),
            NavigationDirection::Left => (
                self.left_action.clone(),
                self.left_item.clone(),
                QtFocusReason::BacktabFocusReason,
            ),
            NavigationDirection::Right => (
                self.right_action.clone(),
                self.right_item.clone(),
                QtFocusReason::TabFocusReason,
            ),
            NavigationDirection::Cancel => (
                self.cancel_action.clone(),
                self.cancel_item.clone(),
                QtFocusReason::BacktabFocusReason,
            ),
        };

        if js_callback.is_callable() {
            let ret = js_callback.call();
            // if the function returns nothing or true, the action has been handled, stop the traversal
            // if the function returns a false explicitly, continue traversal
            if !ret.is_bool() || ret.to_bool() {
                return true;
            }
        }

        if let Some(direction_item) = direction_item {
            let (is_visible, is_enabled, next_item) = {
                let item = direction_item.borrow();
                (
                    item.is_visible(),
                    item.is_enabled(),
                    item.attached_navigation(),
                )
            };
            let next_navigable = next_item
                .as_ref()
                .is_none_or(|nav| nav.borrow().get_navigable());

            if is_visible && is_enabled && next_navigable {
                let mut item = direction_item.borrow_mut();
                item.force_active_focus(reason);
                // Control's focus reason sometimes is not adjusted with `forceActiveFocus()`, Qt bug?
                item.set_property("focusReason", VlcValue::Int(reason as i64));
                return true;
            } else if let Some(next_item) = next_item {
                return next_item.borrow_mut().default_navigation_generic(dir);
            }
        } else if let Some(parent_item) = self.parent_item.clone() {
            let parent_nav = parent_item.borrow().attached_navigation();
            if let Some(parent_nav) = parent_nav {
                return parent_nav.borrow_mut().default_navigation_generic(dir);
            }
        }

        false
    }

    /// Port of `NavigationAttached::defaultNavigationUp()`.
    pub fn default_navigation_up(&mut self) -> bool {
        self.default_navigation_generic(NavigationDirection::Up)
    }

    /// Port of `NavigationAttached::defaultNavigationDown()`.
    pub fn default_navigation_down(&mut self) -> bool {
        self.default_navigation_generic(NavigationDirection::Down)
    }

    /// Port of `NavigationAttached::defaultNavigationLeft()`.
    pub fn default_navigation_left(&mut self) -> bool {
        self.default_navigation_generic(NavigationDirection::Left)
    }

    /// Port of `NavigationAttached::defaultNavigationRight()`.
    pub fn default_navigation_right(&mut self) -> bool {
        self.default_navigation_generic(NavigationDirection::Right)
    }

    /// Port of `NavigationAttached::defaultNavigationCancel()`.
    pub fn default_navigation_cancel(&mut self) -> bool {
        self.default_navigation_generic(NavigationDirection::Cancel)
    }

    /// Port of `NavigationAttached::defaultKeyAction(QObject* event)`.
    pub fn default_key_action(&mut self, event: &mut QmlObject) {
        let accepted = event.prop_to_bool("accepted");
        if accepted {
            return;
        }

        let fake_event = QKeyEvent::new(
            QEventType::KeyPress,
            event.prop_to_int("key"),
            QtKeyboardModifiers::from_bits(event.prop_to_int("modifiers")),
            event.prop_to_string("text"),
            event.prop_to_bool("isAutoRepeat"),
            event.prop_to_int("count") as u16,
        );

        if KeyHelper::match_down(&fake_event) {
            let handled = self.default_navigation_down();
            event.set_property("accepted", VlcValue::Bool(handled));
        } else if KeyHelper::match_up(&fake_event) {
            let handled = self.default_navigation_up();
            event.set_property("accepted", VlcValue::Bool(handled));
        } else if KeyHelper::match_right(&fake_event) {
            let handled = self.default_navigation_right();
            event.set_property("accepted", VlcValue::Bool(handled));
        } else if KeyHelper::match_left(&fake_event) {
            let handled = self.default_navigation_left();
            event.set_property("accepted", VlcValue::Bool(handled));
        } else if KeyHelper::match_cancel(&fake_event) {
            let handled = self.default_navigation_cancel();
            event.set_property("accepted", VlcValue::Bool(handled));
        }
    }

    /// Port of `NavigationAttached::defaultKeyReleaseAction(QObject* event)`.
    pub fn default_key_release_action(&self, event: &mut QmlObject) {
        let accepted = event.prop_to_bool("accepted");
        if accepted {
            return;
        }

        let fake_event = QKeyEvent::new(
            QEventType::KeyRelease,
            event.prop_to_int("key"),
            QtKeyboardModifiers::from_bits(event.prop_to_int("modifiers")),
            event.prop_to_string("text"),
            event.prop_to_bool("isAutoRepeat"),
            event.prop_to_int("count") as u16,
        );

        if KeyHelper::match_left(&fake_event)
            || KeyHelper::match_right(&fake_event)
            || KeyHelper::match_up(&fake_event)
            || KeyHelper::match_down(&fake_event)
        {
            event.set_property("accepted", VlcValue::Bool(true));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn make_key_event_obj(key: i32, modifiers: QtKeyboardModifiers, accepted: bool) -> QmlObject {
        let mut obj = QmlObject::new();
        obj.set_property("accepted", VlcValue::Bool(accepted));
        obj.set_property("key", VlcValue::Int(key as i64));
        obj.set_property("modifiers", VlcValue::Int(modifiers.bits() as i32 as i64));
        obj.set_property("text", VlcValue::String(String::new()));
        obj.set_property("isAutoRepeat", VlcValue::Bool(false));
        obj.set_property("count", VlcValue::Int(1));
        obj
    }

    #[test]
    fn js_action_handling_stops_on_non_bool_or_true_and_continues_on_false() {
        let target = QuickItem::new("target");
        let calls = Rc::new(Cell::new(0));
        let mut nav = NavigationAttached::new(None);
        nav.set_up_item(Some(target.clone()));

        // Returning undefined (non-bool) stops traversal without focusing target.
        let calls_ref = calls.clone();
        nav.set_up_action(QJsValue::callable(move || {
            calls_ref.set(calls_ref.get() + 1);
            JsValue::Undefined
        }));
        assert!(nav.default_navigation_up());
        assert_eq!(calls.get(), 1);
        assert!(!target.borrow().has_active_focus());

        // Returning explicit false continues traversal to up_item with BacktabFocusReason.
        let calls_ref = calls.clone();
        nav.set_up_action(QJsValue::callable(move || {
            calls_ref.set(calls_ref.get() + 1);
            JsValue::Bool(false)
        }));
        assert!(nav.default_navigation_up());
        assert_eq!(calls.get(), 2);
        assert!(target.borrow().has_active_focus());
        assert_eq!(
            target.borrow().focus_reason(),
            Some(QtFocusReason::BacktabFocusReason)
        );
        assert_eq!(
            target.borrow().property("focusReason"),
            Some(&VlcValue::Int(QtFocusReason::BacktabFocusReason as i64))
        );
    }

    #[test]
    fn skips_non_navigable_or_disabled_items_and_falls_back_to_parent() {
        let root_target = QuickItem::new("root_target");
        let parent_item = QuickItem::new("parent");
        let parent_nav = NavigationAttached::attach_to(&parent_item);
        parent_nav.borrow_mut().set_right_item(Some(root_target.clone()));

        let disabled_mid = QuickItem::new("disabled_mid");
        disabled_mid.borrow_mut().set_enabled(false);
        let mid_nav = NavigationAttached::attach_to(&disabled_mid);
        mid_nav.borrow_mut().set_parent_item(Some(parent_item.clone()));

        let hidden_non_nav = QuickItem::new("hidden_or_non_nav");
        let hidden_nav = NavigationAttached::attach_to(&hidden_non_nav);
        hidden_nav.borrow_mut().set_navigable(false);
        hidden_nav.borrow_mut().set_right_item(Some(disabled_mid));

        let mut origin = NavigationAttached::new(None);
        origin.set_right_item(Some(hidden_non_nav));

        assert!(origin.default_navigation_right());
        assert!(root_target.borrow().has_active_focus());
        assert_eq!(
            root_target.borrow().focus_reason(),
            Some(QtFocusReason::TabFocusReason)
        );
    }

    #[test]
    fn key_press_and_release_actions_respect_accepted_and_direction_keys() {
        let down_target = QuickItem::new("down_target");
        let cancel_target = QuickItem::new("cancel_target");

        let mut nav = NavigationAttached::new(None);
        nav.set_down_item(Some(down_target.clone()));
        nav.set_cancel_item(Some(cancel_target.clone()));

        // Already-accepted events must be ignored.
        let mut already_accepted = make_key_event_obj(
            qt_key::KEY_DOWN,
            QtKeyboardModifiers::NO_MODIFIER,
            true,
        );
        nav.default_key_action(&mut already_accepted);
        assert!(!down_target.borrow().has_active_focus());

        // Unhandled Down key press focuses down_target and marks accepted=true.
        let mut down_press = make_key_event_obj(
            qt_key::KEY_DOWN,
            QtKeyboardModifiers::NO_MODIFIER,
            false,
        );
        nav.default_key_action(&mut down_press);
        assert!(down_target.borrow().has_active_focus());
        assert_eq!(down_press.property("accepted"), Some(&VlcValue::Bool(true)));

        // Unconfigured Up key press sets accepted=false.
        let mut up_press = make_key_event_obj(
            qt_key::KEY_UP,
            QtKeyboardModifiers::NO_MODIFIER,
            false,
        );
        nav.default_key_action(&mut up_press);
        assert_eq!(up_press.property("accepted"), Some(&VlcValue::Bool(false)));

        // Key release accepts directional keys, but leaves Cancel untouched.
        let mut left_release = make_key_event_obj(
            qt_key::KEY_LEFT,
            QtKeyboardModifiers::NO_MODIFIER,
            false,
        );
        nav.default_key_release_action(&mut left_release);
        assert_eq!(left_release.property("accepted"), Some(&VlcValue::Bool(true)));

        let mut esc_release = make_key_event_obj(
            qt_key::KEY_ESCAPE,
            QtKeyboardModifiers::NO_MODIFIER,
            false,
        );
        nav.default_key_release_action(&mut esc_release);
        assert_eq!(esc_release.property("accepted"), Some(&VlcValue::Bool(false)));

        // Cancel key press routes to cancel_target with BacktabFocusReason.
        let mut esc_press = make_key_event_obj(
            qt_key::KEY_ESCAPE,
            QtKeyboardModifiers::NO_MODIFIER,
            false,
        );
        nav.default_key_action(&mut esc_press);
        assert!(cancel_target.borrow().has_active_focus());
        assert_eq!(
            cancel_target.borrow().focus_reason(),
            Some(QtFocusReason::BacktabFocusReason)
        );
        assert_eq!(esc_press.property("accepted"), Some(&VlcValue::Bool(true)));
    }

    #[test]
    fn property_setters_emit_expected_change_signals() {
        let mut nav = NavigationAttached::new(None);
        assert!(nav.get_navigable());

        nav.set_navigable(false);
        nav.set_left_action(QJsValue::callable(|| JsValue::Bool(true)));
        nav.set_cancel_item(None);

        assert_eq!(
            nav.emitted_signals(),
            &[
                NavigationSignal::NavigableChanged,
                NavigationSignal::LeftActionChanged,
                NavigationSignal::CancelItemChanged,
            ]
        );
    }
}
