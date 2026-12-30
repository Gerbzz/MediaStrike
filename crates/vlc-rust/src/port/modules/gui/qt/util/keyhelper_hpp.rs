//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/keyhelper.hpp`
//! (and its inline/companion `QmlKeyHelper` dispatch contract).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/util/keyhelper.hpp`
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later

use std::collections::HashMap;

use crate::prelude::{VlcError, VlcResult, VlcValue};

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

    pub const KEY_SPACE: i32 = 0x0000_0020;
    pub const KEY_SLASH: i32 = 0x0000_002f;
    pub const KEY_F: i32 = 0x0000_0046;
    pub const KEY_K: i32 = 0x0000_004b;
}

/// Bitmask mirroring `Qt::KeyboardModifiers`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QtKeyboardModifiers(pub u32);

impl QtKeyboardModifiers {
    pub const NO_MODIFIER: Self = Self(0x0000_0000);
    pub const SHIFT_MODIFIER: Self = Self(0x0200_0000);
    pub const CONTROL_MODIFIER: Self = Self(0x0400_0000);
    pub const ALT_MODIFIER: Self = Self(0x0800_0000);
    pub const META_MODIFIER: Self = Self(0x1000_0000);
    pub const KEYPAD_MODIFIER: Self = Self(0x2000_0000);
    pub const KEYBOARD_MODIFIER_MASK: Self = Self(0xfe00_0000);

    pub const fn from_bits_truncate(bits: u32) -> Self {
        Self(bits & Self::KEYBOARD_MODIFIER_MASK.0)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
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

/// Subset of `QEvent::Type` relevant to `QKeyEvent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum KeyEventType {
    #[default]
    KeyPress,
    KeyRelease,
    ShortcutOverride,
}

/// Pure-Rust representation of `QKeyEvent`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QKeyEvent {
    event_type: KeyEventType,
    key: i32,
    modifiers: QtKeyboardModifiers,
    text: String,
    is_auto_repeat: bool,
    count: u16,
    explicit_matches: Vec<StandardKey>,
}

impl QKeyEvent {
    /// Constructs a `QKeyEvent` matching Qt's `QKeyEvent(type, key, modifiers, text, autorep, count)`.
    pub fn new(
        event_type: KeyEventType,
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
            explicit_matches: Vec::new(),
        }
    }

    /// Convenience constructor for a `KeyPress` event with default text/repeat/count.
    pub fn key_press(key: i32, modifiers: QtKeyboardModifiers) -> Self {
        Self::new(KeyEventType::KeyPress, key, modifiers, "", false, 1)
    }

    /// Attaches an explicit `StandardKey` match (e.g., to test platform-customized keymaps).
    pub fn with_standard_match(mut self, standard_key: StandardKey) -> Self {
        if !self.explicit_matches.contains(&standard_key) {
            self.explicit_matches.push(standard_key);
        }
        self
    }

    pub const fn event_type(&self) -> KeyEventType {
        self.event_type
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

    /// Mirrors `QKeyEvent::matches(QKeySequence::StandardKey)`.
    pub fn matches(&self, standard_key: StandardKey) -> bool {
        if self.explicit_matches.contains(&standard_key) {
            return true;
        }

        let mods = self.modifiers;
        let non_keypad = QtKeyboardModifiers(mods.0 & !QtKeyboardModifiers::KEYPAD_MODIFIER.0);

        match standard_key {
            StandardKey::MoveToPreviousChar => {
                non_keypad == QtKeyboardModifiers::NO_MODIFIER && self.key == qt_key::KEY_LEFT
            }
            StandardKey::MoveToNextChar => {
                non_keypad == QtKeyboardModifiers::NO_MODIFIER && self.key == qt_key::KEY_RIGHT
            }
            StandardKey::MoveToPreviousLine => {
                non_keypad == QtKeyboardModifiers::NO_MODIFIER && self.key == qt_key::KEY_UP
            }
            StandardKey::MoveToNextLine => {
                non_keypad == QtKeyboardModifiers::NO_MODIFIER && self.key == qt_key::KEY_DOWN
            }
            StandardKey::MoveToNextPage => {
                non_keypad == QtKeyboardModifiers::NO_MODIFIER && self.key == qt_key::KEY_PAGE_DOWN
            }
            StandardKey::MoveToPreviousPage => {
                non_keypad == QtKeyboardModifiers::NO_MODIFIER && self.key == qt_key::KEY_PAGE_UP
            }
            StandardKey::InsertParagraphSeparator => {
                non_keypad == QtKeyboardModifiers::NO_MODIFIER
                    && (self.key == qt_key::KEY_RETURN || self.key == qt_key::KEY_ENTER)
            }
            StandardKey::Back => {
                (non_keypad == QtKeyboardModifiers::NO_MODIFIER && self.key == qt_key::KEY_BACK)
                    || (non_keypad == QtKeyboardModifiers::ALT_MODIFIER
                        && self.key == qt_key::KEY_LEFT)
            }
            StandardKey::Cancel => {
                non_keypad == QtKeyboardModifiers::NO_MODIFIER
                    && (self.key == qt_key::KEY_ESCAPE || self.key == qt_key::KEY_CANCEL)
            }
        }
    }
}

/// Non-instantiable key-matching helper matching upstream `KeyHelper`.
pub enum KeyHelper {}

impl KeyHelper {
    pub fn match_left(event: &QKeyEvent) -> bool {
        event.key() == qt_key::KEY_LEFT || event.matches(StandardKey::MoveToPreviousChar)
    }

    pub fn match_right(event: &QKeyEvent) -> bool {
        event.key() == qt_key::KEY_RIGHT || event.matches(StandardKey::MoveToNextChar)
    }

    pub fn match_up(event: &QKeyEvent) -> bool {
        event.key() == qt_key::KEY_UP || event.matches(StandardKey::MoveToPreviousLine)
    }

    pub fn match_down(event: &QKeyEvent) -> bool {
        event.key() == qt_key::KEY_DOWN || event.matches(StandardKey::MoveToNextLine)
    }

    pub fn match_page_down(event: &QKeyEvent) -> bool {
        event.key() == qt_key::KEY_PAGE_DOWN || event.matches(StandardKey::MoveToNextPage)
    }

    pub fn match_page_up(event: &QKeyEvent) -> bool {
        event.key() == qt_key::KEY_PAGE_UP || event.matches(StandardKey::MoveToPreviousPage)
    }

    pub fn match_ok(event: &QKeyEvent) -> bool {
        event.key() == qt_key::KEY_SPACE || event.matches(StandardKey::InsertParagraphSeparator)
    }

    pub fn match_search(event: &QKeyEvent) -> bool {
        event.key() == qt_key::KEY_SEARCH
            || event.key() == qt_key::KEY_SLASH
            || (event.modifiers() == QtKeyboardModifiers::CONTROL_MODIFIER
                && event.key() == qt_key::KEY_K)
            || (event.modifiers() == QtKeyboardModifiers::CONTROL_MODIFIER
                && event.key() == qt_key::KEY_F)
    }

    pub fn match_cancel(event: &QKeyEvent) -> bool {
        event.key() == qt_key::KEY_BACKSPACE
            || event.key() == qt_key::KEY_BACK
            || event.key() == qt_key::KEY_CANCEL
            || event.matches(StandardKey::Back)
            || event.matches(StandardKey::Cancel)
    }
}

/// Property-bag representation of a QML `QObject` / `QQuickKeyEvent` passed to `QmlKeyHelper`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct QmlKeyObject {
    properties: HashMap<String, VlcValue>,
}

impl QmlKeyObject {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_key_event(event: &QKeyEvent) -> Self {
        let mut obj = Self::new();
        obj.set_property("key", VlcValue::Int(i64::from(event.key())));
        obj.set_property("modifiers", VlcValue::Int(i64::from(event.modifiers().bits())));
        obj.set_property("text", VlcValue::String(event.text().to_owned()));
        obj.set_property("isAutoRepeat", VlcValue::Bool(event.is_auto_repeat()));
        obj.set_property("count", VlcValue::Int(i64::from(event.count())));
        obj
    }

    pub fn set_property(&mut self, name: impl Into<String>, value: VlcValue) {
        self.properties.insert(name.into(), value);
    }

    pub fn property(&self, name: &str) -> Option<&VlcValue> {
        self.properties.get(name)
    }

    pub fn to_key_event(&self) -> VlcResult<QKeyEvent> {
        let key_val = self.property("key").ok_or(VlcError::NoVar)?;
        Ok(self.build_key_event(value_to_i32(key_val)))
    }

    /// Converts properties to a `QKeyEvent` with Qt `QVariant` default fallbacks.
    fn to_key_event_lossy(&self) -> QKeyEvent {
        let key = self.property("key").map(value_to_i32).unwrap_or(0);
        self.build_key_event(key)
    }

    fn build_key_event(&self, key: i32) -> QKeyEvent {
        let modifiers = self.property("modifiers").map(value_to_u32).unwrap_or(0);
        let text = self
            .property("text")
            .map(value_to_string)
            .unwrap_or_default();
        let is_auto_repeat = self
            .property("isAutoRepeat")
            .map(value_to_bool)
            .unwrap_or(false);
        let count = self.property("count").map(value_to_u16).unwrap_or(0);

        QKeyEvent::new(
            KeyEventType::KeyPress,
            key,
            QtKeyboardModifiers(modifiers),
            text,
            is_auto_repeat,
            count,
        )
    }
}

fn value_to_i32(val: &VlcValue) -> i32 {
    match val {
        VlcValue::Int(v) => *v as i32,
        VlcValue::Bool(b) => i32::from(*b),
        VlcValue::Float(f) => *f as i32,
        VlcValue::String(s) => s.trim().parse::<i32>().unwrap_or(0),
        VlcValue::Coords { .. } | VlcValue::Void => 0,
    }
}

fn value_to_u32(val: &VlcValue) -> u32 {
    match val {
        VlcValue::Int(v) => *v as u32,
        VlcValue::Bool(b) => u32::from(*b),
        VlcValue::Float(f) => *f as u32,
        VlcValue::String(s) => s.trim().parse::<u32>().unwrap_or(0),
        VlcValue::Coords { .. } | VlcValue::Void => 0,
    }
}

fn value_to_u16(val: &VlcValue) -> u16 {
    match val {
        VlcValue::Int(v) => (*v).clamp(0, i64::from(u16::MAX)) as u16,
        VlcValue::Bool(b) => u16::from(*b),
        VlcValue::Float(f) => (*f as i64).clamp(0, i64::from(u16::MAX)) as u16,
        VlcValue::String(s) => s.trim().parse::<u16>().unwrap_or(0),
        VlcValue::Coords { .. } | VlcValue::Void => 0,
    }
}

fn value_to_bool(val: &VlcValue) -> bool {
    match val {
        VlcValue::Bool(b) => *b,
        VlcValue::Int(v) => *v != 0,
        VlcValue::Float(f) => *f != 0.0,
        VlcValue::String(s) => {
            let trimmed = s.trim();
            !(trimmed.is_empty()
                || trimmed.eq_ignore_ascii_case("false")
                || trimmed == "0")
        }
        VlcValue::Coords { .. } | VlcValue::Void => false,
    }
}

fn value_to_string(val: &VlcValue) -> String {
    match val {
        VlcValue::String(s) => s.clone(),
        VlcValue::Int(v) => v.to_string(),
        VlcValue::Bool(b) => b.to_string(),
        VlcValue::Float(f) => f.to_string(),
        VlcValue::Coords { x, y } => format!("{x},{y}"),
        VlcValue::Void => String::new(),
    }
}

/// QML singleton wrapper mirroring upstream `QmlKeyHelper`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct QmlKeyHelper;

impl QmlKeyHelper {
    pub const fn new() -> Self {
        Self
    }

    pub fn match_left(&self, event: &QmlKeyObject) -> bool {
        self.call(KeyHelper::match_left, event)
    }

    pub fn match_right(&self, event: &QmlKeyObject) -> bool {
        self.call(KeyHelper::match_right, event)
    }

    pub fn match_up(&self, event: &QmlKeyObject) -> bool {
        self.call(KeyHelper::match_up, event)
    }

    pub fn match_down(&self, event: &QmlKeyObject) -> bool {
        self.call(KeyHelper::match_down, event)
    }

    pub fn match_page_down(&self, event: &QmlKeyObject) -> bool {
        self.call(KeyHelper::match_page_down, event)
    }

    pub fn match_page_up(&self, event: &QmlKeyObject) -> bool {
        self.call(KeyHelper::match_page_up, event)
    }

    pub fn match_ok(&self, event: &QmlKeyObject) -> bool {
        self.call(KeyHelper::match_ok, event)
    }

    pub fn match_search(&self, event: &QmlKeyObject) -> bool {
        self.call(KeyHelper::match_search, event)
    }

    pub fn match_cancel(&self, event: &QmlKeyObject) -> bool {
        self.call(KeyHelper::match_cancel, event)
    }

    /// Converts QML event properties into a temporary `QKeyEvent` and invokes `fun`.
    fn call(&self, fun: fn(&QKeyEvent) -> bool, event: &QmlKeyObject) -> bool {
        let fake_event = event.to_key_event_lossy();
        fun(&fake_event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_and_page_keys_match() {
        assert!(KeyHelper::match_left(&QKeyEvent::key_press(
            qt_key::KEY_LEFT,
            QtKeyboardModifiers::NO_MODIFIER,
        )));
        assert!(KeyHelper::match_right(&QKeyEvent::key_press(
            qt_key::KEY_RIGHT,
            QtKeyboardModifiers::NO_MODIFIER,
        )));
        assert!(KeyHelper::match_up(&QKeyEvent::key_press(
            qt_key::KEY_UP,
            QtKeyboardModifiers::NO_MODIFIER,
        )));
        assert!(KeyHelper::match_down(&QKeyEvent::key_press(
            qt_key::KEY_DOWN,
            QtKeyboardModifiers::NO_MODIFIER,
        )));
        assert!(KeyHelper::match_page_up(&QKeyEvent::key_press(
            qt_key::KEY_PAGE_UP,
            QtKeyboardModifiers::NO_MODIFIER,
        )));
        assert!(KeyHelper::match_page_down(&QKeyEvent::key_press(
            qt_key::KEY_PAGE_DOWN,
            QtKeyboardModifiers::NO_MODIFIER,
        )));

        let explicit = QKeyEvent::key_press(0, QtKeyboardModifiers::CONTROL_MODIFIER)
            .with_standard_match(StandardKey::MoveToNextPage);
        assert!(KeyHelper::match_page_down(&explicit));
        assert!(!KeyHelper::match_page_up(&explicit));
    }

    #[test]
    fn ok_and_search_key_matching_respects_modifiers() {
        assert!(KeyHelper::match_ok(&QKeyEvent::key_press(
            qt_key::KEY_SPACE,
            QtKeyboardModifiers::NO_MODIFIER,
        )));
        assert!(KeyHelper::match_ok(&QKeyEvent::key_press(
            qt_key::KEY_RETURN,
            QtKeyboardModifiers::NO_MODIFIER,
        )));
        assert!(KeyHelper::match_ok(&QKeyEvent::key_press(
            qt_key::KEY_ENTER,
            QtKeyboardModifiers::KEYPAD_MODIFIER,
        )));
        assert!(!KeyHelper::match_ok(&QKeyEvent::key_press(
            qt_key::KEY_RETURN,
            QtKeyboardModifiers::CONTROL_MODIFIER,
        )));

        assert!(KeyHelper::match_search(&QKeyEvent::key_press(
            qt_key::KEY_SEARCH,
            QtKeyboardModifiers::NO_MODIFIER,
        )));
        assert!(KeyHelper::match_search(&QKeyEvent::key_press(
            qt_key::KEY_SLASH,
            QtKeyboardModifiers::NO_MODIFIER,
        )));
        assert!(KeyHelper::match_search(&QKeyEvent::key_press(
            qt_key::KEY_K,
            QtKeyboardModifiers::CONTROL_MODIFIER,
        )));
        assert!(KeyHelper::match_search(&QKeyEvent::key_press(
            qt_key::KEY_F,
            QtKeyboardModifiers::CONTROL_MODIFIER,
        )));
        assert!(!KeyHelper::match_search(&QKeyEvent::key_press(
            qt_key::KEY_F,
            QtKeyboardModifiers::CONTROL_MODIFIER.union(QtKeyboardModifiers::SHIFT_MODIFIER),
        )));
        assert!(!KeyHelper::match_search(&QKeyEvent::key_press(
            qt_key::KEY_K,
            QtKeyboardModifiers::NO_MODIFIER,
        )));
    }

    #[test]
    fn cancel_keys_and_qml_wrapper_dispatch() {
        let helper = QmlKeyHelper::new();

        for key in [
            qt_key::KEY_BACKSPACE,
            qt_key::KEY_BACK,
            qt_key::KEY_CANCEL,
            qt_key::KEY_ESCAPE,
        ] {
            let ev = QKeyEvent::key_press(key, QtKeyboardModifiers::NO_MODIFIER);
            assert!(KeyHelper::match_cancel(&ev));
            let qml_ev = QmlKeyObject::from_key_event(&ev);
            assert!(helper.match_cancel(&qml_ev));
        }

        let alt_left = QKeyEvent::key_press(qt_key::KEY_LEFT, QtKeyboardModifiers::ALT_MODIFIER);
        assert!(KeyHelper::match_cancel(&alt_left));
        assert!(helper.match_cancel(&QmlKeyObject::from_key_event(&alt_left)));
        assert!(helper.match_left(&QmlKeyObject::from_key_event(&alt_left)));
    }

    #[test]
    fn qml_object_conversion_handles_missing_and_present_properties() {
        let empty = QmlKeyObject::new();
        assert_eq!(empty.to_key_event(), Err(VlcError::NoVar));

        let helper = QmlKeyHelper::new();
        assert!(!helper.match_ok(&empty));

        let mut obj = QmlKeyObject::new();
        obj.set_property("key", VlcValue::Int(i64::from(qt_key::KEY_F)));
        obj.set_property(
            "modifiers",
            VlcValue::Int(i64::from(QtKeyboardModifiers::CONTROL_MODIFIER.bits())),
        );
        obj.set_property("text", VlcValue::String("f".to_owned()));
        obj.set_property("isAutoRepeat", VlcValue::Bool(true));
        obj.set_property("count", VlcValue::Int(2));

        let converted = obj.to_key_event().expect("key property present");
        assert_eq!(converted.key(), qt_key::KEY_F);
        assert_eq!(converted.modifiers(), QtKeyboardModifiers::CONTROL_MODIFIER);
        assert_eq!(converted.text(), "f");
        assert!(converted.is_auto_repeat());
        assert_eq!(converted.count(), 2);
        assert!(helper.match_search(&obj));
    }
}
