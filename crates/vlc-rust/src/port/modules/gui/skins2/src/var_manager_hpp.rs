//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/var_manager.hpp`
//! (with behavioral semantics from `modules/gui/skins2/src/var_manager.cpp`,
//! `modules/gui/skins2/utils/variable.hpp`, and `modules/gui/skins2/utils/var_text.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/src/var_manager.hpp` (~85 LOC)
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Manages named variables, anonymous variables, string constants, tooltip text
//! (`VarText` with `$X` substitution), and help text (`VarText` without substitution)
//! on a per-interface singleton basis (`VarManager::instance` / `VarManager::destroy`).

use std::any::Any;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fmt;
use std::sync::{Arc, Mutex, OnceLock, TryLockError};

use crate::prelude::{VlcError, VlcResult};

/// Opaque skins2 interface thread identifier (`intf_thread_t *`).
///
/// Value `0` represents a null interface pointer.
pub type IntfId = usize;

/// Variable type string for [`VarText`] (`VarText::m_type = "text"`).
pub const VAR_TEXT_TYPE: &str = "text";

/// Base skins2 object metadata (`SkinObject`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkinObject {
    pub intf_id: IntfId,
}

impl SkinObject {
    /// Creates a `SkinObject` bound to `intf_id`.
    pub const fn new(intf_id: IntfId) -> Self {
        Self { intf_id }
    }

    /// Returns the owning interface identifier (`SkinObject::getIntf`).
    pub const fn get_intf(&self) -> IntfId {
        self.intf_id
    }
}

/// Base trait for skins2 variable objects (`Variable` in `utils/variable.hpp`).
pub trait Variable: Send + Sync {
    /// Returns the variable type name (`Variable::getType`).
    fn get_type(&self) -> &str;

    /// Type-erased access for concrete variable downcasting.
    fn as_any(&self) -> &dyn Any;
}

impl fmt::Debug for dyn Variable + '_ {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(var_text) = self.as_any().downcast_ref::<VarText>() {
            return fmt::Debug::fmt(var_text, f);
        }
        f.debug_struct("Variable")
            .field("type", &self.get_type())
            .finish_non_exhaustive()
    }
}

/// Thread-safe reference-counted variable pointer (`VariablePtr` / `CountedPtr<Variable>`).
pub type VariablePtr = Arc<dyn Variable>;

/// Replaces the first `$H` placeholder in `raw` with `help` (single-pass,
/// matching `VarText::get` in `utils/var_text.cpp`).
fn expand_help_placeholder(raw: &str, help: &str) -> String {
    match raw.find("$H") {
        Some(pos) => {
            let mut expanded = String::with_capacity(raw.len() - 2 + help.len());
            expanded.push_str(&raw[..pos]);
            expanded.push_str(help);
            expanded.push_str(&raw[pos + 2..]);
            expanded
        }
        None => raw.to_owned(),
    }
}

/// String variable (`VarText` in `utils/var_text.hpp`).
///
/// When `subst_vars` is `true`, `get` performs single-pass `$H` help-text
/// substitution via the interface's [`VarManager`] if one is registered.
pub struct VarText {
    skin_obj: SkinObject,
    text: Mutex<String>,
    last_text: Mutex<String>,
    subst_vars: bool,
}

impl VarText {
    /// Creates a `VarText` for `intf_id` with configurable `$X` variable substitution.
    pub fn new(intf_id: IntfId, subst_vars: bool) -> Self {
        Self {
            skin_obj: SkinObject::new(intf_id),
            text: Mutex::new(String::new()),
            last_text: Mutex::new(String::new()),
            subst_vars,
        }
    }

    /// Creates a `VarText` with `$X` variable substitution enabled (`substVars = true`).
    pub fn new_default(intf_id: IntfId) -> Self {
        Self::new(intf_id, true)
    }

    /// Returns the owning interface identifier.
    pub const fn intf_id(&self) -> IntfId {
        self.skin_obj.intf_id
    }

    /// Returns whether `$X` variable substitution is enabled.
    pub const fn subst_vars(&self) -> bool {
        self.subst_vars
    }

    /// Sets the internal text (`VarText::set`).
    ///
    /// Returns `true` if the stored text changed, `false` if it was identical.
    pub fn set(&self, text: impl Into<String>) -> bool {
        let new_text = text.into();
        let mut current = self.text.lock().unwrap_or_else(|e| e.into_inner());
        if *current == new_text {
            return false;
        }
        *current = new_text.clone();
        drop(current);

        let mut last = self.last_text.lock().unwrap_or_else(|e| e.into_inner());
        *last = new_text;
        true
    }

    /// Returns the current text (`VarText::get`).
    ///
    /// If `subst_vars` is `false`, returns the raw stored text. If `subst_vars`
    /// is `true`, replaces the first `$H` placeholder with the interface
    /// [`VarManager`]'s help text when a singleton instance is active.
    pub fn get(&self) -> String {
        let raw = self.text.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if !self.subst_vars {
            return raw;
        }
        if raw.contains("$H") {
            if let Some(mgr) = VarManager::existing_instance(self.skin_obj.intf_id) {
                return expand_help_placeholder(&raw, &mgr.get_help_text().get());
            }
        }
        raw
    }

    /// Returns the raw, unsubstituted text stored in this `VarText`.
    pub fn raw_text(&self) -> String {
        self.text.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

impl Variable for VarText {
    fn get_type(&self) -> &str {
        VAR_TEXT_TYPE
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl fmt::Debug for VarText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut s = f.debug_struct("VarText");
        s.field("intf_id", &self.skin_obj.intf_id);
        s.field("subst_vars", &self.subst_vars);
        match self.text.try_lock() {
            Ok(t) => {
                s.field("text", &*t);
            }
            Err(TryLockError::Poisoned(e)) => {
                s.field("text", &*e.into_inner());
            }
            Err(TryLockError::WouldBlock) => {
                s.field("text", &"<locked>");
            }
        }
        s.finish()
    }
}

/// Global registry mapping `IntfId` -> singleton `Arc<VarManager>`.
fn manager_registry() -> &'static Mutex<HashMap<IntfId, Arc<VarManager>>> {
    static REGISTRY: OnceLock<Mutex<HashMap<IntfId, Arc<VarManager>>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

#[derive(Default)]
struct VarManagerState {
    /// Map of named registered variables (`m_varMap`).
    var_map: BTreeMap<String, VariablePtr>,
    /// Front-inserted list of named registered variables (`m_varList`),
    /// enabling destruction in reverse registration order.
    var_list: VecDeque<String>,
    /// List of registered variable references (`m_anonVarList`),
    /// popped from the back on destruction.
    anon_var_list: VecDeque<VariablePtr>,
    /// Map of constant values (`m_constMap`).
    const_map: BTreeMap<String, String>,
}

/// Central skins2 variable and constant manager (`VarManager` in `var_manager.hpp`).
///
/// Field declaration order ensures `state` (all registered named and anonymous
/// variables) is cleared/dropped before `tooltip_text`, and `help_text` is
/// dropped last, matching the upstream `~VarManager()` destruction invariant.
pub struct VarManager {
    skin_obj: SkinObject,
    state: Mutex<VarManagerState>,
    tooltip_text: Arc<VarText>,
    help_text: Arc<VarText>,
}

impl VarManager {
    /// Constructs a standalone `VarManager` for `intf_id` (`VarManager::VarManager`).
    pub fn new(intf_id: IntfId) -> Self {
        Self {
            skin_obj: SkinObject::new(intf_id),
            state: Mutex::new(VarManagerState::default()),
            tooltip_text: Arc::new(VarText::new(intf_id, true)),
            help_text: Arc::new(VarText::new(intf_id, false)),
        }
    }

    /// Gets or creates the singleton `VarManager` for `intf_id` (`VarManager::instance`).
    ///
    /// Returns `None` when `intf_id == 0` (null `intf_thread_t *`).
    pub fn instance(intf_id: IntfId) -> Option<Arc<VarManager>> {
        if intf_id == 0 {
            return None;
        }
        let mut registry = manager_registry().lock().unwrap_or_else(|e| e.into_inner());
        let entry = registry
            .entry(intf_id)
            .or_insert_with(|| Arc::new(Self::new(intf_id)));
        Some(Arc::clone(entry))
    }

    /// Returns an already-registered singleton `VarManager` without creating one.
    fn existing_instance(intf_id: IntfId) -> Option<Arc<VarManager>> {
        if intf_id == 0 {
            return None;
        }
        let registry = manager_registry().lock().unwrap_or_else(|e| e.into_inner());
        registry.get(&intf_id).map(Arc::clone)
    }

    /// Fallible variant of [`VarManager::instance`] returning [`VlcResult`].
    pub fn try_instance(intf_id: IntfId) -> VlcResult<Arc<VarManager>> {
        Self::instance(intf_id).ok_or(VlcError::NoObj)
    }

    /// Destroys the singleton `VarManager` for `intf_id` (`VarManager::destroy`).
    ///
    /// Removes the singleton from the registry and returns `true` if one existed.
    pub fn destroy(intf_id: IntfId) -> bool {
        if intf_id == 0 {
            return false;
        }
        let mut registry = manager_registry().lock().unwrap_or_else(|e| e.into_inner());
        registry.remove(&intf_id).is_some()
    }

    /// Returns the `intf_id` associated with this manager (`SkinObject::getIntf`).
    pub const fn intf_id(&self) -> IntfId {
        self.skin_obj.intf_id
    }

    /// Registers a named variable in the manager (`VarManager::registerVar(rcVar, rName)`).
    ///
    /// Stores the variable in `var_map`, records `name` at the front of `var_list`
    /// for reverse-order teardown, and appends a reference to `anon_var_list`.
    pub fn register_var(&self, var: VariablePtr, name: impl Into<String>) {
        let name = name.into();
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.var_map.insert(name.clone(), Arc::clone(&var));
        state.var_list.push_front(name);
        state.anon_var_list.push_back(var);
    }

    /// Registers an anonymous variable in the manager (`VarManager::registerVar(rcVar)`).
    pub fn register_anon_var(&self, var: VariablePtr) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.anon_var_list.push_back(var);
    }

    /// Gets a registered variable by name (`VarManager::getVar(rName)`).
    ///
    /// Returns `None` if no variable with `name` is registered.
    pub fn get_var(&self, name: &str) -> Option<VariablePtr> {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.var_map.get(name).map(Arc::clone)
    }

    /// Gets a registered variable by name and verifies its type
    /// (`VarManager::getVar(rName, rType)`).
    ///
    /// Returns `None` if not found or if `var.get_type() != expected_type`.
    pub fn get_var_typed(&self, name: &str, expected_type: &str) -> Option<VariablePtr> {
        let var = self.get_var(name)?;
        if var.get_type() == expected_type {
            Some(var)
        } else {
            None
        }
    }

    /// Fallible variant of [`VarManager::get_var_typed`] distinguishing missing
    /// variables ([`VlcError::NoVar`]) from type mismatches ([`VlcError::BadVar`]).
    pub fn try_get_var_typed(&self, name: &str, expected_type: &str) -> VlcResult<VariablePtr> {
        let var = self.get_var(name).ok_or(VlcError::NoVar)?;
        if var.get_type() == expected_type {
            Ok(var)
        } else {
            Err(VlcError::BadVar)
        }
    }

    /// Returns the tooltip text variable (`VarManager::getTooltipText`).
    pub fn get_tooltip_text(&self) -> &VarText {
        &self.tooltip_text
    }

    /// Returns a shared handle to the tooltip text variable.
    pub fn tooltip_text_arc(&self) -> Arc<VarText> {
        Arc::clone(&self.tooltip_text)
    }

    /// Returns the help text variable (`VarManager::getHelpText`).
    pub fn get_help_text(&self) -> &VarText {
        &self.help_text
    }

    /// Returns a shared handle to the help text variable.
    pub fn help_text_arc(&self) -> Arc<VarText> {
        Arc::clone(&self.help_text)
    }

    /// Resolves the tooltip text with `$H` expanded using this manager's own
    /// help text, even for standalone `VarManager` instances not in the registry.
    pub fn resolve_tooltip_text(&self) -> String {
        let raw = self.tooltip_text.raw_text();
        if self.tooltip_text.subst_vars() && raw.contains("$H") {
            return expand_help_placeholder(&raw, &self.help_text.get());
        }
        raw
    }

    /// Registers a constant value (`VarManager::registerConst`).
    pub fn register_const(&self, name: impl Into<String>, value: impl Into<String>) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.const_map.insert(name.into(), value.into());
    }

    /// Gets a constant value by name (`VarManager::getConst`).
    ///
    /// Returns an empty string if `name` has not been registered, matching
    /// `std::map::operator[]` default behavior without mutating the map.
    pub fn get_const(&self, name: &str) -> String {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.const_map.get(name).cloned().unwrap_or_default()
    }

    /// Returns `Some(value)` if constant `name` is registered, or `None` otherwise.
    pub fn find_const(&self, name: &str) -> Option<String> {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.const_map.get(name).cloned()
    }

    /// Returns the number of named variables currently in the map.
    pub fn var_count(&self) -> usize {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .var_map
            .len()
    }

    /// Returns the number of variable references in `anon_var_list`.
    pub fn anon_var_count(&self) -> usize {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .anon_var_list
            .len()
    }

    /// Returns the number of registered constants.
    pub fn const_count(&self) -> usize {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .const_map
            .len()
    }

    /// Returns registered variable names in `var_list` order (most recently registered first).
    pub fn registered_var_names(&self) -> Vec<String> {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .var_list
            .iter()
            .cloned()
            .collect()
    }
}

impl Drop for VarManager {
    fn drop(&mut self) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        // Erase named variables in reverse registration order (front of `var_list`).
        while let Some(name) = state.var_list.pop_front() {
            state.var_map.remove(&name);
        }
        // Drop remaining variable references from the back (`m_anonVarList.pop_back`).
        while state.anon_var_list.pop_back().is_some() {}
        state.const_map.clear();
    }
}

impl fmt::Debug for VarManager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut s = f.debug_struct("VarManager");
        s.field("intf_id", &self.skin_obj.intf_id);
        match self.state.try_lock() {
            Ok(state) => {
                s.field("named_vars", &state.var_map.len());
                s.field("anon_vars", &state.anon_var_list.len());
                s.field("consts", &state.const_map.len());
            }
            Err(TryLockError::Poisoned(e)) => {
                let state = e.into_inner();
                s.field("named_vars", &state.var_map.len());
                s.field("anon_vars", &state.anon_var_list.len());
                s.field("consts", &state.const_map.len());
            }
            Err(TryLockError::WouldBlock) => {
                s.field("state", &"<locked>");
            }
        }
        s.field("tooltip_text", &self.tooltip_text);
        s.field("help_text", &self.help_text);
        s.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DummyVar {
        var_type: &'static str,
        label: String,
        drop_log: Arc<Mutex<Vec<String>>>,
    }

    impl DummyVar {
        fn new(
            var_type: &'static str,
            label: impl Into<String>,
            drop_log: Arc<Mutex<Vec<String>>>,
        ) -> VariablePtr {
            Arc::new(Self {
                var_type,
                label: label.into(),
                drop_log,
            })
        }
    }

    impl Variable for DummyVar {
        fn get_type(&self) -> &str {
            self.var_type
        }

        fn as_any(&self) -> &dyn Any {
            self
        }
    }

    impl Drop for DummyVar {
        fn drop(&mut self) {
            self.drop_log
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(self.label.clone());
        }
    }

    #[test]
    fn singleton_instance_and_destroy_lifecycle() {
        assert!(VarManager::instance(0).is_none());
        assert_eq!(VarManager::try_instance(0).unwrap_err(), VlcError::NoObj);
        assert!(!VarManager::destroy(0));

        let key: IntfId = 0x5641_5201;
        let m1 = VarManager::instance(key).expect("non-zero IntfId creates VarManager");
        let m2 = VarManager::instance(key).expect("same IntfId returns existing singleton");
        assert!(Arc::ptr_eq(&m1, &m2));
        assert_eq!(m1.intf_id(), key);

        assert!(VarManager::destroy(key));
        assert!(!VarManager::destroy(key));
    }

    #[test]
    fn register_get_and_type_checked_variables() {
        let mgr = VarManager::new(10);
        let drop_log = Arc::new(Mutex::new(Vec::new()));

        let v_pct = DummyVar::new("percent", "volume", Arc::clone(&drop_log));
        let v_txt = Arc::new(VarText::new(10, false));
        v_txt.set("Track 1");

        mgr.register_var(v_pct, "volume");
        mgr.register_var(v_txt, "title");
        mgr.register_anon_var(DummyVar::new("bool", "anon_playing", Arc::clone(&drop_log)));

        assert_eq!(mgr.var_count(), 2);
        assert_eq!(mgr.anon_var_count(), 3);
        assert_eq!(mgr.registered_var_names(), vec!["title", "volume"]);

        let got_vol = mgr.get_var("volume").expect("volume exists");
        assert_eq!(got_vol.get_type(), "percent");
        assert!(mgr.get_var("missing").is_none());

        assert!(mgr.get_var_typed("volume", "percent").is_some());
        assert!(mgr.get_var_typed("volume", "text").is_none());
        assert_eq!(
            mgr.try_get_var_typed("volume", "text").unwrap_err(),
            VlcError::BadVar
        );
        assert_eq!(
            mgr.try_get_var_typed("missing", "text").unwrap_err(),
            VlcError::NoVar
        );

        let title_var = mgr
            .get_var_typed("title", VAR_TEXT_TYPE)
            .expect("title is VarText");
        let title_text = title_var
            .as_any()
            .downcast_ref::<VarText>()
            .expect("downcasts to VarText");
        assert_eq!(title_text.get(), "Track 1");
    }

    #[test]
    fn reverse_order_destruction_on_drop() {
        let drop_log = Arc::new(Mutex::new(Vec::new()));
        {
            let mgr = VarManager::new(11);
            mgr.register_var(DummyVar::new("t", "first", Arc::clone(&drop_log)), "a");
            mgr.register_var(DummyVar::new("t", "second", Arc::clone(&drop_log)), "b");
            mgr.register_anon_var(DummyVar::new("t", "third", Arc::clone(&drop_log)));
        }
        assert_eq!(
            *drop_log.lock().unwrap(),
            vec!["third", "second", "first"]
        );
    }

    #[test]
    fn constants_and_tooltip_help_text_substitution() {
        let key: IntfId = 0x5641_5202;
        let mgr = VarManager::instance(key).expect("singleton created");

        mgr.register_const("skin_author", "VideoLAN");
        mgr.register_const("empty_const", "");
        assert_eq!(mgr.const_count(), 2);
        assert_eq!(mgr.get_const("skin_author"), "VideoLAN");
        assert_eq!(mgr.get_const("undefined_const"), "");
        assert_eq!(mgr.find_const("empty_const"), Some(String::new()));
        assert_eq!(mgr.find_const("undefined_const"), None);

        assert!(!mgr.get_help_text().subst_vars());
        assert!(mgr.get_tooltip_text().subst_vars());

        // Help text does not substitute $H, avoiding recursion.
        mgr.get_help_text().set("Play media ($H)");
        mgr.get_tooltip_text().set("Action: $H / $H");
        assert_eq!(mgr.get_help_text().get(), "Play media ($H)");
        // Only the first $H occurrence is substituted, matching var_text.cpp.
        assert_eq!(mgr.get_tooltip_text().get(), "Action: Play media ($H) / $H");
        assert_eq!(
            mgr.resolve_tooltip_text(),
            "Action: Play media ($H) / $H"
        );

        assert!(VarManager::destroy(key));
    }
}
