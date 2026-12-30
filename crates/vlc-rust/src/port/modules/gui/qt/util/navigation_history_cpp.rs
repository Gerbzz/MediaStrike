//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/navigation_history.cpp`
//! (with companion declarations from `modules/gui/qt/util/navigation_history.hpp`).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/gui/qt/util/navigation_history.cpp`
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later (VLC media player)
//!
//! Implements QML/Qt view navigation history tracking:
//! - Stack of `(view_path, properties)` entries
//! - Recursive validation of node property values (`is_node_valid`) so stale
//!   network tree items are skipped when navigating backward
//! - Prefix (`match_path`) and exact (`exact_match`) path matching helpers
//! - Event emission mirroring Qt signals (`Navigate`, `PreviousEmptyChanged`,
//!   `ViewPathChanged`, `ViewPropChanged`)

use std::collections::BTreeMap;

use crate::prelude::*;

/// Invalid medialibrary item identifier sentinel (`INVALID_MLITEMID_ID`).
pub const INVALID_ML_ITEM_ID: i64 = 0;

/// Post-navigation action mirroring `NavigationHistory::PostAction`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PostAction {
    #[default]
    Stay,
    Go,
}

/// Focus transition reason mirroring `Qt::FocusReason`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FocusReason {
    Mouse,
    Tab,
    Backtab,
    ActiveWindow,
    Popup,
    Shortcut,
    MenuBar,
    #[default]
    Other,
    NoFocus,
}

/// Medialibrary parent type mirroring `vlc_ml_parent_type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlParentType {
    #[default]
    Unknown,
    Album,
    Artist,
    Show,
    Genre,
    Group,
    Folder,
    Playlist,
}

/// Medialibrary item identifier mirroring `MLItemId`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MlItemId {
    pub id: i64,
    pub parent_type: MlParentType,
}

impl MlItemId {
    /// Creates a new `MlItemId`.
    pub const fn new(id: i64, parent_type: MlParentType) -> Self {
        Self { id, parent_type }
    }

    /// Returns `true` when `id != INVALID_ML_ITEM_ID`.
    pub const fn is_valid(self) -> bool {
        self.id != INVALID_ML_ITEM_ID
    }

    /// Returns `true` when `parent_type != MlParentType::Unknown`.
    pub const fn has_parent(self) -> bool {
        !matches!(self.parent_type, MlParentType::Unknown)
    }
}

/// Network media tree item handle mirroring `NetworkTreeItem`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct NetworkTreeItem {
    pub has_tree: bool,
    pub valid: bool,
    pub label: String,
}

impl NetworkTreeItem {
    /// Creates a new `NetworkTreeItem`.
    pub fn new(has_tree: bool, valid: bool, label: impl Into<String>) -> Self {
        Self {
            has_tree,
            valid,
            label: label.into(),
        }
    }

    /// Mirrors `NetworkTreeItem::isValid()`.
    pub fn is_valid(&self) -> bool {
        self.has_tree && self.valid
    }
}

/// Typed property value mirroring the `QVariant` types accepted by
/// `NavigationHistory`'s `isNodeValid`.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum HistoryValue {
    #[default]
    Null,
    Bool(bool),
    Int(i64),
    UInt(u64),
    String(String),
    StringList(Vec<String>),
    MlItemId(MlItemId),
    NetworkTreeItem(NetworkTreeItem),
    List(Vec<HistoryValue>),
    Map(BTreeMap<String, HistoryValue>),
    /// Any unsupported `QVariant` payload, which fails `is_node_valid`.
    Unsupported(String),
}

impl From<VlcValue> for HistoryValue {
    fn from(value: VlcValue) -> Self {
        match value {
            VlcValue::Bool(v) => Self::Bool(v),
            VlcValue::Int(v) => Self::Int(v),
            VlcValue::Float(v) => Self::Unsupported(format!("float:{v}")),
            VlcValue::String(v) => Self::String(v),
            VlcValue::Coords { x, y } => Self::Unsupported(format!("coords:{x},{y}")),
            VlcValue::Void => Self::Null,
        }
    }
}

/// Property map mirroring `QQmlPropertyMap` / `QVariantMap`.
pub type PropertyMap = BTreeMap<String, HistoryValue>;

/// Single navigation history frame `(path, properties)`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HistoryEntry {
    pub path: Vec<String>,
    pub properties: PropertyMap,
}

impl HistoryEntry {
    /// Creates a history entry from a view path and property map.
    pub fn new(path: Vec<String>, properties: PropertyMap) -> Self {
        Self { path, properties }
    }
}

/// Signals emitted by `NavigationHistory` during state transitions.
#[derive(Debug, Clone, PartialEq)]
pub enum NavigationEvent {
    /// Emitted when navigation completes (`navigate(Qt::FocusReason)`).
    Navigate(FocusReason),
    /// Emitted when `is_previous_empty()` transitions (`previousEmptyChanged(bool)`).
    PreviousEmptyChanged(bool),
    /// Emitted when the active view path updates (`viewPathChanged(QStringList)`).
    ViewPathChanged(Vec<String>),
    /// Emitted when the active view property map updates (`viewPropChanged(QQmlPropertyMap*)`).
    ViewPropChanged(PropertyMap),
}

/// Validates a single `HistoryValue` node (`static bool isNodeValid(const QVariant&)`).
pub fn is_node_valid(value: &HistoryValue) -> bool {
    match value {
        HistoryValue::StringList(_)
        | HistoryValue::String(_)
        | HistoryValue::UInt(_)
        | HistoryValue::Int(_)
        | HistoryValue::Bool(_)
        | HistoryValue::MlItemId(_)
        | HistoryValue::Null => true,
        HistoryValue::List(items) => items.iter().all(is_node_valid),
        HistoryValue::NetworkTreeItem(item) => item.is_valid(),
        HistoryValue::Map(map) => map.values().all(is_node_valid),
        HistoryValue::Unsupported(_) => false,
    }
}

/// Validates every value in a `PropertyMap` (`static bool isNodeValid(const QQmlPropertyMap&)`).
pub fn is_property_map_valid(map: &PropertyMap) -> bool {
    map.values().all(is_node_valid)
}

/// Validates a `HistoryValue` node and returns a `VlcResult<()>` diagnostic on failure.
pub fn validate_node(value: &HistoryValue) -> VlcResult<()> {
    if is_node_valid(value) {
        Ok(())
    } else {
        Err(VlcError::InvalidArg(
            "navigation history node contains invalid or stale entry".to_string(),
        ))
    }
}

/// QML-facing navigation history stack (`NavigationHistory`).
#[derive(Debug, Clone, Default)]
pub struct NavigationHistory {
    history: Vec<HistoryEntry>,
    view_path: Vec<String>,
    events: Vec<NavigationEvent>,
}

impl NavigationHistory {
    /// Creates an empty `NavigationHistory`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` when there is at most one entry in the history stack
    /// (`m_history.size() <= 1`).
    pub fn is_previous_empty(&self) -> bool {
        self.history.len() <= 1
    }

    /// Returns the number of entries currently in the history stack.
    pub fn history_len(&self) -> usize {
        self.history.len()
    }

    /// Pushes a new path with explicit properties onto the history stack and
    /// emits navigation signals.
    pub fn push_with_props(
        &mut self,
        path: Vec<String>,
        properties: PropertyMap,
        focus_reason: FocusReason,
    ) {
        self.history.push(HistoryEntry::new(path, properties));
        self.update_current();

        if self.history.len() == 2 {
            self.events
                .push(NavigationEvent::PreviousEmptyChanged(false));
        }

        self.events.push(NavigationEvent::Navigate(focus_reason));
    }

    /// Pushes a new path with an empty property map onto the history stack and
    /// emits navigation signals.
    pub fn push(&mut self, path: Vec<String>, focus_reason: FocusReason) {
        self.push_with_props(path, PropertyMap::new(), focus_reason);
    }

    /// Convenience wrapper using `FocusReason::Other`.
    pub fn push_default(&mut self, path: Vec<String>) {
        self.push(path, FocusReason::Other);
    }

    /// Modifies the current history path without reloading or emitting `navigate`.
    /// Creates the initial node if the stack is empty.
    pub fn update(&mut self, path: Vec<String>) {
        if let Some(last) = self.history.last_mut() {
            last.path = path;
        } else {
            self.history.push(HistoryEntry::new(path, PropertyMap::new()));
        }
        self.update_current();
    }

    /// Modifies the current history path, or initializes the initial node with
    /// `properties` when the history stack is empty (matching upstream behavior).
    pub fn update_with_props(&mut self, path: Vec<String>, properties: PropertyMap) {
        if let Some(last) = self.history.last_mut() {
            last.path = path;
        } else {
            self.history.push(HistoryEntry::new(path, properties));
        }
        self.update_current();
    }

    /// Navigates back to the previous valid entry in the history stack.
    /// Does nothing if there is no previous entry (`history.len() <= 1`).
    pub fn previous(&mut self, reason: FocusReason) {
        if self.history.len() <= 1 {
            return;
        }

        self.history.pop();

        while let Some(back) = self.history.last() {
            if is_property_map_valid(&back.properties) || self.history.len() == 1 {
                break;
            }
            self.history.pop();
        }

        if self.history.len() == 1 {
            self.events
                .push(NavigationEvent::PreviousEmptyChanged(true));
        }

        self.update_current();
        self.events.push(NavigationEvent::Navigate(reason));
    }

    /// Checked variant of [`Self::previous`] returning `Err(VlcError::NotFound)`
    /// when there is no previous history entry.
    pub fn try_previous(&mut self, reason: FocusReason) -> VlcResult<()> {
        if self.history.len() <= 1 {
            return Err(VlcError::NotFound(
                "no previous entry in navigation history".to_string(),
            ));
        }
        self.previous(reason);
        Ok(())
    }

    fn update_current(&mut self) {
        let Some(last) = self.history.last() else {
            return;
        };
        self.view_path = last.path.clone();
        self.events
            .push(NavigationEvent::ViewPathChanged(self.view_path.clone()));
        self.events
            .push(NavigationEvent::ViewPropChanged(last.properties.clone()));
    }

    /// Returns the current view path (`NavigationHistory::viewPath`).
    pub fn view_path(&self) -> &[String] {
        &self.view_path
    }

    /// Returns the current view's property map (`NavigationHistory::viewProp`).
    pub fn view_prop(&self) -> Option<&PropertyMap> {
        self.history.last().map(|entry| &entry.properties)
    }

    /// Returns mutable access to the current view's property map so views can
    /// persist state restored when navigating back.
    pub fn view_prop_mut(&mut self) -> Option<&mut PropertyMap> {
        self.history.last_mut().map(|entry| &mut entry.properties)
    }

    /// Returns recorded navigation events without clearing them.
    pub fn events(&self) -> &[NavigationEvent] {
        &self.events
    }

    /// Drains and returns all recorded navigation events in emission order.
    pub fn drain_events(&mut self) -> Vec<NavigationEvent> {
        std::mem::take(&mut self.events)
    }

    /// Returns `true` if `pattern` is a prefix of `path`
    /// (`NavigationHistory::match`).
    pub fn match_path<S: AsRef<str>, P: AsRef<str>>(path: &[S], pattern: &[P]) -> bool {
        if pattern.len() > path.len() {
            return false;
        }
        path.iter()
            .zip(pattern.iter())
            .all(|(a, b)| a.as_ref() == b.as_ref())
    }

    /// Returns `true` if `pattern` equals `path` element-for-element
    /// (`NavigationHistory::exactMatch`).
    pub fn exact_match<S: AsRef<str>, P: AsRef<str>>(path: &[S], pattern: &[P]) -> bool {
        if pattern.len() != path.len() {
            return false;
        }
        path.iter()
            .zip(pattern.iter())
            .all(|(a, b)| a.as_ref() == b.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn push_update_and_previous_empty_transitions() {
        let mut hist = NavigationHistory::new();
        assert!(hist.is_previous_empty());
        assert!(hist.view_prop().is_none());

        let mut initial_props = PropertyMap::new();
        initial_props.insert("tab".into(), HistoryValue::String("video".into()));
        hist.update_with_props(path(&["mc", "video"]), initial_props);
        assert!(hist.is_previous_empty());
        assert_eq!(hist.view_path(), path(&["mc", "video"]).as_slice());
        assert_eq!(
            hist.view_prop().and_then(|p| p.get("tab")),
            Some(&HistoryValue::String("video".into()))
        );
        hist.drain_events();

        let mut push_props = PropertyMap::new();
        push_props.insert("baz".into(), HistoryValue::String("plop".into()));
        hist.push_with_props(path(&["foo", "bar"]), push_props, FocusReason::Tab);
        assert!(!hist.is_previous_empty());
        assert_eq!(hist.view_path(), path(&["foo", "bar"]).as_slice());

        let events = hist.drain_events();
        assert!(events.contains(&NavigationEvent::PreviousEmptyChanged(false)));
        assert!(events.contains(&NavigationEvent::Navigate(FocusReason::Tab)));

        // Calling update when non-empty updates path while keeping existing props.
        hist.update_with_props(path(&["foo", "updated"]), PropertyMap::new());
        assert_eq!(hist.view_path(), path(&["foo", "updated"]).as_slice());
        assert_eq!(
            hist.view_prop().and_then(|p| p.get("baz")),
            Some(&HistoryValue::String("plop".into()))
        );

        hist.previous(FocusReason::Backtab);
        assert!(hist.is_previous_empty());
        assert_eq!(hist.view_path(), path(&["mc", "video"]).as_slice());
        let back_events = hist.drain_events();
        assert!(back_events.contains(&NavigationEvent::PreviousEmptyChanged(true)));
        assert!(back_events.contains(&NavigationEvent::Navigate(FocusReason::Backtab)));
    }

    #[test]
    fn previous_skips_invalid_nodes_and_preserves_root() {
        let mut hist = NavigationHistory::new();
        hist.push_default(path(&["root"]));

        let mut invalid_nested_props = PropertyMap::new();
        invalid_nested_props.insert(
            "tree".into(),
            HistoryValue::List(vec![HistoryValue::NetworkTreeItem(NetworkTreeItem::new(
                true,
                false,
                "disconnected-smb",
            ))]),
        );
        hist.push_with_props(path(&["network", "share"]), invalid_nested_props, FocusReason::Other);

        let mut valid_props = PropertyMap::new();
        valid_props.insert(
            "id".into(),
            HistoryValue::MlItemId(MlItemId::new(42, MlParentType::Album)),
        );
        hist.push_with_props(path(&["network", "share", "folder"]), valid_props, FocusReason::Mouse);
        assert_eq!(hist.history_len(), 3);

        hist.previous(FocusReason::Other);
        // Should skip ["network", "share"] because its nested NetworkTreeItem is invalid.
        assert_eq!(hist.history_len(), 1);
        assert!(hist.is_previous_empty());
        assert_eq!(hist.view_path(), path(&["root"]).as_slice());
        assert!(hist.try_previous(FocusReason::Other).is_err());
    }

    #[test]
    fn node_validation_and_path_matching() {
        let mut map = BTreeMap::new();
        map.insert("ok".into(), HistoryValue::UInt(7));
        map.insert("null".into(), HistoryValue::Null);
        assert!(validate_node(&HistoryValue::Map(map.clone())).is_ok());

        map.insert("bad".into(), HistoryValue::from(VlcValue::Float(1.5)));
        assert!(validate_node(&HistoryValue::Map(map)).is_err());

        let p = path(&["mc", "music", "artists"]);
        assert!(NavigationHistory::match_path(&p, &["mc", "music"]));
        assert!(!NavigationHistory::match_path(&p, &["mc", "video"]));
        assert!(!NavigationHistory::match_path(&["mc"], &["mc", "music"]));
        assert!(NavigationHistory::exact_match(&p, &["mc", "music", "artists"]));
        assert!(!NavigationHistory::exact_match(&p, &["mc", "music"]));
    }
}
