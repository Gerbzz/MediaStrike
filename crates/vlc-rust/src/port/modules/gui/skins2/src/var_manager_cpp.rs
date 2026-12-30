//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/var_manager.cpp`
//! (and its companion interface `modules/gui/skins2/src/var_manager.hpp`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/src/var_manager.cpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (compatible with upstream VLC licensing)

use std::any::Any;
use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Variable type identifier used by `VarText` in VLC skins2 (`VarText::m_type = "text"`).
pub const VAR_TEXT_TYPE: &str = "text";

/// Abstract base trait for skin variables (ports `class Variable`).
pub trait Variable: fmt::Debug + Send + Sync {
    /// Returns the variable type name (ports `Variable::getType()`).
    fn get_type(&self) -> &str;

    /// Downcast helper for inspecting concrete variable implementations.
    fn as_any(&self) -> &dyn Any;
}

/// Reference-counted variable handle (ports `typedef CountedPtr<Variable> VariablePtr`).
pub type VariablePtr = Arc<dyn Variable>;

/// String variable used for skin tooltip and help text (ports `class VarText`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VarText {
    text: String,
    last_text: String,
    subst_vars: bool,
}

impl VarText {
    /// Creates a new `VarText` (ports `VarText::VarText(intf_thread_t*, bool substVars)`).
    pub fn new(subst_vars: bool) -> Self {
        Self {
            text: String::new(),
            last_text: String::new(),
            subst_vars,
        }
    }

    /// Returns whether `"$X"` variable substitution is enabled.
    pub fn subst_vars(&self) -> bool {
        self.subst_vars
    }

    /// Sets the internal text value (ports `VarText::set`).
    pub fn set(&mut self, text: impl Into<String>) {
        let value = text.into();
        self.text = value.clone();
        self.last_text = value;
    }

    /// Gets the current text value (ports `VarText::get`).
    pub fn get(&self) -> &str {
        &self.last_text
    }

    /// Returns the raw (pre-substitution) text string.
    pub fn raw_text(&self) -> &str {
        &self.text
    }
}

impl Default for VarText {
    fn default() -> Self {
        Self::new(true)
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

/// Minimal interface state owning the per-interface `VarManager` singleton
/// (ports `intf_thread_t` / `intf_sys_t::p_varManager`).
#[derive(Debug, Default)]
pub struct SkinIntfState {
    var_manager: Option<Box<VarManager>>,
}

impl SkinIntfState {
    /// Creates an empty interface state with no initialized `VarManager`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` if a `VarManager` singleton is currently instantiated.
    pub fn has_var_manager(&self) -> bool {
        self.var_manager.is_some()
    }
}

/// Manager for named variables, anonymous variables, constants, tooltip text,
/// and help text within the skins2 interface (ports `class VarManager`).
#[derive(Debug)]
pub struct VarManager {
    /// Tooltip text variable (`substVars = true`).
    tooltip_text: Option<VarText>,
    /// Help text variable (`substVars = false`). Must be dropped last.
    help_text: Option<VarText>,
    /// Map of named registered variables (`m_varMap`).
    var_map: BTreeMap<String, VariablePtr>,
    /// Insertion-reversed list of named variable keys (`m_varList`).
    var_list: VecDeque<String>,
    /// List of anonymous (and retained named) variables (`m_anonVarList`).
    anon_var_list: Vec<VariablePtr>,
    /// Map of constant string values (`m_constMap`).
    const_map: BTreeMap<String, String>,
}

impl VarManager {
    /// Constructs a new `VarManager` (ports `VarManager::VarManager`).
    ///
    /// Initializes `tooltip_text` with variable substitution enabled (`true`)
    /// and `help_text` with variable substitution disabled (`false`).
    pub fn new() -> Self {
        Self {
            tooltip_text: Some(VarText::new(true)),
            help_text: Some(VarText::new(false)),
            var_map: BTreeMap::new(),
            var_list: VecDeque::new(),
            anon_var_list: Vec::new(),
            const_map: BTreeMap::new(),
        }
    }

    /// Lazily initializes and returns the `VarManager` singleton for `intf`
    /// (ports `VarManager::instance`).
    pub fn instance(intf: &mut SkinIntfState) -> &mut VarManager {
        intf.var_manager.get_or_insert_with(|| Box::new(Self::new()))
    }

    /// Destroys the `VarManager` singleton stored in `intf`
    /// (ports `VarManager::destroy`).
    pub fn destroy(intf: &mut SkinIntfState) {
        intf.var_manager = None;
    }

    /// Registers a named variable in the manager (ports `VarManager::registerVar(rcVar, rName)`).
    ///
    /// Mirrors upstream ordering: inserts into `var_map`, prepends `name` to `var_list`
    /// so teardown removes variables in reverse order of registration, and appends
    /// `var` to `anon_var_list`.
    pub fn register_var(&mut self, var: VariablePtr, name: impl Into<String>) {
        let name = name.into();
        self.var_map.insert(name.clone(), Arc::clone(&var));
        self.var_list.push_front(name);
        self.anon_var_list.push(var);
    }

    /// Registers an anonymous variable in the manager (ports `VarManager::registerVar(rcVar)`).
    pub fn register_anon_var(&mut self, var: VariablePtr) {
        self.anon_var_list.push(var);
    }

    /// Looks up a named variable (ports `VarManager::getVar(rName)`).
    /// Returns `None` if no variable with `name` is registered.
    pub fn get_var(&self, name: &str) -> Option<VariablePtr> {
        self.var_map.get(name).map(Arc::clone)
    }

    /// Looks up a named variable and verifies its type string
    /// (ports `VarManager::getVar(rName, rType)`).
    ///
    /// Returns `None` if the variable is missing or its `get_type()` does not match `expected_type`.
    pub fn get_var_typed(&self, name: &str, expected_type: &str) -> Option<VariablePtr> {
        let var = self.var_map.get(name)?;
        if var.get_type() != expected_type {
            None
        } else {
            Some(Arc::clone(var))
        }
    }

    /// Checked variable lookup returning `VlcError::NoVar` if missing.
    pub fn try_get_var(&self, name: &str) -> VlcResult<VariablePtr> {
        self.var_map
            .get(name)
            .map(Arc::clone)
            .ok_or(VlcError::NoVar)
    }

    /// Checked typed variable lookup returning `VlcError::NoVar` if missing
    /// or `VlcError::BadVar` if the variable type does not match `expected_type`.
    pub fn try_get_var_typed(&self, name: &str, expected_type: &str) -> VlcResult<VariablePtr> {
        let var = self.try_get_var(name)?;
        if var.get_type() != expected_type {
            Err(VlcError::BadVar)
        } else {
            Ok(var)
        }
    }

    /// Formats the diagnostic warning message emitted by upstream `VarManager::getVar`
    /// on type mismatch.
    pub fn format_type_mismatch_warning(name: &str, actual_type: &str, expected_type: &str) -> String {
        format!(
            "variable {name} has incorrect type ({actual_type} instead of ({expected_type})"
        )
    }

    /// Returns a reference to the tooltip text variable (ports `VarManager::getTooltipText`).
    pub fn tooltip_text(&self) -> &VarText {
        self.tooltip_text
            .as_ref()
            .expect("tooltip_text is only cleared during Drop")
    }

    /// Returns a mutable reference to the tooltip text variable.
    pub fn tooltip_text_mut(&mut self) -> &mut VarText {
        self.tooltip_text
            .as_mut()
            .expect("tooltip_text is only cleared during Drop")
    }

    /// Returns a reference to the help text variable (ports `VarManager::getHelpText`).
    pub fn help_text(&self) -> &VarText {
        self.help_text
            .as_ref()
            .expect("help_text is only cleared during Drop")
    }

    /// Returns a mutable reference to the help text variable.
    pub fn help_text_mut(&mut self) -> &mut VarText {
        self.help_text
            .as_mut()
            .expect("help_text is only cleared during Drop")
    }

    /// Registers or updates a constant value (ports `VarManager::registerConst`).
    pub fn register_const(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.const_map.insert(name.into(), value.into());
    }

    /// Gets a constant value by name (ports `VarManager::getConst`).
    ///
    /// Matches upstream `std::map::operator[]` semantics by returning an empty string
    /// if the constant name is not present.
    pub fn get_const(&self, name: &str) -> String {
        self.const_map.get(name).cloned().unwrap_or_default()
    }

    /// Returns `Some(&str)` if the constant `name` has been registered, or `None` otherwise.
    pub fn try_get_const(&self, name: &str) -> Option<&str> {
        self.const_map.get(name).map(String::as_str)
    }

    /// Returns the number of distinct named variables currently stored.
    pub fn named_var_count(&self) -> usize {
        self.var_map.len()
    }

    /// Returns the number of entries in the anonymous/retained variable list.
    pub fn anon_var_count(&self) -> usize {
        self.anon_var_list.len()
    }

    /// Returns the number of registered constants.
    pub fn const_count(&self) -> usize {
        self.const_map.len()
    }

    /// Performs the deterministic teardown sequence from `VarManager::~VarManager`:
    /// 1. Remove named variables from `var_map` in reverse order of registration (`var_list`).
    /// 2. Pop anonymous variables from `anon_var_list` from the back.
    /// 3. Drop `tooltip_text`.
    /// 4. Drop `help_text` last.
    fn clear_in_upstream_order(&mut self) {
        while let Some(name) = self.var_list.pop_front() {
            self.var_map.remove(&name);
        }

        while self.anon_var_list.pop().is_some() {}

        self.tooltip_text.take();
        self.help_text.take();
    }
}

impl Default for VarManager {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for VarManager {
    fn drop(&mut self) {
        self.clear_in_upstream_order();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Debug)]
    struct DropRecorderVar {
        label: String,
        var_type: String,
        log: Arc<Mutex<Vec<String>>>,
    }

    impl DropRecorderVar {
        fn new(label: &str, var_type: &str, log: Arc<Mutex<Vec<String>>>) -> Self {
            Self {
                label: label.to_string(),
                var_type: var_type.to_string(),
                log,
            }
        }
    }

    impl Variable for DropRecorderVar {
        fn get_type(&self) -> &str {
            &self.var_type
        }

        fn as_any(&self) -> &dyn Any {
            self
        }
    }

    impl Drop for DropRecorderVar {
        fn drop(&mut self) {
            if let Ok(mut guard) = self.log.lock() {
                guard.push(self.label.clone());
            }
        }
    }

    #[test]
    fn singleton_instance_and_destroy_lifecycle() {
        let mut intf = SkinIntfState::new();
        assert!(!intf.has_var_manager());

        {
            let mgr = VarManager::instance(&mut intf);
            assert!(mgr.tooltip_text().subst_vars());
            assert!(!mgr.help_text().subst_vars());
            mgr.tooltip_text_mut().set("Play $T");
            mgr.help_text_mut().set("Tooltip help");
        }

        assert!(intf.has_var_manager());
        let mgr = VarManager::instance(&mut intf);
        assert_eq!(mgr.tooltip_text().get(), "Play $T");
        assert_eq!(mgr.help_text().get(), "Tooltip help");

        VarManager::destroy(&mut intf);
        assert!(!intf.has_var_manager());
    }

    #[test]
    fn register_and_lookup_named_and_typed_variables() {
        let mut mgr = VarManager::new();
        let mut vt = VarText::new(true);
        vt.set("hello");
        mgr.register_var(Arc::new(vt), "greeting");

        let anon = Arc::new(VarText::new(false));
        mgr.register_anon_var(anon);

        assert_eq!(mgr.named_var_count(), 1);
        assert_eq!(mgr.anon_var_count(), 2);

        let found = mgr.get_var("greeting").expect("greeting should exist");
        assert_eq!(found.get_type(), VAR_TEXT_TYPE);
        assert!(mgr.get_var("missing").is_none());

        let typed = mgr
            .get_var_typed("greeting", VAR_TEXT_TYPE)
            .expect("type should match");
        let downcast = typed
            .as_any()
            .downcast_ref::<VarText>()
            .expect("should downcast to VarText");
        assert_eq!(downcast.get(), "hello");

        assert!(mgr.get_var_typed("greeting", "bool").is_none());
        assert_eq!(mgr.try_get_var("missing").unwrap_err(), VlcError::NoVar);
        assert_eq!(
            mgr.try_get_var_typed("greeting", "bool").unwrap_err(),
            VlcError::BadVar
        );
    }

    #[test]
    fn register_and_get_constants() {
        let mut mgr = VarManager::new();
        assert_eq!(mgr.get_const("nonexistent"), "");
        assert_eq!(mgr.try_get_const("nonexistent"), None);

        mgr.register_const("skin.author", "VideoLAN");
        mgr.register_const("skin.version", "2.0");
        assert_eq!(mgr.const_count(), 2);
        assert_eq!(mgr.get_const("skin.author"), "VideoLAN");
        assert_eq!(mgr.try_get_const("skin.version"), Some("2.0"));

        mgr.register_const("skin.version", "2.1");
        assert_eq!(mgr.get_const("skin.version"), "2.1");
    }

    #[test]
    fn destructor_releases_variables_in_reverse_registration_order() {
        let drop_log = Arc::new(Mutex::new(Vec::new()));
        {
            let mut mgr = VarManager::new();
            mgr.register_var(
                Arc::new(DropRecorderVar::new("first", "custom", Arc::clone(&drop_log))),
                "first",
            );
            mgr.register_var(
                Arc::new(DropRecorderVar::new("second", "custom", Arc::clone(&drop_log))),
                "second",
            );
            mgr.register_anon_var(Arc::new(DropRecorderVar::new(
                "anon_third",
                "custom",
                Arc::clone(&drop_log),
            )));
        }

        let log = drop_log.lock().expect("lock poisoned");
        assert_eq!(*log, vec!["anon_third", "second", "first"]);
    }
}
