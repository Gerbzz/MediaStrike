//! Pure-Rust port of `videolan/vlc` `src/modules/modules.c` (builtin and plugin
//! modules management functions).
//!
//! Upstream source: `src/modules/modules.c` (LGPL-2.1-or-later).
//! Copyright (C) 2001-2011 VLC authors and VideoLAN.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Default gettext package domain (`PACKAGE_NAME` fallback in upstream VLC).
pub const PACKAGE_NAME: &str = "vlc";

/// Maximum number of shortcuts per module (`MODULE_SHORTCUT_MAX` in `modules.h`).
pub const MODULE_SHORTCUT_MAX: usize = 20;

/// Thread-safe debug/diagnostic logger mirroring `struct vlc_logger`.
#[derive(Debug, Clone, Default)]
pub struct VlcLogger {
    entries: Arc<Mutex<Vec<String>>>,
}

impl VlcLogger {
    /// Creates an empty logger.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a debug log message (`vlc_debug` / `msg_Dbg`).
    pub fn debug(&self, msg: impl Into<String>) {
        if let Ok(mut guard) = self.entries.lock() {
            guard.push(msg.into());
        }
    }

    /// Returns a snapshot of all logged messages.
    pub fn entries(&self) -> Vec<String> {
        self.entries
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }
}

/// Variable type tag matching `VLC_VAR_*` used in `var_Create`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VarType {
    Void,
    Bool,
    Integer,
    Float,
    String,
    Coords,
}

/// Lightweight VLC object context (`vlc_object_t`) sufficient for module
/// activation, deactivation, variable storage, and object-resource cleanup.
#[derive(Debug, Default)]
pub struct VlcObject {
    /// Logger attached to this object (`obj->logger`).
    pub logger: Option<VlcLogger>,
    /// Whether the current module activation was forced (`obj->force`).
    pub force: bool,
    /// Named object variables (`var_Create` / `var_SetString` / `var_Destroy`).
    pub vars: HashMap<String, VlcValue>,
    /// Registered object-scoped resource labels (`vlc_objres_clear`).
    pub resources: Vec<String>,
}

impl VlcObject {
    /// Creates a new `VlcObject` with an optional logger.
    pub fn new(logger: Option<VlcLogger>) -> Self {
        Self {
            logger,
            force: false,
            vars: HashMap::new(),
            resources: Vec::new(),
        }
    }

    /// Logs a debug message via the object's logger (`msg_Dbg`).
    pub fn msg_dbg(&self, msg: impl Into<String>) {
        if let Some(ref logger) = self.logger {
            logger.debug(msg);
        }
    }

    /// Creates a variable with its default value if not already present (`var_Create`).
    pub fn var_create(&mut self, name: impl Into<String>, var_type: VarType) {
        let default_val = match var_type {
            VarType::Void => VlcValue::Void,
            VarType::Bool => VlcValue::Bool(false),
            VarType::Integer => VlcValue::Int(0),
            VarType::Float => VlcValue::Float(0.0),
            VarType::String => VlcValue::String(String::new()),
            VarType::Coords => VlcValue::Coords { x: 0, y: 0 },
        };
        self.vars.entry(name.into()).or_insert(default_val);
    }

    /// Sets a string variable (`var_SetString`).
    pub fn var_set_string(&mut self, name: impl Into<String>, val: impl Into<String>) {
        self.vars
            .insert(name.into(), VlcValue::String(val.into()));
    }

    /// Retrieves a string variable if present (`var_InheritString` / `var_GetString`).
    pub fn var_inherit_string(&self, name: &str) -> Option<&str> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Destroys a variable (`var_Destroy`).
    pub fn var_destroy(&mut self, name: &str) -> Option<VlcValue> {
        self.vars.remove(name)
    }

    /// Releases all object-scoped resources (`vlc_objres_clear`).
    pub fn objres_clear(&mut self) {
        self.resources.clear();
    }
}

/// Configuration item value (`module_value_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub enum ModuleValue {
    #[default]
    None,
    String(Option<String>),
    Int(i64),
    Float(f32),
}

/// Possible choices for a configuration item (`list` union in `module_config_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ConfigChoiceList {
    #[default]
    None,
    Strings(Vec<String>),
    Ints(Vec<i32>),
}

/// Public configuration item (`struct module_config_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ModuleConfig {
    pub item_type: u8,
    pub subtype: Option<String>,
    pub name: Option<String>,
    pub text: Option<String>,
    pub longtext: Option<String>,
    pub value: ModuleValue,
    pub orig: ModuleValue,
    pub min: ModuleValue,
    pub max: ModuleValue,
    pub list: ConfigChoiceList,
    pub list_text: Vec<String>,
}

/// Internal plugin configuration parameter (`struct vlc_param`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcParam {
    pub owner_id: Option<u64>,
    pub shortname: u8,
    pub internal: bool,
    pub unsaved: bool,
    pub safe: bool,
    pub obsolete: bool,
    pub item: ModuleConfig,
}

/// Plugin configuration table (`plugin->conf`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PluginConfig {
    pub params: Vec<VlcParam>,
    pub count: usize,
    pub booleans: usize,
}

/// Callback invoked to map a plugin into memory (`vlc_plugin_Map`).
pub type PluginMapFn = Arc<dyn Fn(Option<&VlcLogger>) -> VlcResult<()> + Send + Sync>;

/// VLC plugin descriptor (`struct vlc_plugin_t`).
pub struct VlcPlugin {
    /// ID of the first module belonging to this plugin (`plugin->module`).
    pub first_module_id: Option<u64>,
    /// Total number of modules in this plugin.
    pub modules_count: u32,
    /// Gettext translation domain (`textdomain`), if any.
    pub textdomain: Option<String>,
    /// Configuration table.
    pub conf: PluginConfig,
    /// Whether the plugin is currently mapped (`vlc_plugin_Map`).
    mapped: AtomicBool,
    /// Optional dynamic mapping hook.
    map_fn: Option<PluginMapFn>,
}

impl std::fmt::Debug for VlcPlugin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcPlugin")
            .field("first_module_id", &self.first_module_id)
            .field("modules_count", &self.modules_count)
            .field("textdomain", &self.textdomain)
            .field("conf_len", &self.conf.params.len())
            .field("mapped", &self.mapped.load(Ordering::Relaxed))
            .finish()
    }
}

impl Default for VlcPlugin {
    fn default() -> Self {
        Self {
            first_module_id: None,
            modules_count: 0,
            textdomain: None,
            conf: PluginConfig::default(),
            mapped: AtomicBool::new(true),
            map_fn: None,
        }
    }
}

impl VlcPlugin {
    /// Creates a new builtin/already-mapped plugin descriptor.
    pub fn new(first_module_id: Option<u64>, textdomain: Option<String>) -> Self {
        Self {
            first_module_id,
            modules_count: u32::from(first_module_id.is_some()),
            textdomain,
            conf: PluginConfig::default(),
            mapped: AtomicBool::new(true),
            map_fn: None,
        }
    }

    /// Creates a dynamically-mappable plugin descriptor (initially unmapped).
    pub fn dynamic(
        first_module_id: Option<u64>,
        textdomain: Option<String>,
        map_fn: PluginMapFn,
    ) -> Self {
        Self {
            first_module_id,
            modules_count: u32::from(first_module_id.is_some()),
            textdomain,
            conf: PluginConfig::default(),
            mapped: AtomicBool::new(false),
            map_fn: Some(map_fn),
        }
    }

    /// Returns whether the plugin is currently mapped.
    pub fn is_mapped(&self) -> bool {
        self.mapped.load(Ordering::Acquire)
    }

    /// Maps the plugin into memory if not already mapped (`vlc_plugin_Map`).
    pub fn map(&self, log: Option<&VlcLogger>) -> VlcResult<()> {
        if self.is_mapped() {
            return Ok(());
        }
        if let Some(ref hook) = self.map_fn {
            hook(log)?;
        }
        self.mapped.store(true, Ordering::Release);
        Ok(())
    }
}

/// Module activation callback (`pf_activate` / `int (*)(vlc_object_t *)`).
pub type ModuleActivateFn = Arc<dyn Fn(&mut VlcObject) -> VlcResult<()> + Send + Sync>;

/// Module deactivation callback (`vlc_deactivate_cb`).
pub type ModuleDeactivateFn = Arc<dyn Fn(&mut VlcObject) + Send + Sync>;

/// Internal module descriptor (`struct module_t`).
#[derive(Clone)]
pub struct Module {
    /// Unique identifier for comparing module identity (`plugin->module == module`).
    pub id: u64,
    /// Owning plugin (`module->plugin`).
    pub plugin: Arc<VlcPlugin>,
    /// Shortcut names (`pp_shortcuts`, `i_shortcuts`).
    pub shortcuts: Vec<String>,
    /// Short human-friendly name (`psz_shortname`).
    pub shortname: Option<String>,
    /// Long human-friendly name (`psz_longname`).
    pub longname: Option<String>,
    /// Plain help text (`psz_help`).
    pub help: Option<String>,
    /// HTML help text (`psz_help_html`).
    pub help_html: Option<String>,
    /// Capability string (`psz_capability`).
    pub capability: Option<String>,
    /// Capability precedence score (`i_score`).
    pub score: i32,
    /// Symbol name for activation callback.
    pub activate_name: Option<String>,
    /// Symbol name for deactivation callback.
    pub deactivate_name: Option<String>,
    /// Activation callback (`pf_activate`).
    pub activate: Option<ModuleActivateFn>,
    /// Deactivation callback (`deactivate`).
    pub deactivate: Option<ModuleDeactivateFn>,
}

impl std::fmt::Debug for Module {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Module")
            .field("id", &self.id)
            .field("shortcuts", &self.shortcuts)
            .field("shortname", &self.shortname)
            .field("longname", &self.longname)
            .field("capability", &self.capability)
            .field("score", &self.score)
            .field("has_activate", &self.activate.is_some())
            .field("has_deactivate", &self.deactivate.is_some())
            .finish()
    }
}

/// Probe outcome returned by module probing callbacks in `vlc_module_load`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ProbeStatus {
    /// `VLC_SUCCESS`: module initialized successfully; stop probing and return it.
    Success,
    /// `VLC_ETIMEOUT`: probing timed out; abort search without returning a module.
    Timeout,
    /// Any non-success, non-timeout status (`VLC_EGENERIC`, etc.): try next candidate.
    Continue,
}

impl ProbeStatus {
    /// Maps a `VlcResult<()>` to the corresponding `ProbeStatus`.
    pub fn from_result(res: &VlcResult<()>) -> Self {
        match res {
            Ok(()) => Self::Success,
            Err(VlcError::Timeout) => Self::Timeout,
            Err(_) => Self::Continue,
        }
    }
}

/// Result of `vlc_module_match`, containing ordered candidate modules and the
/// count of strictly matched candidates at the front of `modules`.
#[derive(Debug, Clone, Default)]
pub struct ModuleMatchResult {
    pub modules: Vec<Arc<Module>>,
    pub strict_matches: usize,
}

/// In-memory module bank providing `module_list_cap` and `module_list_get`.
#[derive(Debug, Clone, Default)]
pub struct ModuleBank {
    modules: Vec<Arc<Module>>,
}

impl ModuleBank {
    /// Creates an empty module bank.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a module bank pre-populated with modules.
    pub fn from_modules(modules: Vec<Arc<Module>>) -> Self {
        Self { modules }
    }

    /// Registers a module in the bank.
    pub fn register(&mut self, module: Arc<Module>) {
        self.modules.push(module);
    }

    /// Returns all registered modules (`module_list_get`).
    pub fn list_all(&self) -> Vec<Arc<Module>> {
        self.modules.clone()
    }

    /// Returns all modules matching `capability`, sorted by decreasing score
    /// (`module_list_cap` in `modules.h`).
    pub fn list_cap(&self, capability: &str) -> Vec<Arc<Module>> {
        let mut matched: Vec<Arc<Module>> = self
            .modules
            .iter()
            .filter(|m| module_provides(m, capability))
            .cloned()
            .collect();
        matched.sort_by(|a, b| b.score.cmp(&a.score));
        matched
    }
}

/// Checks whether a module implements a capability (`module_provides`).
pub fn module_provides(m: &Module, cap: &str) -> bool {
    module_get_capability(m) == cap
}

/// Gets the internal name of a module (`module_get_object`).
///
/// Returns `"unnamed"` if the module defines no shortcuts.
pub fn module_get_object(m: &Module) -> &str {
    m.shortcuts.first().map(|s| s.as_str()).unwrap_or("unnamed")
}

/// Gets the human-friendly short or long name of a module (`module_get_name`).
pub fn module_get_name(m: &Module, long_name: bool) -> &str {
    if long_name {
        if let Some(ref long) = m.longname {
            return long.as_str();
        }
    }
    if let Some(ref short) = m.shortname {
        return short.as_str();
    }
    module_get_object(m)
}

/// Gets the plain help text for a module (`module_get_help`).
pub fn module_get_help(m: &Module) -> Option<&str> {
    m.help.as_deref()
}

/// Gets the HTML help text for a module (`module_get_help_html`).
pub fn module_get_help_html(m: &Module) -> Option<&str> {
    m.help_html.as_deref()
}

/// Gets the capability string of a module, or `"none"` if unspecified
/// (`module_get_capability`).
pub fn module_get_capability(m: &Module) -> &str {
    m.capability.as_deref().unwrap_or("none")
}

/// Gets the precedence score of a module (`module_get_score`).
pub fn module_get_score(m: &Module) -> i32 {
    m.i_score_compat()
}

impl Module {
    #[inline]
    fn i_score_compat(&self) -> i32 {
        self.score
    }
}

/// Translates a string using the module's text domain (`module_gettext`).
///
/// Without NLS enabled, returns `""` for `None` or empty strings, and `str`
/// unchanged otherwise. Use [`module_gettext_with`] to supply a custom domain
/// translator.
pub fn module_gettext<'a>(_m: &Module, s: Option<&'a str>) -> &'a str {
    match s {
        None | Some("") => "",
        Some(text) => text,
    }
}

/// Translates a string using the module's plugin `textdomain` (falling back to
/// [`PACKAGE_NAME`]) and a caller-provided `dgettext`-style translator function.
pub fn module_gettext_with<F>(m: &Module, s: Option<&str>, translate: F) -> String
where
    F: FnOnce(&str, &str) -> String,
{
    match s {
        None | Some("") => String::new(),
        Some(text) => {
            let domain = m.plugin.textdomain.as_deref().unwrap_or(PACKAGE_NAME);
            translate(domain, text)
        }
    }
}

/// Case-insensitive exact shortcut match (`module_match_name`).
fn module_match_name(m: &Module, name: &str) -> bool {
    m.shortcuts
        .iter()
        .any(|shortcut| shortcut.eq_ignore_ascii_case(name))
}

/// Finds and sorts candidate modules matching `capability` and comma-separated
/// `names` (`vlc_module_match`).
///
/// Mirrors the exact behavior of upstream `vlc_module_match`:
/// - Splits `names` on `,` (skipping consecutive commas).
/// - `"none"` matches nothing further and disables non-strict fallback (`total = 0`).
/// - `"any"` stops processing further names and enables non-strict fallback.
/// - Strictly matched modules come first, followed (when `!strict`) by remaining
///   modules with strictly positive score (`score > 0`) in decreasing score order.
pub fn vlc_module_match(
    bank: &ModuleBank,
    capability: &str,
    names: Option<&str>,
    strict: bool,
) -> ModuleMatchResult {
    let tab = bank.list_cap(capability);
    vlc_module_match_from_list(&tab, names, strict)
}

/// Core matching algorithm operating on an already capability-filtered,
/// score-descending slice of modules.
pub fn vlc_module_match_from_list(
    tab: &[Arc<Module>],
    names: Option<&str>,
    mut strict: bool,
) -> ModuleMatchResult {
    let mut total = tab.len();
    let mut unsorted: Vec<Option<Arc<Module>>> = tab.iter().cloned().map(Some).collect();
    let mut sorted: Vec<Arc<Module>> = Vec::with_capacity(total);

    if let Some(mut rest) = names {
        while !rest.is_empty() {
            let slen = rest.find(',').unwrap_or(rest.len());
            let shortcut = &rest[..slen];
            rest = &rest[slen..];
            rest = rest.trim_start_matches(',');

            // "none" matches nothing and ends the search.
            if shortcut.eq_ignore_ascii_case("none") {
                total = 0;
                break;
            }

            // "any" matches everything with strictly positive score.
            if shortcut.eq_ignore_ascii_case("any") {
                strict = false;
                break;
            }

            for slot in unsorted.iter_mut().take(total) {
                if let Some(cand) = slot.as_ref() {
                    if module_match_name(cand, shortcut) {
                        sorted.push(Arc::clone(cand));
                        *slot = None;
                    }
                }
            }
        }
    }

    let strict_matches = sorted.len();

    if !strict {
        // List remaining modules with strictly positive score.
        for slot in unsorted.into_iter().take(total) {
            if let Some(cand) = slot {
                // Modules are sorted by decreasing score, so there is no point
                // carrying on after the first non-positive score is found.
                if module_get_score(&cand) <= 0 {
                    break;
                }
                sorted.push(cand);
            }
        }
    }

    ModuleMatchResult {
        modules: sorted,
        strict_matches,
    }
}

/// Maps a module's plugin in memory and returns its activation callback on
/// success (`vlc_module_map`).
pub fn vlc_module_map(log: Option<&VlcLogger>, module: &Module) -> Option<ModuleActivateFn> {
    if module.plugin.map(log).is_err() {
        return None;
    }
    module.activate.clone()
}

/// Finds and instantiates the best module of a certain capability (`vlc_module_load`).
pub fn vlc_module_load<F>(
    bank: &ModuleBank,
    log: Option<&VlcLogger>,
    capability: &str,
    name: Option<&str>,
    strict: bool,
    mut probe: F,
) -> Option<Arc<Module>>
where
    F: FnMut(&ModuleActivateFn, bool) -> ProbeStatus,
{
    let effective_name = match name {
        Some(n) if !n.is_empty() => n,
        _ => "any",
    };

    let matched = vlc_module_match(bank, capability, Some(effective_name), strict);
    let total = matched.modules.len();

    if let Some(logger) = log {
        logger.debug(format!(
            "looking for {capability} module matching \"{effective_name}\": {total} candidates"
        ));
    }

    let mut selected: Option<Arc<Module>> = None;

    for (i, cand) in matched.modules.iter().enumerate() {
        let Some(cb) = vlc_module_map(log, cand) else {
            continue;
        };

        let status = probe(&cb, i < matched.strict_matches);
        match status {
            ProbeStatus::Success => {
                if let Some(logger) = log {
                    logger.debug(format!(
                        "using {capability} module \"{}\"",
                        module_get_object(cand)
                    ));
                }
                selected = Some(Arc::clone(cand));
                break;
            }
            ProbeStatus::Timeout => {
                break;
            }
            ProbeStatus::Continue => {}
        }
    }

    if selected.is_none() {
        if let Some(logger) = log {
            logger.debug(format!(
                "no {capability} modules matched with name {effective_name}"
            ));
        }
    }

    selected
}

/// Standard probe helper for `module_need` (`generic_start`).
fn generic_start(func: &ModuleActivateFn, forced: bool, obj: &mut VlcObject) -> ProbeStatus {
    obj.force = forced;
    let res = func(obj);
    if res.is_err() {
        obj.objres_clear();
    }
    ProbeStatus::from_result(&res)
}

/// Loads and activates the best matching module on `obj` (`module_need`).
pub fn module_need(
    bank: &ModuleBank,
    obj: &mut VlcObject,
    cap: &str,
    name: Option<&str>,
    strict: bool,
) -> Option<Arc<Module>> {
    let b_force_backup = obj.force;
    let log = obj.logger.clone();
    let module = vlc_module_load(bank, log.as_ref(), cap, name, strict, |cb, forced| {
        generic_start(cb, forced, obj)
    });

    if let Some(ref m) = module {
        obj.var_create("module-name", VarType::String);
        obj.var_set_string("module-name", module_get_object(m));
    }

    obj.force = b_force_backup;
    module
}

/// Loads and activates a module named by object variable `varname`
/// (`module_need_var` in `vlc_modules.h`).
pub fn module_need_var(
    bank: &ModuleBank,
    obj: &mut VlcObject,
    cap: &str,
    varname: &str,
) -> Option<Arc<Module>> {
    let list = obj.var_inherit_string(varname)?.to_owned();
    module_need(bank, obj, cap, Some(&list), false)
}

/// Deactivates a previously loaded module and clears object resources
/// (`module_unneed`).
pub fn module_unneed(obj: &mut VlcObject, module: &Module) {
    obj.msg_dbg(format!(
        "removing \"{}\" module \"{}\"",
        module_get_capability(module),
        module_get_object(module)
    ));
    obj.var_destroy("module-name");

    if let Some(ref deactivate) = module.deactivate {
        deactivate(obj);
    }

    obj.objres_clear();
}

/// Finds a module by exact primary shortcut name (`module_find`).
///
/// Note: upstream `module_find` performs a case-sensitive `strcmp` against
/// `pp_shortcuts[0]` only.
pub fn module_find(bank: &ModuleBank, name: &str) -> Option<Arc<Module>> {
    bank.modules
        .iter()
        .find(|m| m.shortcuts.first().is_some_and(|primary| primary == name))
        .cloned()
}

/// Checks whether a module with the given primary name exists (`module_exists`).
pub fn module_exists(bank: &ModuleBank, name: &str) -> bool {
    module_find(bank, name).is_some()
}

/// Returns the `"core"` main module if registered (`module_get_main`).
pub fn module_get_main(bank: &ModuleBank) -> Option<Arc<Module>> {
    module_find(bank, "core")
}

/// Checks whether `module` is the `"core"` main module (`module_is_main`).
pub fn module_is_main(module: &Module) -> bool {
    module_get_object(module) == "core"
}

/// Gets the visible (non-internal, non-obsolete) configuration items for `module`
/// (`module_config_get`).
///
/// For backward compatibility with upstream VLC (`plugin->module != module`),
/// returns `None` for non-first modules of a multi-module plugin.
pub fn module_config_get(module: &Module) -> Option<Vec<ModuleConfig>> {
    let plugin = &module.plugin;
    if plugin.first_module_id != Some(module.id) {
        return None;
    }

    let items = plugin
        .conf
        .params
        .iter()
        .filter(|param| !param.internal && !param.obsolete)
        .map(|param| param.item.clone())
        .collect();
    Some(items)
}

/// Releases a configuration table obtained from [`module_config_get`]
/// (`module_config_free`).
pub fn module_config_free(_config: Vec<ModuleConfig>) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_module(
        id: u64,
        plugin: Arc<VlcPlugin>,
        shortcuts: &[&str],
        cap: Option<&str>,
        score: i32,
        activate: Option<ModuleActivateFn>,
        deactivate: Option<ModuleDeactivateFn>,
    ) -> Arc<Module> {
        Arc::new(Module {
            id,
            plugin,
            shortcuts: shortcuts.iter().map(|s| (*s).to_string()).collect(),
            shortname: None,
            longname: None,
            help: None,
            help_html: None,
            capability: cap.map(|s| s.to_string()),
            score,
            activate_name: None,
            deactivate_name: None,
            activate,
            deactivate,
        })
    }

    #[test]
    fn metadata_accessors_and_gettext() {
        let plugin = Arc::new(VlcPlugin::new(Some(1), Some("vlc-test".to_string())));
        let unnamed = make_module(1, Arc::clone(&plugin), &[], None, 10, None, None);
        assert_eq!(module_get_object(&unnamed), "unnamed");
        assert_eq!(module_get_name(&unnamed, false), "unnamed");
        assert_eq!(module_get_name(&unnamed, true), "unnamed");
        assert_eq!(module_get_capability(&unnamed), "none");
        assert!(module_provides(&unnamed, "none"));
        assert_eq!(module_get_score(&unnamed), 10);

        let named = Arc::new(Module {
            id: 2,
            plugin,
            shortcuts: vec!["core".to_string(), "alias".to_string()],
            shortname: Some("CoreShort".to_string()),
            longname: Some("Core Long".to_string()),
            help: Some("Plain help".to_string()),
            help_html: Some("<b>HTML help</b>".to_string()),
            capability: Some("main".to_string()),
            score: 100,
            activate_name: None,
            deactivate_name: None,
            activate: None,
            deactivate: None,
        });

        assert_eq!(module_get_object(&named), "core");
        assert_eq!(module_get_name(&named, false), "CoreShort");
        assert_eq!(module_get_name(&named, true), "Core Long");
        assert_eq!(module_get_help(&named), Some("Plain help"));
        assert_eq!(module_get_help_html(&named), Some("<b>HTML help</b>"));
        assert!(module_provides(&named, "main"));
        assert!(module_is_main(&named));
        assert_eq!(module_gettext(&named, None), "");
        assert_eq!(module_gettext(&named, Some("")), "");
        assert_eq!(module_gettext(&named, Some("Hello")), "Hello");
        assert_eq!(
            module_gettext_with(&named, Some("Hello"), |dom, s| format!("{dom}:{s}")),
            "vlc-test:Hello"
        );
    }

    #[test]
    fn vlc_module_match_strict_any_none_and_score_order() {
        let plugin = Arc::new(VlcPlugin::default());
        let mut bank = ModuleBank::new();
        bank.register(make_module(1, Arc::clone(&plugin), &["alpha", "a1"], Some("video decoder"), 50, None, None));
        bank.register(make_module(2, Arc::clone(&plugin), &["beta"], Some("video decoder"), 90, None, None));
        bank.register(make_module(3, Arc::clone(&plugin), &["zero"], Some("video decoder"), 0, None, None));
        bank.register(make_module(4, Arc::clone(&plugin), &["other"], Some("audio decoder"), 100, None, None));

        // Strict match on two names with extra commas and case-insensitivity.
        let res = vlc_module_match(&bank, "video decoder", Some(",A1,,ZERO,"), true);
        let names: Vec<&str> = res.modules.iter().map(|m| module_get_object(m)).collect();
        assert_eq!(names, vec!["alpha", "zero"]);
        assert_eq!(res.strict_matches, 2);

        // Non-strict with "alpha,any" puts strict match first, then score > 0 only ("beta"), skipping "zero" (score 0).
        let res_any = vlc_module_match(&bank, "video decoder", Some("alpha,any,zero"), true);
        let names_any: Vec<&str> = res_any.modules.iter().map(|m| module_get_object(m)).collect();
        assert_eq!(names_any, vec!["alpha", "beta"]);
        assert_eq!(res_any.strict_matches, 1);

        // "none" disables non-strict fallback as well.
        let res_none = vlc_module_match(&bank, "video decoder", Some("none"), false);
        assert!(res_none.modules.is_empty());
        assert_eq!(res_none.strict_matches, 0);
    }

    #[test]
    fn vlc_module_load_probe_and_timeout() {
        let unmappable = Arc::new(VlcPlugin::dynamic(
            Some(1),
            None,
            Arc::new(|_| Err(VlcError::Io("dlopen failed".into()))),
        ));
        let ok_plugin = Arc::new(VlcPlugin::default());

        let act: ModuleActivateFn = Arc::new(|_| Ok(()));
        let mut bank = ModuleBank::new();
        bank.register(make_module(1, unmappable, &["broken"], Some("access"), 100, Some(Arc::clone(&act)), None));
        bank.register(make_module(2, Arc::clone(&ok_plugin), &["first"], Some("access"), 80, Some(Arc::clone(&act)), None));
        bank.register(make_module(3, Arc::clone(&ok_plugin), &["second"], Some("access"), 40, Some(act), None));

        // Empty name defaults to "any"; "broken" fails map and is skipped; "first" fails probe, "second" succeeds.
        let logger = VlcLogger::new();
        let mut attempts = 0usize;
        let chosen = vlc_module_load(&bank, Some(&logger), "access", Some(""), false, |_, forced| {
            assert!(!forced);
            attempts += 1;
            if attempts == 1 {
                ProbeStatus::Continue
            } else {
                ProbeStatus::Success
            }
        });
        assert_eq!(attempts, 2);
        assert_eq!(chosen.as_deref().map(module_get_object), Some("second"));
        assert!(logger.entries().iter().any(|e| e.contains("using access module \"second\"")));

        // Timeout aborts probing immediately without checking later candidates.
        let mut probed = 0usize;
        let timed_out = vlc_module_load(&bank, Some(&logger), "access", None, false, |_, _| {
            probed += 1;
            ProbeStatus::Timeout
        });
        assert!(timed_out.is_none());
        assert_eq!(probed, 1);
    }

    #[test]
    fn module_need_unneed_force_and_objres() {
        let plugin = Arc::new(VlcPlugin::default());
        let fail_act: ModuleActivateFn = Arc::new(|obj| {
            assert!(obj.force);
            obj.resources.push("temp-res".to_string());
            Err(VlcError::Generic("nope".into()))
        });
        let ok_act: ModuleActivateFn = Arc::new(|obj| {
            assert!(!obj.force);
            obj.resources.push("live-res".to_string());
            Ok(())
        });
        let deact: ModuleDeactivateFn = Arc::new(|obj| {
            obj.var_set_string("deactivated", "yes");
        });

        let mut bank = ModuleBank::new();
        bank.register(make_module(1, Arc::clone(&plugin), &["m1"], Some("filter"), 90, Some(fail_act), None));
        bank.register(make_module(2, Arc::clone(&plugin), &["m2"], Some("filter"), 50, Some(ok_act), Some(deact)));

        let mut obj = VlcObject::new(Some(VlcLogger::new()));
        obj.force = true; // Must be preserved after module_need returns.

        // "m1" is strict match (forced=true) and fails -> clears "temp-res"; "m2" is non-strict (forced=false) and succeeds.
        let loaded = module_need(&bank, &mut obj, "filter", Some("m1"), false).expect("m2 should load");
        assert_eq!(module_get_object(&loaded), "m2");
        assert!(obj.force);
        assert_eq!(obj.var_inherit_string("module-name"), Some("m2"));
        assert_eq!(obj.resources, vec!["live-res".to_string()]);

        module_unneed(&mut obj, &loaded);
        assert_eq!(obj.var_inherit_string("module-name"), None);
        assert_eq!(obj.var_inherit_string("deactivated"), Some("yes"));
        assert!(obj.resources.is_empty());
    }

    #[test]
    fn module_find_and_module_config_get() {
        let mut plugin = VlcPlugin::new(Some(10), None);
        plugin.conf.params = vec![
            VlcParam {
                internal: true,
                item: ModuleConfig { name: Some("hidden".into()), ..Default::default() },
                ..Default::default()
            },
            VlcParam {
                obsolete: true,
                item: ModuleConfig { name: Some("old".into()), ..Default::default() },
                ..Default::default()
            },
            VlcParam {
                item: ModuleConfig { name: Some("visible".into()), ..Default::default() },
                ..Default::default()
            },
        ];
        let plugin = Arc::new(plugin);

        let first = make_module(10, Arc::clone(&plugin), &["Primary", "secondary"], Some("cap"), 10, None, None);
        let second = make_module(11, Arc::clone(&plugin), &["core"], Some("cap"), 5, None, None);

        let mut bank = ModuleBank::new();
        bank.register(Arc::clone(&first));
        bank.register(Arc::clone(&second));

        // module_find is case-sensitive and checks primary shortcut only.
        assert!(module_find(&bank, "primary").is_none());
        assert!(module_find(&bank, "secondary").is_none());
        assert!(module_exists(&bank, "Primary"));
        assert!(module_get_main(&bank).is_some());

        // First module returns only non-internal, non-obsolete config items.
        let cfg = module_config_get(&first).expect("first module should return config");
        assert_eq!(cfg.len(), 1);
        assert_eq!(cfg[0].name.as_deref(), Some("visible"));
        module_config_free(cfg);

        // Non-first module returns None for backward compatibility.
        assert!(module_config_get(&second).is_none());
    }
}
