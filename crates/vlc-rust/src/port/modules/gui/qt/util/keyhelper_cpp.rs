//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/keyhelper.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/qt/util/keyhelper.cpp` (and companion declarations in `keyhelper.hpp`)
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing)
//!
//! Adapts QML dynamic key-event property objects into strongly typed `QKeyEvent`
//! values and dispatches them to `KeyHelper` key-matching predicates.

use std::collections::HashMap;

use crate::prelude::*;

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
    pub const KEY_SEARCH: i32 = 0x0100_0092;
    pub const KEY_CANCEL: i32 = 0x0101_0001;
    pub const KEY_SPACE: i32 = 0x20;
    pub const KEY_SLASH: i32 = 0x2f;
    pub const KEY_F: i32 = 0x46;
    pub const KEY_K: i32 = 0x4b;
}

/// Subset of `QKeySequence::StandardKey` used by `KeyHelper`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum StandardKey {
    MoveToPreviousChar,
    MoveToNextChar,
    MoveToPreviousLine,
    MoveToNextLine,
    MoveToNextPage,
    MoveToPreviousPage,
    InsertParagraphSeparator,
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

    /// Evaluates standard `QKeySequence` bindings for desktop platforms.
    pub const fn matches(&self, key_seq: StandardKey) -> bool {
        let no_mod = self.modifiers.bits() == QtKeyboardModifiers::NO_MODIFIER.bits();
        match key_seq {
            StandardKey::MoveToPreviousChar => self.key == qt_key::KEY_LEFT && no_mod,
            StandardKey::MoveToNextChar => self.key == qt_key::KEY_RIGHT && no_mod,
            StandardKey::MoveToPreviousLine => self.key == qt_key::KEY_UP && no_mod,
            StandardKey::MoveToNextLine => self.key == qt_key::KEY_DOWN && no_mod,
            StandardKey::MoveToNextPage => self.key == qt_key::KEY_PAGE_DOWN && no_mod,
            StandardKey::MoveToPreviousPage => self.key == qt_key::KEY_PAGE_UP && no_mod,
            StandardKey::InsertParagraphSeparator => {
                (self.key == qt_key::KEY_RETURN && no_mod)
                    || (self.key == qt_key::KEY_ENTER
                        && (no_mod
                            || self.modifiers.bits()
                                == QtKeyboardModifiers::KEYPAD_MODIFIER.bits()))
            }
            StandardKey::Back => {
                (self.key == qt_key::KEY_BACK && no_mod)
                    || (self.key == qt_key::KEY_LEFT
                        && self.modifiers.bits() == QtKeyboardModifiers::ALT_MODIFIER.bits())
            }
            StandardKey::Cancel => self.key == qt_key::KEY_ESCAPE && no_mod,
        }
    }
}

/// Dynamic property bag mimicking `QObject::property(...)` / `QVariant` conversions
/// for QML `KeyEvent` objects passed into `QmlKeyHelper`.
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

    fn prop_to_int(&self, name: &str) -> i32 {
        match self.properties.get(name) {
            Some(VlcValue::Int(v)) => *v as i32,
            Some(VlcValue::Bool(b)) => i32::from(*b),
            Some(VlcValue::Float(f)) => *f as i32,
            Some(VlcValue::String(s)) => s.trim().parse::<i32>().unwrap_or(0),
            _ => 0,
        }
    }

    fn prop_to_bool(&self, name: &str) -> bool {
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

    fn prop_to_string(&self, name: &str) -> String {
        match self.properties.get(name) {
            Some(VlcValue::String(s)) => s.clone(),
            Some(VlcValue::Int(v)) => v.to_string(),
            Some(VlcValue::Float(f)) => f.to_string(),
            Some(VlcValue::Bool(b)) => b.to_string(),
            _ => String::new(),
        }
    }
}

/// Static key-matching helpers from `KeyHelper` (`keyhelper.hpp`).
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

    pub const fn match_page_down(event: &QKeyEvent) -> bool {
        event.key() == qt_key::KEY_PAGE_DOWN || event.matches(StandardKey::MoveToNextPage)
    }

    pub const fn match_page_up(event: &QKeyEvent) -> bool {
        event.key() == qt_key::KEY_PAGE_UP || event.matches(StandardKey::MoveToPreviousPage)
    }

    pub const fn match_ok(event: &QKeyEvent) -> bool {
        event.key() == qt_key::KEY_SPACE || event.matches(StandardKey::InsertParagraphSeparator)
    }

    pub const fn match_search(event: &QKeyEvent) -> bool {
        event.key() == qt_key::KEY_SEARCH
            || event.key() == qt_key::KEY_SLASH
            || (event.modifiers().bits() == QtKeyboardModifiers::CONTROL_MODIFIER.bits()
                && event.key() == qt_key::KEY_K)
            || (event.modifiers().bits() == QtKeyboardModifiers::CONTROL_MODIFIER.bits()
                && event.key() == qt_key::KEY_F)
    }

    pub const fn match_cancel(event: &QKeyEvent) -> bool {
        event.key() == qt_key::KEY_BACKSPACE
            || event.key() == qt_key::KEY_BACK
            || event.key() == qt_key::KEY_CANCEL
            || event.matches(StandardKey::Back)
            || event.matches(StandardKey::Cancel)
    }
}

/// QML singleton adapter (`QmlKeyHelper`) that converts dynamic QML key-event
/// properties into a synthetic `QKeyEvent` and forwards to `KeyHelper`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct QmlKeyHelper {
    parent_name: Option<String>,
}

impl QmlKeyHelper {
    /// Port of `QmlKeyHelper::QmlKeyHelper(QObject* parent)`.
    pub fn new(parent: Option<String>) -> Self {
        Self {
            parent_name: parent,
        }
    }

    pub fn parent(&self) -> Option<&str> {
        self.parent_name.as_deref()
    }

    /// Port of `QmlKeyHelper::call(bool (*fun)(const QKeyEvent *), const QObject *event)`.
    ///
    /// Extracts `"key"`, `"modifiers"`, `"text"`, `"isAutoRepeat"`, and `"count"`
    /// properties from `event` to construct a `QEventType::KeyPress` `QKeyEvent`
    /// and invokes `fun(&fake_event)`.
    pub fn call(&self, fun: fn(&QKeyEvent) -> bool, event: &QmlObject) -> bool {
        let fake_event = QKeyEvent::new(
            QEventType::KeyPress,
            event.prop_to_int("key"),
            QtKeyboardModifiers::from_bits(event.prop_to_int("modifiers")),
            event.prop_to_string("text"),
            event.prop_to_bool("isAutoRepeat"),
            event.prop_to_int("count") as u16,
        );
        fun(&fake_event)
    }

    pub fn match_left(&self, event: &QmlObject) -> bool {
        self.call(|e| KeyHelper::match_left(e), event)
    }

    pub fn match_right(&self, event: &QmlObject) -> bool {
        self.call(|e| KeyHelper::match_right(e), event)
    }

    pub fn match_up(&self, event: &QmlObject) -> bool {
        self.call(|e| KeyHelper::match_up(e), event)
    }

    pub fn match_down(&self, event: &QmlObject) -> bool {
        self.call(|e| KeyHelper::match_down(e), event)
    }

    pub fn match_page_down(&self, event: &QmlObject) -> bool {
        self.call(|e| KeyHelper::match_page_down(e), event)
    }

    pub fn match_page_up(&self, event: &QmlObject) -> bool {
        self.call(|e| KeyHelper::match_page_up(e), event)
    }

    pub fn match_ok(&self, event: &QmlObject) -> bool {
        self.call(|e| KeyHelper::match_ok(e), event)
    }

    pub fn match_search(&self, event: &QmlObject) -> bool {
        self.call(|e| KeyHelper::match_search(e), event)
    }

    pub fn match_cancel(&self, event: &QmlObject) -> bool {
        self.call(|e| KeyHelper::match_cancel(e), event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_qml_key_event(
        key: i32,
        modifiers: QtKeyboardModifiers,
        text: &str,
        is_auto_repeat: bool,
        count: i64,
    ) -> QmlObject {
        let mut obj = QmlObject::new();
        obj.set_property("key", VlcValue::Int(key as i64));
        obj.set_property("modifiers", VlcValue::Int(modifiers.bits() as i32 as i64));
        obj.set_property("text", VlcValue::String(text.to_string()));
        obj.set_property("isAutoRepeat", VlcValue::Bool(is_auto_repeat));
        obj.set_property("count", VlcValue::Int(count));
        obj
    }

    #[test]
    fn qml_key_helper_constructs_fake_key_press_event() {
        let helper = QmlKeyHelper::new(Some("root".to_string()));
        assert_eq!(helper.parent(), Some("root"));

        let obj = make_qml_key_event(
            qt_key::KEY_K,
            QtKeyboardModifiers::CONTROL_MODIFIER,
            "k",
            true,
            3,
        );

        let matched = helper.call(
            |ev| {
                ev.event_type == QEventType::KeyPress
                    && ev.key() == qt_key::KEY_K
                    && ev.modifiers() == QtKeyboardModifiers::CONTROL_MODIFIER
                    && ev.text() == "k"
                    && ev.is_auto_repeat()
                    && ev.count() == 3
            },
            &obj,
        );
        assert!(matched);
    }

    #[test]
    fn qml_key_helper_matches_navigation_and_ok_keys() {
        let helper = QmlKeyHelper::new(None);

        let left = make_qml_key_event(qt_key::KEY_LEFT, QtKeyboardModifiers::NO_MODIFIER, "", false, 1);
        let right = make_qml_key_event(qt_key::KEY_RIGHT, QtKeyboardModifiers::NO_MODIFIER, "", false, 1);
        let up = make_qml_key_event(qt_key::KEY_UP, QtKeyboardModifiers::NO_MODIFIER, "", false, 1);
        let down = make_qml_key_event(qt_key::KEY_DOWN, QtKeyboardModifiers::NO_MODIFIER, "", false, 1);
        let pg_dn = make_qml_key_event(qt_key::KEY_PAGE_DOWN, QtKeyboardModifiers::NO_MODIFIER, "", false, 1);
        let pg_up = make_qml_key_event(qt_key::KEY_PAGE_UP, QtKeyboardModifiers::NO_MODIFIER, "", false, 1);
        let space = make_qml_key_event(qt_key::KEY_SPACE, QtKeyboardModifiers::NO_MODIFIER, " ", false, 1);
        let enter = make_qml_key_event(qt_key::KEY_RETURN, QtKeyboardModifiers::NO_MODIFIER, "\r", false, 1);

        assert!(helper.match_left(&left));
        assert!(!helper.match_right(&left));
        assert!(helper.match_right(&right));
        assert!(helper.match_up(&up));
        assert!(helper.match_down(&down));
        assert!(helper.match_page_down(&pg_dn));
        assert!(helper.match_page_up(&pg_up));
        assert!(helper.match_ok(&space));
        assert!(helper.match_ok(&enter));
    }

    #[test]
    fn qml_key_helper_matches_search_and_cancel_variants() {
        let helper = QmlKeyHelper::new(None);

        let slash = make_qml_key_event(qt_key::KEY_SLASH, QtKeyboardModifiers::NO_MODIFIER, "/", false, 1);
        let ctrl_f = make_qml_key_event(qt_key::KEY_F, QtKeyboardModifiers::CONTROL_MODIFIER, "", false, 1);
        let plain_f = make_qml_key_event(qt_key::KEY_F, QtKeyboardModifiers::NO_MODIFIER, "f", false, 1);
        let esc = make_qml_key_event(qt_key::KEY_ESCAPE, QtKeyboardModifiers::NO_MODIFIER, "", false, 1);
        let backspace = make_qml_key_event(qt_key::KEY_BACKSPACE, QtKeyboardModifiers::NO_MODIFIER, "", false, 1);
        let empty = QmlObject::new();

        assert!(helper.match_search(&slash));
        assert!(helper.match_search(&ctrl_f));
        assert!(!helper.match_search(&plain_f));
        assert!(helper.match_cancel(&esc));
        assert!(helper.match_cancel(&backspace));
        assert!(!helper.match_cancel(&empty));
    }
}
