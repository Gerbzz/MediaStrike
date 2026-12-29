//! Pure-Rust port of `videolan/vlc` `include/vlc_modules.h` (Module descriptor and load functions).
//!
//! Upstream source: `include/vlc_modules.h` (~254 LOC)
//! Copyright (C) 2001-2011 VLC authors and VideoLAN (Samuel Hocevar <sam@zoy.org>).
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::{Arc, Mutex, RwLock};

use crate::prelude::*;

/// Default capability string returned when a module specifies no capability.
pub const MODULE_CAPABILITY_NONE: &str = "none";

/// Internal object name of the core/main VLC module.
pub const MODULE_CORE_NAME: &str = "core";

/// Wildcard shortcut name enabling non-strict fallback to all positive-score modules.
pub const MODULE_WILDCARD_ANY: &str = "any";

/// Log severity levels used by module loading diagnostics (`struct vlc_logger`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ModuleLogLevel {
    Error,
    Warning,
    Info,
    Debug,
}

/// Abstract logger interface mirroring `struct vlc_logger` passed to `vlc_module_map` and
/// `vlc_module_load`.
pub trait VlcLogger: Send + Sync {
    fn log(&self, level: ModuleLogLevel, message: &str);
}

/// No-op logger used when diagnostics are ignored (`NULL` logger in C).
#[derive(Debug, Default, Copy, Clone)]
pub struct NullLogger;

impl VlcLogger for NullLogger {
    fn log(&self, _level: ModuleLogLevel, _message: &str) {}
}

/// In-memory logger that captures module loading messages for inspection and testing.
#[derive(Debug, Default)]
pub struct VecLogger {
    entries: Mutex<Vec<(ModuleLogLevel, String)>>,
}

impl VecLogger {
    /// Creates an empty log buffer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a snapshot of all recorded log messages.
    pub fn entries(&self) -> Vec<(ModuleLogLevel, String)> {
        match self.entries.lock() {
            Ok(guard) => guard.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }
}

impl VlcLogger for VecLogger {
    fn log(&self, level: ModuleLogLevel, message: &str) {
        let mut guard = match self.entries.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.push((level, message.to_owned()));
    }
}

/// Configuration item category/type (`module_config_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ModuleConfigKind {
    Category,
    Subcategory,
    Section,
    Bool,
    Int,
    Float,
    String,
    Password,
    File,
    Directory,
    Key,
    Font,
}

/// Single configuration item descriptor for a module (`module_config_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleConfigItem {
    pub kind: ModuleConfigKind,
    pub name: String,
    pub short_text: Option<String>,
    pub long_text: Option<String>,
    pub value: VlcValue,
    pub min_int: Option<i64>,
    pub max_int: Option<i64>,
    pub min_float: Option<f32>,
    pub max_float: Option<f32>,
    pub choices: Vec<(VlcValue, String)>,
    pub advanced: bool,
}

impl ModuleConfigItem {
    /// Creates a new configuration item with a default value.
    pub fn new(kind: ModuleConfigKind, name: impl Into<String>, value: VlcValue) -> Self {
        Self {
            kind,
            name: name.into(),
            short_text: None,
            long_text: None,
            value,
            min_int: None,
            max_int: None,
            min_float: None,
            max_float: None,
            choices: Vec::new(),
            advanced: false,
        }
    }

    /// Attaches short and optional long descriptive labels.
    pub fn with_text(
        mut self,
        short_text: impl Into<String>,
        long_text: Option<String>,
    ) -> Self {
        self.short_text = Some(short_text.into());
        self.long_text = long_text;
        self
    }

    /// Marks this option as advanced.
    pub fn with_advanced(mut self, advanced: bool) -> Self {
        self.advanced = advanced;
        self
    }
}

/// Activation callback signature corresponding to `vlc_activate_t`.
pub type ModuleActivateFn = Arc<dyn Fn(&mut VlcObject, bool) -> VlcResult<()> + Send + Sync>;

/// Optional deactivation callback invoked by `module_unneed`.
pub type ModuleDeactivateFn = Arc<dyn Fn(&mut VlcObject) + Send + Sync>;

/// Lazy loader callback invoked by `vlc_module_map` when a module is not yet mapped.
pub type ModuleMapFn = Arc<dyn Fn() -> VlcResult<ModuleEntryPoint> + Send + Sync>;

/// Optional gettext-style translation hook (`(text_domain, msgid) -> Option<translated>`).
pub type TextTranslatorFn = Arc<dyn Fn(&str, &str) -> Option<String> + Send + Sync>;

/// Mapped entry point returned by `vlc_module_map`.
#[derive(Clone)]
pub struct ModuleEntryPoint {
    pub activate: ModuleActivateFn,
    pub deactivate: Option<ModuleDeactivateFn>,
}

impl ModuleEntryPoint {
    /// Constructs an entry point with an activation callback and optional deactivation hook.
    pub fn new(
        activate: ModuleActivateFn,
        deactivate: Option<ModuleDeactivateFn>,
    ) -> Self {
        Self {
            activate,
            deactivate,
        }
    }
}

impl fmt::Debug for ModuleEntryPoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ModuleEntryPoint")
            .field("has_deactivate", &self.deactivate.is_some())
            .finish()
    }
}

/// Lightweight VLC object context (`vlc_object_t`) carrying inherited variables and active
/// module bindings for `module_need`, `module_need_var`, and `module_unneed`.
#[derive(Debug, Default, Clone)]
pub struct VlcObject {
    pub name: String,
    pub vars: HashMap<String, VlcValue>,
    pub active_modules: Vec<String>,
}

impl VlcObject {
    /// Creates a named VLC object context.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            vars: HashMap::new(),
            active_modules: Vec::new(),
        }
    }

    /// Sets or overrides a variable on this object.
    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    /// Retrieves a string variable (`var_InheritString` semantics).
    pub fn inherit_string(&self, varname: &str) -> Option<&str> {
        match self.vars.get(varname) {
            Some(VlcValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }
}

/// Descriptor for a VLC plugin or core module (`module_t`).
#[derive(Clone)]
pub struct VlcModule {
    object_name: String,
    short_name: Option<String>,
    long_name: Option<String>,
    help: Option<String>,
    help_html: Option<String>,
    capability: String,
    score: i32,
    shortcuts: Vec<String>,
    text_domain: Option<String>,
    config: Vec<ModuleConfigItem>,
    entry_point: Arc<RwLock<Option<ModuleEntryPoint>>>,
    mapper: Option<ModuleMapFn>,
    translator: Option<TextTranslatorFn>,
}

impl fmt::Debug for VlcModule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcModule")
            .field("object_name", &self.object_name)
            .field("short_name", &self.short_name)
            .field("long_name", &self.long_name)
            .field("capability", &self.capability)
            .field("score", &self.score)
            .field("shortcuts", &self.shortcuts)
            .finish()
    }
}

impl VlcModule {
    /// Creates a new module descriptor with default `"none"` capability and score `0`.
    pub fn new(object_name: impl Into<String>) -> Self {
        let object_name = object_name.into();
        Self {
            shortcuts: vec![object_name.clone()],
            object_name,
            short_name: None,
            long_name: None,
            help: None,
            help_html: None,
            capability: MODULE_CAPABILITY_NONE.to_owned(),
            score: 0,
            text_domain: None,
            config: Vec::new(),
            entry_point: Arc::new(RwLock::new(None)),
            mapper: None,
            translator: None,
        }
    }

    pub fn with_short_name(mut self, name: impl Into<String>) -> Self {
        self.short_name = Some(name.into());
        self
    }

    pub fn with_long_name(mut self, name: impl Into<String>) -> Self {
        self.long_name = Some(name.into());
        self
    }

    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    pub fn with_help_html(mut self, help_html: impl Into<String>) -> Self {
        self.help_html = Some(help_html.into());
        self
    }

    pub fn with_capability(mut self, cap: impl Into<String>) -> Self {
        let cap = cap.into();
        self.capability = if cap.is_empty() {
            MODULE_CAPABILITY_NONE.to_owned()
        } else {
            cap
        };
        self
    }

    pub fn with_score(mut self, score: i32) -> Self {
        self.score = score;
        self
    }

    pub fn with_shortcuts<I, S>(mut self, shortcuts: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.shortcuts = shortcuts.into_iter().map(Into::into).collect();
        if !self.shortcuts.iter().any(|s| s.eq_ignore_ascii_case(&self.object_name)) {
            self.shortcuts.push(self.object_name.clone());
        }
        self
    }

    pub fn with_text_domain(mut self, domain: impl Into<String>) -> Self {
        self.text_domain = Some(domain.into());
        self
    }

    pub fn with_config(mut self, config: Vec<ModuleConfigItem>) -> Self {
        self.config = config;
        self
    }

    pub fn with_entry_point(mut self, entry: ModuleEntryPoint) -> Self {
        if let Ok(mut guard) = self.entry_point.write() {
            *guard = Some(entry);
        }
        self
    }

    pub fn with_mapper(mut self, mapper: ModuleMapFn) -> Self {
        self.mapper = Some(mapper);
        self
    }

    pub fn with_translator(mut self, translator: TextTranslatorFn) -> Self {
        self.translator = Some(translator);
        self
    }

    /// Returns true if any shortcut (or the internal object name) matches `name`
    /// case-insensitively (matching VLC's `strcasecmp` shortcut lookup).
    pub fn matches_shortcut(&self, name: &str) -> bool {
        self.object_name.eq_ignore_ascii_case(name)
            || self.shortcuts.iter().any(|s| s.eq_ignore_ascii_case(name))
    }
}

/// Result returned by [`vlc_module_match`].
#[derive(Debug, Clone)]
pub struct ModuleMatchResult {
    /// Candidate modules sorted in requested/decreasing-score order.
    pub modules: Vec<Arc<VlcModule>>,
    /// Number of leading entries in `modules` that matched explicitly requested shortcut names.
    pub strict_matches: usize,
}

/// Registry holding loaded/available VLC modules.
#[derive(Debug, Default, Clone)]
pub struct ModuleRegistry {
    modules: Vec<Arc<VlcModule>>,
}

impl ModuleRegistry {
    /// Creates an empty module registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a module descriptor into the registry.
    pub fn register(&mut self, module: VlcModule) -> Arc<VlcModule> {
        let arc = Arc::new(module);
        self.modules.push(Arc::clone(&arc));
        arc
    }

    /// Registers a shared module descriptor handle.
    pub fn register_shared(&mut self, module: Arc<VlcModule>) {
        self.modules.push(module);
    }

    /// Returns the number of registered modules.
    pub fn len(&self) -> usize {
        self.modules.len()
    }

    /// Returns true if no modules are registered.
    pub fn is_empty(&self) -> bool {
        self.modules.is_empty()
    }
}

/// Finds the candidate modules for given criteria (`vlc_module_match`).
///
/// Candidate modules implementing `capability` and matching the comma-separated `names`
/// shortcut list are returned sorted in decreasing order of score. When `strict` is false
/// (and `"none"` is not encountered), remaining positive-score modules with `capability`
/// are appended in decreasing order of score after the `strict_matches` prefix.
pub fn vlc_module_match(
    registry: &ModuleRegistry,
    capability: &str,
    names: Option<&str>,
    strict: bool,
) -> VlcResult<ModuleMatchResult> {
    if capability.is_empty() {
        return Err(VlcError::InvalidArg(
            "module capability must not be empty".to_owned(),
        ));
    }

    let candidates: Vec<&Arc<VlcModule>> = registry
        .modules
        .iter()
        .filter(|m| module_provides(m, capability))
        .collect();

    let raw_names = match names {
        Some(s) if !s.trim().is_empty() => s,
        _ => {
            let mut defaults: Vec<Arc<VlcModule>> = candidates
                .into_iter()
                .filter(|m| module_get_score(m) > 0)
                .cloned()
                .collect();
            defaults.sort_by(|a, b| module_get_score(b).cmp(&module_get_score(a)));
            return Ok(ModuleMatchResult {
                modules: defaults,
                strict_matches: 0,
            });
        }
    };

    let mut seen: HashSet<usize> = HashSet::new();
    let mut matched: Vec<Arc<VlcModule>> = Vec::new();
    let mut allow_fallback = !strict;

    for token in raw_names.split(',').map(str::trim).filter(|t| !t.is_empty()) {
        if token.eq_ignore_ascii_case(MODULE_CAPABILITY_NONE) {
            allow_fallback = false;
            break;
        }
        if token.eq_ignore_ascii_case(MODULE_WILDCARD_ANY) {
            allow_fallback = true;
            break;
        }

        let mut token_matches: Vec<(usize, Arc<VlcModule>)> = candidates
            .iter()
            .enumerate()
            .filter(|(idx, m)| !seen.contains(idx) && m.matches_shortcut(token))
            .map(|(idx, m)| (idx, Arc::clone(m)))
            .collect();

        token_matches.sort_by(|(_, a), (_, b)| module_get_score(b).cmp(&module_get_score(a)));

        for (idx, m) in token_matches {
            seen.insert(idx);
            matched.push(m);
        }
    }

    let strict_matches = matched.len();

    if allow_fallback {
        let mut fallback: Vec<Arc<VlcModule>> = candidates
            .iter()
            .enumerate()
            .filter(|(idx, m)| !seen.contains(idx) && module_get_score(m) > 0)
            .map(|(_, m)| Arc::clone(m))
            .collect();
        fallback.sort_by(|a, b| module_get_score(b).cmp(&module_get_score(a)));
        matched.extend(fallback);
    }

    Ok(ModuleMatchResult {
        modules: matched,
        strict_matches,
    })
}

/// Maps a module in memory if it is not already mapped (`vlc_module_map`).
pub fn vlc_module_map(
    log: Option<&dyn VlcLogger>,
    module: &VlcModule,
) -> VlcResult<ModuleEntryPoint> {
    {
        let guard = module
            .entry_point
            .read()
            .map_err(|_| VlcError::Generic("module entry_point lock poisoned".to_owned()))?;
        if let Some(entry) = guard.as_ref() {
            return Ok(entry.clone());
        }
    }

    let mapper = module.mapper.as_ref().ok_or_else(|| {
        let msg = format!(
            "cannot map module '{}': no entry point or mapper registered",
            module_get_object(module)
        );
        if let Some(l) = log {
            l.log(ModuleLogLevel::Error, &msg);
        }
        VlcError::NotFound(msg)
    })?;

    if let Some(l) = log {
        l.log(
            ModuleLogLevel::Debug,
            &format!("mapping module '{}'", module_get_object(module)),
        );
    }

    let mapped = mapper().inspect_err(|err| {
        if let Some(l) = log {
            l.log(
                ModuleLogLevel::Error,
                &format!(
                    "failed to map module '{}': {err}",
                    module_get_object(module)
                ),
            );
        }
    })?;

    let mut guard = module
        .entry_point
        .write()
        .map_err(|_| VlcError::Generic("module entry_point lock poisoned".to_owned()))?;
    if let Some(existing) = guard.as_ref() {
        return Ok(existing.clone());
    }
    *guard = Some(mapped.clone());
    Ok(mapped)
}

/// Finds and instantiates the best module matching `cap` and `name` (`vlc_module_load`).
///
/// Invokes `probe(entry_point, forced)` on each candidate returned by [`vlc_module_match`]
/// until one succeeds (`Ok(())`), where `forced` is `true` for the `strict_matches` prefix.
pub fn vlc_module_load<F>(
    registry: &ModuleRegistry,
    log: Option<&dyn VlcLogger>,
    cap: &str,
    name: Option<&str>,
    strict: bool,
    mut probe: F,
) -> VlcResult<Arc<VlcModule>>
where
    F: FnMut(&ModuleEntryPoint, bool) -> VlcResult<()>,
{
    let match_res = vlc_module_match(registry, cap, name, strict)?;
    if match_res.modules.is_empty() {
        let msg = format!("no modules matched capability '{cap}'");
        if let Some(l) = log {
            l.log(ModuleLogLevel::Debug, &msg);
        }
        return Err(VlcError::NotFound(msg));
    }

    for (idx, candidate) in match_res.modules.iter().enumerate() {
        let forced = idx < match_res.strict_matches;
        if let Some(l) = log {
            l.log(
                ModuleLogLevel::Debug,
                &format!(
                    "looking for {cap} module matching \"{}\": trying '{}' (forced={forced})",
                    name.unwrap_or("any"),
                    module_get_object(candidate)
                ),
            );
        }

        let entry = match vlc_module_map(log, candidate) {
            Ok(e) => e,
            Err(_) => continue,
        };

        if probe(&entry, forced).is_ok() {
            if let Some(l) = log {
                l.log(
                    ModuleLogLevel::Debug,
                    &format!(
                        "using {cap} module \"{}\"",
                        module_get_object(candidate)
                    ),
                );
            }
            return Ok(Arc::clone(candidate));
        }
    }

    Err(VlcError::NotFound(format!(
        "no {cap} module succeeded for '{}'",
        name.unwrap_or("any")
    )))
}

/// Finds, maps, and activates a module on `obj` (`module_need`).
pub fn module_need(
    registry: &ModuleRegistry,
    obj: &mut VlcObject,
    log: Option<&dyn VlcLogger>,
    cap: &str,
    name: Option<&str>,
    strict: bool,
) -> VlcResult<Arc<VlcModule>> {
    let loaded = vlc_module_load(registry, log, cap, name, strict, |entry, forced| {
        (entry.activate)(obj, forced)
    })?;
    obj.active_modules.push(module_get_object(&loaded).to_owned());
    Ok(loaded)
}

/// Reads a string configuration variable from `obj` and calls [`module_need`] with `strict = false`
/// (`module_need_var`).
pub fn module_need_var(
    registry: &ModuleRegistry,
    obj: &mut VlcObject,
    log: Option<&dyn VlcLogger>,
    cap: &str,
    varname: &str,
) -> VlcResult<Arc<VlcModule>> {
    let list = obj
        .inherit_string(varname)
        .map(str::to_owned)
        .ok_or(VlcError::NoVar)?;
    module_need(registry, obj, log, cap, Some(&list), false)
}

/// Deactivates a previously bound module on `obj` (`module_unneed`).
pub fn module_unneed(obj: &mut VlcObject, module: &VlcModule) {
    if let Ok(guard) = module.entry_point.read() {
        if let Some(entry) = guard.as_ref() {
            if let Some(deactivate) = entry.deactivate.as_ref() {
                deactivate(obj);
            }
        }
    }
    let target = module_get_object(module);
    if let Some(pos) = obj.active_modules.iter().rposition(|name| name == target) {
        obj.active_modules.remove(pos);
    }
}

/// Looks up a module by its internal object name (`module_find`).
pub fn module_find(registry: &ModuleRegistry, name: &str) -> Option<Arc<VlcModule>> {
    registry
        .modules
        .iter()
        .find(|m| m.object_name == name)
        .cloned()
}

/// Checks whether a module with the given internal name exists (`module_exists`).
pub fn module_exists(registry: &ModuleRegistry, name: &str) -> bool {
    module_find(registry, name).is_some()
}

/// Gets a cloned table of module configuration items (`module_config_get`).
pub fn module_config_get(module: &VlcModule) -> Vec<ModuleConfigItem> {
    module.config.clone()
}

/// Releases a configuration items table (`module_config_free`).
pub fn module_config_free(_tab: Vec<ModuleConfigItem>) {}

/// Frees a flat list of VLC modules (`module_list_free`).
pub fn module_list_free(_list: Vec<Arc<VlcModule>>) {}

/// Gets the flat list of registered VLC modules (`module_list_get`).
pub fn module_list_get(registry: &ModuleRegistry) -> Vec<Arc<VlcModule>> {
    registry.modules.clone()
}

/// Checks whether `module` implements capability `cap` (`module_provides`).
pub fn module_provides(module: &VlcModule, cap: &str) -> bool {
    module_get_capability(module) == cap
}

/// Gets the internal name of `module` (`module_get_object`).
pub fn module_get_object(module: &VlcModule) -> &str {
    &module.object_name
}

/// Gets the human-friendly short or long name of `module` (`module_get_name`).
pub fn module_get_name(module: &VlcModule, longname: bool) -> &str {
    if longname {
        if let Some(long) = module.long_name.as_deref() {
            return long;
        }
    }
    module
        .short_name
        .as_deref()
        .unwrap_or(&module.object_name)
}

/// Alias matching upstream `#define module_GetShortName(m) module_get_name(m, false)`.
pub fn module_get_short_name(module: &VlcModule) -> &str {
    module_get_name(module, false)
}

/// Alias matching upstream `#define module_GetLongName(m) module_get_name(m, true)`.
pub fn module_get_long_name(module: &VlcModule) -> &str {
    module_get_name(module, true)
}

/// Gets the help text for `module` (`module_get_help`).
pub fn module_get_help(module: &VlcModule) -> Option<&str> {
    module.help.as_deref()
}

/// Gets the help HTML for `module` (`module_get_help_html`).
pub fn module_get_help_html(module: &VlcModule) -> Option<&str> {
    module.help_html.as_deref()
}

/// Gets the capability string of `module`, or `"none"` if unspecified (`module_get_capability`).
pub fn module_get_capability(module: &VlcModule) -> &str {
    if module.capability.is_empty() {
        MODULE_CAPABILITY_NONE
    } else {
        &module.capability
    }
}

/// Gets the precedence score of `module` (`module_get_score`).
pub fn module_get_score(module: &VlcModule) -> i32 {
    module.score
}

/// Translates `s` using the module's text domain (`module_gettext`).
pub fn module_gettext<'a>(module: &VlcModule, s: &'a str) -> Cow<'a, str> {
    if let Some(domain) = module.text_domain.as_deref() {
        if let Some(translator) = module.translator.as_ref() {
            if let Some(translated) = translator(domain, s) {
                return Cow::Owned(translated);
            }
        }
    }
    Cow::Borrowed(s)
}

/// Returns the core/main VLC module (`module_get_main`).
pub fn module_get_main(registry: &ModuleRegistry) -> Option<Arc<VlcModule>> {
    module_find(registry, MODULE_CORE_NAME)
}

/// Returns true if `module` is the core/main VLC module (`module_is_main`).
pub fn module_is_main(module: &VlcModule) -> bool {
    module_get_object(module) == MODULE_CORE_NAME
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    fn sample_registry() -> ModuleRegistry {
        let mut reg = ModuleRegistry::new();

        reg.register(
            VlcModule::new("core")
                .with_short_name("Core")
                .with_long_name("VLC core module")
                .with_capability("none")
                .with_score(0),
        );

        reg.register(
            VlcModule::new("avcodec")
                .with_short_name("FFmpeg")
                .with_long_name("FFmpeg audio/video decoder")
                .with_capability("video decoder")
                .with_score(70)
                .with_shortcuts(["ffmpeg", "avcodec"])
                .with_entry_point(ModuleEntryPoint::new(
                    Arc::new(|_obj, _forced| Err(VlcError::Unsupported("probe failed".into()))),
                    None,
                )),
        );

        reg.register(
            VlcModule::new("dav1d")
                .with_short_name("dav1d")
                .with_long_name("dav1d AV1 video decoder")
                .with_capability("video decoder")
                .with_score(100)
                .with_shortcuts(["dav1d", "av1"])
                .with_entry_point(ModuleEntryPoint::new(
                    Arc::new(|obj, forced| {
                        obj.set_var("loaded_forced", VlcValue::Bool(forced));
                        Ok(())
                    }),
                    Some(Arc::new(|obj| {
                        obj.set_var("deactivated", VlcValue::Bool(true));
                    })),
                )),
        );

        reg.register(
            VlcModule::new("rawvideo")
                .with_capability("video decoder")
                .with_score(0)
                .with_shortcuts(["raw"]),
        );

        reg
    }

    #[test]
    fn test_metadata_and_main_helpers() {
        let reg = sample_registry();
        assert!(module_exists(&reg, "core"));
        assert!(!module_exists(&reg, "nonexistent"));

        let main_mod = module_get_main(&reg).expect("core module should exist");
        assert!(module_is_main(&main_mod));
        assert_eq!(module_get_capability(&main_mod), MODULE_CAPABILITY_NONE);
        assert_eq!(module_get_short_name(&main_mod), "Core");
        assert_eq!(module_get_long_name(&main_mod), "VLC core module");

        let raw = module_find(&reg, "rawvideo").unwrap();
        assert!(!module_is_main(&raw));
        assert_eq!(module_get_name(&raw, true), "rawvideo");
        assert_eq!(module_get_score(&raw), 0);
        assert!(module_provides(&raw, "video decoder"));
        assert!(!module_provides(&raw, "audio decoder"));
    }

    #[test]
    fn test_module_match_priority_strict_and_none() {
        let reg = sample_registry();

        // Default matching excludes score <= 0 and sorts by descending score.
        let defaults = vlc_module_match(&reg, "video decoder", None, false).unwrap();
        assert_eq!(defaults.strict_matches, 0);
        assert_eq!(defaults.modules.len(), 2);
        assert_eq!(module_get_object(&defaults.modules[0]), "dav1d");
        assert_eq!(module_get_object(&defaults.modules[1]), "avcodec");

        // Named match with fallback places requested shortcut first, even if score is 0.
        let non_strict =
            vlc_module_match(&reg, "video decoder", Some("raw,ffmpeg"), false).unwrap();
        assert_eq!(non_strict.strict_matches, 2);
        assert_eq!(non_strict.modules.len(), 3);
        assert_eq!(module_get_object(&non_strict.modules[0]), "rawvideo");
        assert_eq!(module_get_object(&non_strict.modules[1]), "avcodec");
        assert_eq!(module_get_object(&non_strict.modules[2]), "dav1d");

        // Strict match excludes fallback modules.
        let strict = vlc_module_match(&reg, "video decoder", Some("ffmpeg"), true).unwrap();
        assert_eq!(strict.strict_matches, 1);
        assert_eq!(strict.modules.len(), 1);
        assert_eq!(module_get_object(&strict.modules[0]), "avcodec");

        // "none" disables matching even when strict is false.
        let none = vlc_module_match(&reg, "video decoder", Some("none"), false).unwrap();
        assert_eq!(none.strict_matches, 0);
        assert!(none.modules.is_empty());
    }

    #[test]
    fn test_module_map_need_var_and_unneed() {
        let mut reg = sample_registry();
        let mapped_flag = Arc::new(AtomicBool::new(false));
        let flag_clone = Arc::clone(&mapped_flag);

        reg.register(
            VlcModule::new("lazy_vdec")
                .with_capability("video decoder")
                .with_score(50)
                .with_mapper(Arc::new(move || {
                    flag_clone.store(true, Ordering::SeqCst);
                    Ok(ModuleEntryPoint::new(
                        Arc::new(|obj, forced| {
                            obj.set_var("lazy_forced", VlcValue::Bool(forced));
                            Ok(())
                        }),
                        None,
                    ))
                })),
        );

        let logger = VecLogger::new();
        let lazy = module_find(&reg, "lazy_vdec").unwrap();
        let _ = vlc_module_map(Some(&logger), &lazy).expect("lazy map should succeed");
        assert!(mapped_flag.load(Ordering::SeqCst));

        // Request avcodec first (fails probe), falls back to dav1d (succeeds, forced=false).
        let mut obj = VlcObject::new("vout");
        obj.set_var("codec", VlcValue::String("avcodec".to_owned()));

        let chosen = module_need_var(&reg, &mut obj, Some(&logger), "video decoder", "codec")
            .expect("should fall back to dav1d");
        assert_eq!(module_get_object(&chosen), "dav1d");
        assert_eq!(obj.vars.get("loaded_forced"), Some(&VlcValue::Bool(false)));
        assert_eq!(obj.active_modules, vec!["dav1d".to_owned()]);

        module_unneed(&mut obj, &chosen);
        assert_eq!(obj.vars.get("deactivated"), Some(&VlcValue::Bool(true)));
        assert!(obj.active_modules.is_empty());
        assert!(!logger.entries().is_empty());
    }

    #[test]
    fn test_config_and_gettext() {
        let cfg = vec![
            ModuleConfigItem::new(
                ModuleConfigKind::Int,
                "threads",
                VlcValue::Int(4),
            )
            .with_text("Decoding threads", Some("Number of worker threads".to_owned()))
            .with_advanced(true),
        ];

        let mod_desc = VlcModule::new("test_mod")
            .with_help("Help text")
            .with_help_html("<p>Help</p>")
            .with_config(cfg)
            .with_text_domain("vlc")
            .with_translator(Arc::new(|domain, s| {
                if domain == "vlc" && s == "Play" {
                    Some("Jouer".to_owned())
                } else {
                    None
                }
            }));

        assert_eq!(module_get_help(&mod_desc), Some("Help text"));
        assert_eq!(module_get_help_html(&mod_desc), Some("<p>Help</p>"));
        assert_eq!(module_gettext(&mod_desc, "Play"), "Jouer");
        assert_eq!(module_gettext(&mod_desc, "Untranslated"), "Untranslated");

        let retrieved = module_config_get(&mod_desc);
        assert_eq!(retrieved.len(), 1);
        assert_eq!(retrieved[0].name, "threads");
        assert!(retrieved[0].advanced);
        module_config_free(retrieved);
    }
}
