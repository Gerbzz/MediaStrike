//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/navigation_history.hpp`
//! (with behavioral fidelity to `navigation_history.cpp`).
//!
//! SPDX-License-Identifier: LGPL-2.1-or-later OR GPL-2.0-or-later
//! Upstream provenance: `videolan/vlc` (`modules/gui/qt/util/navigation_history.hpp`).

use std::collections::BTreeMap;

use crate::prelude::*;

/// Post-navigation action mirroring `NavigationHistory::PostAction`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PostAction {
    #[default]
    Stay,
    Go,
}

/// Focus reason passed to `push`, `previous`, and emitted by `Navigate`,
/// mirroring `Qt::FocusReason`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FocusReason {
    MouseFocusReason,
    TabFocusReason,
    BacktabFocusReason,
    ActiveWindowFocusReason,
    PopupFocusReason,
    ShortcutFocusReason,
    MenuBarFocusReason,
    #[default]
    OtherFocusReason,
    NoFocusReason,
}

/// Dynamic property value stored in a view's property map, mirroring the
/// `QVariant` types handled by `NavigationHistory`.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum PropertyValue {
    #[default]
    Null,
    Bool(bool),
    Int(i64),
    UInt(u64),
    Float(f64),
    String(String),
    StringList(Vec<String>),
    /// Media library item identifier (`MLItemId`).
    ItemId(i64),
    /// Network tree item handle (`NetworkTreeItem`) carrying its validity state.
    NetworkTreeItem { id: String, valid: bool },
    List(Vec<PropertyValue>),
    Map(BTreeMap<String, PropertyValue>),
}

impl PropertyValue {
    /// Checks whether this property value is valid for history restoration,
    /// mirroring `isNodeValid(const QVariant&)` in `navigation_history.cpp`.
    pub fn is_valid(&self) -> bool {
        match self {
            Self::Null
            | Self::Bool(_)
            | Self::Int(_)
            | Self::UInt(_)
            | Self::Float(_)
            | Self::String(_)
            | Self::StringList(_)
            | Self::ItemId(_) => true,
            Self::NetworkTreeItem { valid, .. } => *valid,
            Self::List(items) => items.iter().all(Self::is_valid),
            Self::Map(entries) => entries.values().all(Self::is_valid),
        }
    }
}

impl From<bool> for PropertyValue {
    fn from(v: bool) -> Self {
        Self::Bool(v)
    }
}

impl From<i64> for PropertyValue {
    fn from(v: i64) -> Self {
        Self::Int(v)
    }
}

impl From<u64> for PropertyValue {
    fn from(v: u64) -> Self {
        Self::UInt(v)
    }
}

impl From<f64> for PropertyValue {
    fn from(v: f64) -> Self {
        Self::Float(v)
    }
}

impl From<&str> for PropertyValue {
    fn from(v: &str) -> Self {
        Self::String(v.to_owned())
    }
}

impl From<String> for PropertyValue {
    fn from(v: String) -> Self {
        Self::String(v)
    }
}

impl From<Vec<String>> for PropertyValue {
    fn from(v: Vec<String>) -> Self {
        Self::StringList(v)
    }
}

/// Key-value property bag for a history node, mirroring `QQmlPropertyMap` /
/// `QVariantMap`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PropertyMap {
    entries: BTreeMap<String, PropertyValue>,
}

impl PropertyMap {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, key: impl Into<String>, value: impl Into<PropertyValue>) {
        self.entries.insert(key.into(), value.into());
    }

    pub fn get(&self, key: &str) -> Option<&PropertyValue> {
        self.entries.get(key)
    }

    pub fn remove(&mut self, key: &str) -> Option<PropertyValue> {
        self.entries.remove(key)
    }

    pub fn contains(&self, key: &str) -> bool {
        self.entries.contains_key(key)
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns `true` if every property stored in this map is valid for
    /// navigation restoration, mirroring `isNodeValid(const QQmlPropertyMap&)`.
    pub fn is_node_valid(&self) -> bool {
        self.entries.values().all(PropertyValue::is_valid)
    }
}

impl<K: Into<String>, V: Into<PropertyValue>> FromIterator<(K, V)> for PropertyMap {
    fn from_iter<T: IntoIterator<Item = (K, V)>>(iter: T) -> Self {
        let mut map = Self::new();
        for (k, v) in iter {
            map.insert(k, v);
        }
        map
    }
}

/// A single entry in the navigation stack (`std::pair<QStringList, QQmlPropertyMap>`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HistoryNode {
    pub path: Vec<String>,
    pub properties: PropertyMap,
}

/// Signals emitted by [`NavigationHistory`], mirroring Qt's `signals:` block.
#[derive(Debug, Clone, PartialEq)]
pub enum NavigationSignal {
    Navigate(FocusReason),
    PreviousEmptyChanged(bool),
    ViewPathChanged(Vec<String>),
    ViewPropChanged(PropertyMap),
}

/// View navigation stack with per-view property storage, mirroring
/// `NavigationHistory` (`QML_NAMED_ELEMENT(History)`, `QML_SINGLETON`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NavigationHistory {
    history: Vec<HistoryNode>,
    view_path: Vec<String>,
    signals: Vec<NavigationSignal>,
}

impl NavigationHistory {
    /// Creates an empty `NavigationHistory`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the current history node (`getCurrent`), if any node has been
    /// pushed or updated.
    pub fn get_current(&self) -> Option<&HistoryNode> {
        self.history.last()
    }

    /// Returns `true` when navigating back (`previous`) is not possible
    /// (`m_history.size() <= 1`), mirroring `isPreviousEmpty()`.
    pub fn is_previous_empty(&self) -> bool {
        self.history.len() <= 1
    }

    /// Returns the current view path (`viewPath`).
    pub fn view_path(&self) -> &[String] {
        &self.view_path
    }

    /// Returns a reference to the current view's property map (`viewProp`),
    /// or `None` if history is empty.
    pub fn view_prop(&self) -> Option<&PropertyMap> {
        self.history.last().map(|node| &node.properties)
    }

    /// Returns a mutable reference to the current view's property map so views
    /// can persist state restored upon navigating back.
    pub fn view_prop_mut(&mut self) -> Option<&mut PropertyMap> {
        self.history.last_mut().map(|node| &mut node.properties)
    }

    /// Returns the number of entries currently on the history stack.
    pub fn len(&self) -> usize {
        self.history.len()
    }

    /// Returns `true` if no history nodes have been added yet.
    pub fn is_empty(&self) -> bool {
        self.history.is_empty()
    }

    /// Returns recorded signals emitted so far without draining them.
    pub fn signals(&self) -> &[NavigationSignal] {
        &self.signals
    }

    /// Drains and returns all emitted signals since the last drain.
    pub fn take_signals(&mut self) -> Vec<NavigationSignal> {
        std::mem::take(&mut self.signals)
    }

    /// Prefix-matches `path` against `pattern`, mirroring `NavigationHistory::match`.
    pub fn match_path(path: &[String], pattern: &[String]) -> bool {
        if pattern.len() > path.len() {
            return false;
        }
        path[..pattern.len()] == *pattern
    }

    /// Exact-matches `path` against `pattern`, mirroring `NavigationHistory::exactMatch`.
    pub fn exact_match(path: &[String], pattern: &[String]) -> bool {
        path == pattern
    }

    /// Navigates to a new page with `path`, `properties`, and `focus_reason`.
    ///
    /// Mirrors `NavigationHistory::push(QStringList, const QVariantMap&, Qt::FocusReason)`.
    pub fn push(
        &mut self,
        path: Vec<String>,
        properties: PropertyMap,
        focus_reason: FocusReason,
    ) {
        self.history.push(HistoryNode { path, properties });
        self.update_current();
        if self.history.len() == 2 {
            self.signals
                .push(NavigationSignal::PreviousEmptyChanged(false));
        }
        self.signals.push(NavigationSignal::Navigate(focus_reason));
    }

    /// Navigates to a new page with `path` and an empty property map,
    /// mirroring `NavigationHistory::push(QStringList, Qt::FocusReason)`.
    pub fn push_path(&mut self, path: Vec<String>, focus_reason: FocusReason) {
        self.push(path, PropertyMap::new(), focus_reason);
    }

    /// Modifies the current history path without reloading the page; if history
    /// is empty, creates the initial history node.
    ///
    /// Mirrors `NavigationHistory::update(QStringList)`.
    pub fn update(&mut self, path: Vec<String>) {
        if let Some(last) = self.history.last_mut() {
            last.path = path;
        } else {
            self.history.push(HistoryNode {
                path,
                properties: PropertyMap::new(),
            });
        }
        self.update_current();
    }

    /// Modifies the current history path without reloading the page; if history
    /// is empty, creates the initial history node with `properties`.
    ///
    /// Mirrors `NavigationHistory::update(QStringList, const QVariantMap&)`.
    pub fn update_with_properties(&mut self, path: Vec<String>, properties: PropertyMap) {
        if let Some(last) = self.history.last_mut() {
            last.path = path;
        } else {
            self.history.push(HistoryNode { path, properties });
        }
        self.update_current();
    }

    /// Navigates back to the previous valid page on the stack, skipping any
    /// intermediate nodes whose properties are no longer valid (down to the root
    /// node).
    ///
    /// Mirrors `NavigationHistory::previous(Qt::FocusReason)`.
    pub fn previous(&mut self, reason: FocusReason) {
        if self.history.len() <= 1 {
            return;
        }

        self.history.pop();

        while self.history.len() > 1
            && self
                .history
                .last()
                .is_some_and(|node| !node.properties.is_node_valid())
        {
            self.history.pop();
        }

        if self.history.len() == 1 {
            self.signals
                .push(NavigationSignal::PreviousEmptyChanged(true));
        }

        self.update_current();
        self.signals.push(NavigationSignal::Navigate(reason));
    }

    /// Validates that `history` can be safely resolved via `VlcResult`.
    pub fn try_current(&self) -> VlcResult<&HistoryNode> {
        self.history
            .last()
            .ok_or_else(|| VlcError::NotFound("navigation history is empty".to_owned()))
    }

    fn update_current(&mut self) {
        if let Some(current) = self.history.last() {
            self.view_path = current.path.clone();
            let prop_snapshot = current.properties.clone();
            self.signals
                .push(NavigationSignal::ViewPathChanged(self.view_path.clone()));
            self.signals
                .push(NavigationSignal::ViewPropChanged(prop_snapshot));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn match_and_exact_match_behavior() {
        let p = path(&["mc", "video", "movies"]);
        assert!(NavigationHistory::match_path(&p, &path(&[])));
        assert!(NavigationHistory::match_path(&p, &path(&["mc", "video"])));
        assert!(NavigationHistory::match_path(&p, &p));
        assert!(!NavigationHistory::match_path(
            &p,
            &path(&["mc", "video", "movies", "extra"])
        ));
        assert!(!NavigationHistory::match_path(&p, &path(&["mc", "audio"])));

        assert!(NavigationHistory::exact_match(&p, &p));
        assert!(!NavigationHistory::exact_match(&p, &path(&["mc", "video"])));
        assert!(!NavigationHistory::exact_match(&p, &path(&["mc", "music", "movies"])));
    }

    #[test]
    fn push_update_and_previous_transitions() {
        let mut nav = NavigationHistory::new();
        assert!(nav.is_previous_empty());
        assert!(nav.view_prop().is_none());

        nav.update(path(&["mc", "home"]));
        assert_eq!(nav.view_path(), path(&["mc", "home"]).as_slice());
        assert!(nav.is_previous_empty());
        nav.take_signals();

        let mut props = PropertyMap::new();
        props.insert("baz", "plop");
        nav.push(
            path(&["foo", "bar"]),
            props,
            FocusReason::TabFocusReason,
        );
        assert!(!nav.is_previous_empty());
        assert_eq!(nav.view_path(), path(&["foo", "bar"]).as_slice());
        assert_eq!(
            nav.view_prop().and_then(|m| m.get("baz")),
            Some(&PropertyValue::String("plop".to_owned()))
        );

        let sigs = nav.take_signals();
        assert!(sigs.contains(&NavigationSignal::PreviousEmptyChanged(false)));
        assert!(sigs.contains(&NavigationSignal::Navigate(FocusReason::TabFocusReason)));

        nav.previous(FocusReason::BacktabFocusReason);
        assert!(nav.is_previous_empty());
        assert_eq!(nav.view_path(), path(&["mc", "home"]).as_slice());
        let sigs = nav.take_signals();
        assert!(sigs.contains(&NavigationSignal::PreviousEmptyChanged(true)));
        assert!(sigs.contains(&NavigationSignal::Navigate(FocusReason::BacktabFocusReason)));

        // Calling previous at root is a no-op.
        nav.previous(FocusReason::OtherFocusReason);
        assert!(nav.take_signals().is_empty());
        assert_eq!(nav.len(), 1);
    }

    #[test]
    fn previous_skips_invalid_intermediate_nodes() {
        let mut nav = NavigationHistory::new();
        nav.update(path(&["root"]));

        let mut invalid_props = PropertyMap::new();
        invalid_props.insert(
            "tree",
            PropertyValue::NetworkTreeItem {
                id: "smb://stale".to_owned(),
                valid: false,
            },
        );
        nav.push(
            path(&["network", "stale"]),
            invalid_props,
            FocusReason::MouseFocusReason,
        );
        nav.push_path(path(&["network", "detail"]), FocusReason::MouseFocusReason);

        assert_eq!(nav.len(), 3);
        nav.previous(FocusReason::OtherFocusReason);
        assert_eq!(nav.len(), 1);
        assert_eq!(nav.view_path(), path(&["root"]).as_slice());
        assert!(nav.is_previous_empty());
    }

    #[test]
    fn update_with_properties_and_view_prop_persistence() {
        let mut nav = NavigationHistory::new();
        let mut initial = PropertyMap::new();
        initial.insert("scroll", 42_i64);
        nav.update_with_properties(path(&["music", "albums"]), initial);

        // Mutate current viewProp in place, push another page, then return.
        if let Some(vp) = nav.view_prop_mut() {
            vp.insert("filter", "rock");
        }
        nav.push_path(path(&["music", "artist"]), FocusReason::OtherFocusReason);
        nav.previous(FocusReason::OtherFocusReason);

        let restored = nav.view_prop().expect("root node should exist");
        assert_eq!(restored.get("scroll"), Some(&PropertyValue::Int(42)));
        assert_eq!(
            restored.get("filter"),
            Some(&PropertyValue::String("rock".to_owned()))
        );
        assert_eq!(PostAction::default(), PostAction::Stay);
    }
}
