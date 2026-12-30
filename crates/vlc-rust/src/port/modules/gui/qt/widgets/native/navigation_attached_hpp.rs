//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/widgets/native/navigation_attached.hpp`
//! (and its paired inline/method contract from `navigation_attached.cpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/widgets/native/navigation_attached.hpp`
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (GNU General Public License, version 2 or later)
//!
//! Provides QML-style attached keyboard navigation properties (`Navigation`),
//! directional focus traversal (`up`, `down`, `left`, `right`, `cancel`),
//! JS-style action callbacks, property-change signals, and default key press /
//! key release event handling.

#[allow(unused_imports)]
use crate::prelude::*;

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

/// QML element name exposed by `QML_NAMED_ELEMENT(Navigation)`.
pub const QML_ELEMENT_NAME: &str = "Navigation";

/// QML uncreatable diagnostic from `QML_UNCREATABLE(...)`.
pub const QML_UNCREATABLE_REASON: &str = "Navigation is only available via attached properties.";

/// Focus reason passed to `QQuickItem::forceActiveFocus(reason)` (mirrors `Qt::FocusReason`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FocusReason {
    MouseFocusReason,
    TabFocusReason,
    BacktabFocusReason,
    ActiveWindowFocusReason,
    PopupFocusReason,
    ShortcutFocusReason,
    MenuBarFocusReason,
    OtherFocusReason,
}

/// Logical navigation directions supported by `NavigationAttached`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum NavigationDirection {
    Up,
    Down,
    Left,
    Right,
    Cancel,
}

/// Signals emitted by `NavigationAttached` property setters (`VLC_QT_SIMPLE_PROPERTY`).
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

/// Keyboard modifier bitmask mirroring `Qt::KeyboardModifiers`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct KeyModifiers(pub u32);

impl KeyModifiers {
    pub const NONE: Self = Self(0);
    pub const SHIFT: Self = Self(0x0200_0000);
    pub const CONTROL: Self = Self(0x0400_0000);
    pub const ALT: Self = Self(0x0800_0000);
    pub const META: Self = Self(0x1000_0000);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// Key code subset used by `KeyHelper` and `NavigationAttached` (mirrors `Qt::Key`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum NavigationKey {
    Left,
    Right,
    Up,
    Down,
    Backspace,
    Back,
    Cancel,
    Escape,
    Other(i32),
}

/// Event phase matching `QEvent::KeyPress` / `QEvent::KeyRelease`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum KeyEventType {
    KeyPress,
    KeyRelease,
}

/// Pure-Rust representation of the `QObject*` / `QKeyEvent` passed to
/// `defaultKeyAction` and `defaultKeyReleaseAction`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct KeyEvent {
    pub event_type: KeyEventType,
    pub key: NavigationKey,
    pub modifiers: KeyModifiers,
    pub text: String,
    pub is_auto_repeat: bool,
    pub count: i32,
    pub accepted: bool,
}

impl KeyEvent {
    pub fn press(key: NavigationKey) -> Self {
        Self {
            event_type: KeyEventType::KeyPress,
            key,
            modifiers: KeyModifiers::NONE,
            text: String::new(),
            is_auto_repeat: false,
            count: 1,
            accepted: false,
        }
    }

    pub fn release(key: NavigationKey) -> Self {
        Self {
            event_type: KeyEventType::KeyRelease,
            key,
            modifiers: KeyModifiers::NONE,
            text: String::new(),
            is_auto_repeat: false,
            count: 1,
            accepted: false,
        }
    }

    pub fn with_modifiers(mut self, modifiers: KeyModifiers) -> Self {
        self.modifiers = modifiers;
        self
    }

    pub fn match_left(&self) -> bool {
        self.key == NavigationKey::Left
    }

    pub fn match_right(&self) -> bool {
        self.key == NavigationKey::Right
    }

    pub fn match_up(&self) -> bool {
        self.key == NavigationKey::Up
    }

    pub fn match_down(&self) -> bool {
        self.key == NavigationKey::Down
    }

    pub fn match_cancel(&self) -> bool {
        matches!(
            self.key,
            NavigationKey::Backspace
                | NavigationKey::Back
                | NavigationKey::Cancel
                | NavigationKey::Escape
        )
    }
}

/// Return value produced by invoking a `JsAction` callback (`QJSValue`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum JsActionReturn {
    #[default]
    Undefined,
    Bool(bool),
    Other,
}

impl JsActionReturn {
    /// Mirrors `QJSValue::isBool()`.
    pub const fn is_bool(self) -> bool {
        matches!(self, Self::Bool(_))
    }

    /// Mirrors `QJSValue::toBool()`.
    pub const fn to_bool(self) -> bool {
        match self {
            Self::Bool(b) => b,
            Self::Undefined | Self::Other => false,
        }
    }
}

type JsCallback = Rc<RefCell<dyn FnMut() -> JsActionReturn>>;

/// Pure-Rust representation of `QJSValue` for `*Action` attached properties.
#[derive(Clone, Default)]
pub enum JsAction {
    #[default]
    Undefined,
    Bool(bool),
    Callable(JsCallback),
}

impl fmt::Debug for JsAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Undefined => write!(f, "JsAction::Undefined"),
            Self::Bool(b) => write!(f, "JsAction::Bool({b})"),
            Self::Callable(_) => write!(f, "JsAction::Callable(<fn>)"),
        }
    }
}

impl JsAction {
    pub const fn undefined() -> Self {
        Self::Undefined
    }

    /// Wraps a Rust closure returning `Option<bool>` (`None` -> `Undefined`, `Some(b)` -> `Bool(b)`).
    pub fn from_fn<F>(mut f: F) -> Self
    where
        F: FnMut() -> Option<bool> + 'static,
    {
        Self::Callable(Rc::new(RefCell::new(move || match f() {
            Some(b) => JsActionReturn::Bool(b),
            None => JsActionReturn::Undefined,
        })))
    }

    /// Wraps a Rust closure returning an explicit `JsActionReturn`.
    pub fn from_raw_fn<F>(f: F) -> Self
    where
        F: FnMut() -> JsActionReturn + 'static,
    {
        Self::Callable(Rc::new(RefCell::new(f)))
    }

    pub const fn is_callable(&self) -> bool {
        matches!(self, Self::Callable(_))
    }

    pub fn call(&self) -> JsActionReturn {
        match self {
            Self::Callable(cb) => (cb.borrow_mut())(),
            Self::Undefined => JsActionReturn::Undefined,
            Self::Bool(b) => JsActionReturn::Bool(*b),
        }
    }
}

/// Shared handle to a `QuickItem` (`QQuickItem*`).
pub type QuickItemHandle = Rc<RefCell<QuickItem>>;

/// Minimal `QQuickItem` state queried and updated by `NavigationAttached`.
#[derive(Debug)]
pub struct QuickItem {
    pub name: String,
    pub visible: bool,
    pub enabled: bool,
    pub active_focus: bool,
    pub focus_reason: Option<FocusReason>,
    pub navigation: Rc<RefCell<NavigationAttached>>,
}

impl QuickItem {
    /// Creates a new visible, enabled `QuickItem` with an attached `NavigationAttached`.
    pub fn new(name: impl Into<String>) -> QuickItemHandle {
        Rc::new(RefCell::new(Self {
            name: name.into(),
            visible: true,
            enabled: true,
            active_focus: false,
            focus_reason: None,
            navigation: Rc::new(RefCell::new(NavigationAttached::new())),
        }))
    }

    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    pub const fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn force_active_focus(&mut self, reason: FocusReason) {
        self.active_focus = true;
        self.focus_reason = Some(reason);
    }

    pub fn nav(&self) -> Rc<RefCell<NavigationAttached>> {
        Rc::clone(&self.navigation)
    }
}

type SignalListener = Rc<RefCell<dyn FnMut(NavigationSignal)>>;

/// Pure-Rust port of `NavigationAttached : public QObject`.
///
/// Mirrors every `VLC_QT_SIMPLE_PROPERTY`, `Q_INVOKABLE`, and Qt signal declared
/// in `modules/gui/qt/widgets/native/navigation_attached.hpp`.
pub struct NavigationAttached {
    navigable: bool,
    parent_item: Option<QuickItemHandle>,
    up_item: Option<QuickItemHandle>,
    up_action: JsAction,
    down_item: Option<QuickItemHandle>,
    down_action: JsAction,
    left_item: Option<QuickItemHandle>,
    left_action: JsAction,
    right_item: Option<QuickItemHandle>,
    right_action: JsAction,
    cancel_item: Option<QuickItemHandle>,
    cancel_action: JsAction,
    listeners: Vec<SignalListener>,
    emitted_signals: Vec<NavigationSignal>,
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
            .finish()
    }
}

impl Default for NavigationAttached {
    fn default() -> Self {
        Self::new()
    }
}

impl NavigationAttached {
    /// Constructs a `NavigationAttached` with upstream default values:
    /// `navigable = true`, all `*Item = None`, and all `*Action = Undefined`.
    pub fn new() -> Self {
        Self {
            navigable: true,
            parent_item: None,
            up_item: None,
            up_action: JsAction::undefined(),
            down_item: None,
            down_action: JsAction::undefined(),
            left_item: None,
            left_action: JsAction::undefined(),
            right_item: None,
            right_action: JsAction::undefined(),
            cancel_item: None,
            cancel_action: JsAction::undefined(),
            listeners: Vec::new(),
            emitted_signals: Vec::new(),
        }
    }

    /// Mirrors `NavigationAttached::qmlAttachedProperties(QObject* parent)`.
    pub fn qml_attached_properties(parent: Option<&QuickItemHandle>) -> Rc<RefCell<Self>> {
        if let Some(item) = parent {
            Rc::clone(&item.borrow().navigation)
        } else {
            Rc::new(RefCell::new(Self::new()))
        }
    }

    /// Subscribes a listener callback to property-change signals.
    pub fn connect_signal<F>(&mut self, listener: F)
    where
        F: FnMut(NavigationSignal) + 'static,
    {
        self.listeners.push(Rc::new(RefCell::new(listener)));
    }

    /// Returns and clears the recorded history of emitted signals.
    pub fn take_emitted_signals(&mut self) -> Vec<NavigationSignal> {
        std::mem::take(&mut self.emitted_signals)
    }

    fn emit_signal(&mut self, sig: NavigationSignal) {
        self.emitted_signals.push(sig);
        for listener in &self.listeners {
            (listener.borrow_mut())(sig);
        }
    }

    // ---- VLC_QT_SIMPLE_PROPERTY getters & setters ----

    pub const fn get_navigable(&self) -> bool {
        self.navigable
    }

    pub fn set_navigable(&mut self, val: bool) {
        self.navigable = val;
        self.emit_signal(NavigationSignal::NavigableChanged);
    }

    pub fn get_parent_item(&self) -> Option<QuickItemHandle> {
        self.parent_item.clone()
    }

    pub fn set_parent_item(&mut self, val: Option<QuickItemHandle>) {
        self.parent_item = val;
        self.emit_signal(NavigationSignal::ParentItemChanged);
    }

    pub fn get_up_item(&self) -> Option<QuickItemHandle> {
        self.up_item.clone()
    }

    pub fn set_up_item(&mut self, val: Option<QuickItemHandle>) {
        self.up_item = val;
        self.emit_signal(NavigationSignal::UpItemChanged);
    }

    pub fn get_up_action(&self) -> JsAction {
        self.up_action.clone()
    }

    pub fn set_up_action(&mut self, val: JsAction) {
        self.up_action = val;
        self.emit_signal(NavigationSignal::UpActionChanged);
    }

    pub fn get_down_item(&self) -> Option<QuickItemHandle> {
        self.down_item.clone()
    }

    pub fn set_down_item(&mut self, val: Option<QuickItemHandle>) {
        self.down_item = val;
        self.emit_signal(NavigationSignal::DownItemChanged);
    }

    pub fn get_down_action(&self) -> JsAction {
        self.down_action.clone()
    }

    pub fn set_down_action(&mut self, val: JsAction) {
        self.down_action = val;
        self.emit_signal(NavigationSignal::DownActionChanged);
    }

    pub fn get_left_item(&self) -> Option<QuickItemHandle> {
        self.left_item.clone()
    }

    pub fn set_left_item(&mut self, val: Option<QuickItemHandle>) {
        self.left_item = val;
        self.emit_signal(NavigationSignal::LeftItemChanged);
    }

    pub fn get_left_action(&self) -> JsAction {
        self.left_action.clone()
    }

    pub fn set_left_action(&mut self, val: JsAction) {
        self.left_action = val;
        self.emit_signal(NavigationSignal::LeftActionChanged);
    }

    pub fn get_right_item(&self) -> Option<QuickItemHandle> {
        self.right_item.clone()
    }

    pub fn set_right_item(&mut self, val: Option<QuickItemHandle>) {
        self.right_item = val;
        self.emit_signal(NavigationSignal::RightItemChanged);
    }

    pub fn get_right_action(&self) -> JsAction {
        self.right_action.clone()
    }

    pub fn set_right_action(&mut self, val: JsAction) {
        self.right_action = val;
        self.emit_signal(NavigationSignal::RightActionChanged);
    }

    pub fn get_cancel_item(&self) -> Option<QuickItemHandle> {
        self.cancel_item.clone()
    }

    pub fn set_cancel_item(&mut self, val: Option<QuickItemHandle>) {
        self.cancel_item = val;
        self.emit_signal(NavigationSignal::CancelItemChanged);
    }

    pub fn get_cancel_action(&self) -> JsAction {
        self.cancel_action.clone()
    }

    pub fn set_cancel_action(&mut self, val: JsAction) {
        self.cancel_action = val;
        self.emit_signal(NavigationSignal::CancelActionChanged);
    }

    // ---- Q_INVOKABLE navigation and key handlers ----

    /// Handles a key press event by dispatching directional or cancel navigation.
    pub fn default_key_action(&self, event: &mut KeyEvent) {
        if event.accepted {
            return;
        }

        if event.match_down() {
            event.accepted = self.default_navigation_down();
        } else if event.match_up() {
            event.accepted = self.default_navigation_up();
        } else if event.match_right() {
            event.accepted = self.default_navigation_right();
        } else if event.match_left() {
            event.accepted = self.default_navigation_left();
        } else if event.match_cancel() {
            event.accepted = self.default_navigation_cancel();
        }
    }

    /// Handles a key release event by accepting directional navigation key releases.
    pub fn default_key_release_action(&self, event: &mut KeyEvent) {
        if event.accepted {
            return;
        }

        if event.match_left() || event.match_right() || event.match_up() || event.match_down() {
            event.accepted = true;
        }
    }

    pub fn default_navigation_up(&self) -> bool {
        let mut visited = Vec::new();
        self.navigate_direction(NavigationDirection::Up, &mut visited)
    }

    pub fn default_navigation_down(&self) -> bool {
        let mut visited = Vec::new();
        self.navigate_direction(NavigationDirection::Down, &mut visited)
    }

    pub fn default_navigation_left(&self) -> bool {
        let mut visited = Vec::new();
        self.navigate_direction(NavigationDirection::Left, &mut visited)
    }

    pub fn default_navigation_right(&self) -> bool {
        let mut visited = Vec::new();
        self.navigate_direction(NavigationDirection::Right, &mut visited)
    }

    pub fn default_navigation_cancel(&self) -> bool {
        let mut visited = Vec::new();
        self.navigate_direction(NavigationDirection::Cancel, &mut visited)
    }

    fn navigate_direction(
        &self,
        direction: NavigationDirection,
        visited: &mut Vec<usize>,
    ) -> bool {
        let self_id = (self as *const Self) as usize;
        if visited.contains(&self_id) {
            return false;
        }
        visited.push(self_id);

        let (js_callback, direction_item, reason) = match direction {
            NavigationDirection::Up => (
                &self.up_action,
                self.up_item.as_ref(),
                FocusReason::BacktabFocusReason,
            ),
            NavigationDirection::Down => (
                &self.down_action,
                self.down_item.as_ref(),
                FocusReason::TabFocusReason,
            ),
            NavigationDirection::Left => (
                &self.left_action,
                self.left_item.as_ref(),
                FocusReason::BacktabFocusReason,
            ),
            NavigationDirection::Right => (
                &self.right_action,
                self.right_item.as_ref(),
                FocusReason::TabFocusReason,
            ),
            NavigationDirection::Cancel => (
                &self.cancel_action,
                self.cancel_item.as_ref(),
                FocusReason::BacktabFocusReason,
            ),
        };

        self.default_navigation_generic(js_callback, direction_item, direction, reason, visited)
    }

    fn default_navigation_generic(
        &self,
        js_callback: &JsAction,
        direction_item: Option<&QuickItemHandle>,
        direction: NavigationDirection,
        reason: FocusReason,
        visited: &mut Vec<usize>,
    ) -> bool {
        if js_callback.is_callable() {
            let ret = js_callback.call();
            // If the function returns nothing (non-bool) or true, the action has been handled.
            // Only an explicit `false` continues traversal.
            if !ret.is_bool() || ret.to_bool() {
                return true;
            }
        }

        if let Some(dir_item) = direction_item {
            let (is_visible, is_enabled, next_nav) = {
                let borrowed = dir_item.borrow();
                (
                    borrowed.is_visible(),
                    borrowed.is_enabled(),
                    Rc::clone(&borrowed.navigation),
                )
            };

            let next_id = Rc::as_ptr(&next_nav) as usize;
            if visited.contains(&next_id) {
                return false;
            }

            let next_navigable = next_nav.borrow().get_navigable();
            if is_visible && is_enabled && next_navigable {
                dir_item.borrow_mut().force_active_focus(reason);
                return true;
            }

            return next_nav.borrow().navigate_direction(direction, visited);
        } else if let Some(parent_item) = &self.parent_item {
            let parent_nav = Rc::clone(&parent_item.borrow().navigation);
            let parent_id = Rc::as_ptr(&parent_nav) as usize;
            if visited.contains(&parent_id) {
                return false;
            }
            return parent_nav.borrow().navigate_direction(direction, visited);
        }

        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_signal_emission() {
        let mut nav = NavigationAttached::new();
        assert!(nav.get_navigable());
        assert!(nav.get_parent_item().is_none());
        assert!(nav.get_up_item().is_none());
        assert!(nav.get_down_item().is_none());
        assert!(nav.get_left_item().is_none());
        assert!(nav.get_right_item().is_none());
        assert!(nav.get_cancel_item().is_none());
        assert!(!nav.get_up_action().is_callable());
        assert!(!nav.get_cancel_action().is_callable());

        let observed = Rc::new(RefCell::new(Vec::new()));
        let observed_clone = Rc::clone(&observed);
        nav.connect_signal(move |sig| observed_clone.borrow_mut().push(sig));

        let item = QuickItem::new("target");
        nav.set_navigable(false);
        nav.set_parent_item(Some(Rc::clone(&item)));
        nav.set_up_item(Some(Rc::clone(&item)));
        nav.set_up_action(JsAction::from_fn(|| Some(true)));
        nav.set_down_item(Some(Rc::clone(&item)));
        nav.set_down_action(JsAction::undefined());
        nav.set_left_item(Some(Rc::clone(&item)));
        nav.set_left_action(JsAction::undefined());
        nav.set_right_item(Some(Rc::clone(&item)));
        nav.set_right_action(JsAction::undefined());
        nav.set_cancel_item(Some(item));
        nav.set_cancel_action(JsAction::undefined());

        let expected = vec![
            NavigationSignal::NavigableChanged,
            NavigationSignal::ParentItemChanged,
            NavigationSignal::UpItemChanged,
            NavigationSignal::UpActionChanged,
            NavigationSignal::DownItemChanged,
            NavigationSignal::DownActionChanged,
            NavigationSignal::LeftItemChanged,
            NavigationSignal::LeftActionChanged,
            NavigationSignal::RightItemChanged,
            NavigationSignal::RightActionChanged,
            NavigationSignal::CancelItemChanged,
            NavigationSignal::CancelActionChanged,
        ];
        assert_eq!(*observed.borrow(), expected);
        assert_eq!(nav.take_emitted_signals(), expected);
        assert!(nav.take_emitted_signals().is_empty());
    }

    #[test]
    fn focus_transfer_and_reason() {
        let origin = QuickItem::new("origin");
        let up = QuickItem::new("up");
        let down = QuickItem::new("down");
        let left = QuickItem::new("left");
        let right = QuickItem::new("right");
        let cancel = QuickItem::new("cancel");

        {
            let nav_rc = origin.borrow().nav();
            let mut nav = nav_rc.borrow_mut();
            nav.set_up_item(Some(Rc::clone(&up)));
            nav.set_down_item(Some(Rc::clone(&down)));
            nav.set_left_item(Some(Rc::clone(&left)));
            nav.set_right_item(Some(Rc::clone(&right)));
            nav.set_cancel_item(Some(Rc::clone(&cancel)));
        }

        let nav_rc = origin.borrow().nav();
        let nav = nav_rc.borrow();
        assert!(nav.default_navigation_up());
        assert!(up.borrow().active_focus);
        assert_eq!(up.borrow().focus_reason, Some(FocusReason::BacktabFocusReason));

        assert!(nav.default_navigation_down());
        assert!(down.borrow().active_focus);
        assert_eq!(down.borrow().focus_reason, Some(FocusReason::TabFocusReason));

        assert!(nav.default_navigation_left());
        assert_eq!(left.borrow().focus_reason, Some(FocusReason::BacktabFocusReason));

        assert!(nav.default_navigation_right());
        assert_eq!(right.borrow().focus_reason, Some(FocusReason::TabFocusReason));

        assert!(nav.default_navigation_cancel());
        assert_eq!(cancel.borrow().focus_reason, Some(FocusReason::BacktabFocusReason));
    }

    #[test]
    fn skips_unfocusable_items_falls_back_to_parent_and_guards_cycles() {
        let a = QuickItem::new("a");
        let b = QuickItem::new("b");
        let c = QuickItem::new("c");
        let parent = QuickItem::new("parent");
        let parent_right = QuickItem::new("parent_right");

        // b is disabled, so navigating down from a should skip b and focus c.
        b.borrow_mut().enabled = false;
        a.borrow().nav().borrow_mut().set_down_item(Some(Rc::clone(&b)));
        b.borrow().nav().borrow_mut().set_down_item(Some(Rc::clone(&c)));

        // a has no right_item, so right navigation delegates to parent -> parent_right.
        a.borrow().nav().borrow_mut().set_parent_item(Some(Rc::clone(&parent)));
        parent
            .borrow()
            .nav()
            .borrow_mut()
            .set_right_item(Some(Rc::clone(&parent_right)));

        // Cyclic non-navigable up chain between a and b must terminate cleanly with false.
        a.borrow().nav().borrow_mut().set_navigable(false);
        a.borrow().nav().borrow_mut().set_up_item(Some(Rc::clone(&b)));
        b.borrow().nav().borrow_mut().set_up_item(Some(Rc::clone(&a)));

        let nav_a = a.borrow().nav();
        let nav = nav_a.borrow();
        assert!(nav.default_navigation_down());
        assert!(!b.borrow().active_focus);
        assert!(c.borrow().active_focus);

        assert!(nav.default_navigation_right());
        assert!(parent_right.borrow().active_focus);

        assert!(!nav.default_navigation_up());
    }

    #[test]
    fn js_action_callback_precedence() {
        let origin = QuickItem::new("origin");
        let target = QuickItem::new("target");
        let call_count = Rc::new(RefCell::new(0usize));

        // 1) Undefined / implicit return stops traversal and handles navigation.
        let cc1 = Rc::clone(&call_count);
        origin
            .borrow()
            .nav()
            .borrow_mut()
            .set_up_item(Some(Rc::clone(&target)));
        origin
            .borrow()
            .nav()
            .borrow_mut()
            .set_up_action(JsAction::from_fn(move || {
                *cc1.borrow_mut() += 1;
                None
            }));

        assert!(origin.borrow().nav().borrow().default_navigation_up());
        assert_eq!(*call_count.borrow(), 1);
        assert!(!target.borrow().active_focus);

        // 2) Explicit `false` continues traversal to target.
        let cc2 = Rc::clone(&call_count);
        origin
            .borrow()
            .nav()
            .borrow_mut()
            .set_up_action(JsAction::from_fn(move || {
                *cc2.borrow_mut() += 1;
                Some(false)
            }));

        assert!(origin.borrow().nav().borrow().default_navigation_up());
        assert_eq!(*call_count.borrow(), 2);
        assert!(target.borrow().active_focus);
    }

    #[test]
    fn default_key_and_release_actions() {
        let origin = QuickItem::new("origin");
        let down = QuickItem::new("down");
        origin
            .borrow()
            .nav()
            .borrow_mut()
            .set_down_item(Some(Rc::clone(&down)));

        let nav_rc = origin.borrow().nav();
        let nav = nav_rc.borrow();

        // Already-accepted event is untouched.
        let mut pre_accepted = KeyEvent::press(NavigationKey::Down);
        pre_accepted.accepted = true;
        nav.default_key_action(&mut pre_accepted);
        assert!(!down.borrow().active_focus);

        // Matching down press focuses `down` and marks event accepted.
        let mut press_down = KeyEvent::press(NavigationKey::Down);
        nav.default_key_action(&mut press_down);
        assert!(press_down.accepted);
        assert!(down.borrow().active_focus);

        // Matching directional key release sets accepted = true; cancel release does not.
        let mut rel_left = KeyEvent::release(NavigationKey::Left);
        nav.default_key_release_action(&mut rel_left);
        assert!(rel_left.accepted);

        let mut rel_cancel = KeyEvent::release(NavigationKey::Cancel);
        nav.default_key_release_action(&mut rel_cancel);
        assert!(!rel_cancel.accepted);
    }
}
