//! Pure-Rust port of `videolan/vlc` `modules/lua/libs/gettext.c`
//! (`vlc.gettext` — LibVLC gettext / i18n support for Lua scripts).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` — `modules/lua/libs/gettext.c`
//! - Copyright (C) 2009 the VideoLAN team
//! - Authors: Antoine Cellerier <dionoea at videolan tod org>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing)

use std::collections::BTreeMap;

use crate::prelude::*;

/// Upstream VLC gettext namespace key registered via `lua_setfield(L, -2, "gettext")`.
pub const LUA_GETTEXT_NAMESPACE: &str = "gettext";

/// Abstraction over VLC's gettext translation backend (`vlc_gettext` / `_()` in `vlc_common.h`).
pub trait VlcGettextCatalog {
    /// Translates `msgid` using the active message catalog (`vlc_gettext(msgid)`).
    ///
    /// Per POSIX/GNU gettext and VLC semantics, when no translation is registered
    /// for `msgid`, the original `msgid` string is returned verbatim.
    fn vlc_gettext<'a>(&'a self, msgid: &'a str) -> &'a str;
}

/// Pass-through gettext catalog returning every `msgid` unchanged (C/POSIX default locale).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct IdentityGettextCatalog;

impl VlcGettextCatalog for IdentityGettextCatalog {
    fn vlc_gettext<'a>(&'a self, msgid: &'a str) -> &'a str {
        msgid
    }
}

/// Pure-Rust in-memory gettext catalog mapping `msgid` -> translated string.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MemoryGettextCatalog {
    locale: String,
    translations: BTreeMap<String, String>,
}

impl MemoryGettextCatalog {
    /// Creates an empty [`MemoryGettextCatalog`] with no active translations.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a [`MemoryGettextCatalog`] tagged with the given locale identifier (e.g. `"fr_FR"`).
    pub fn with_locale(locale: impl Into<String>) -> Self {
        Self {
            locale: locale.into(),
            translations: BTreeMap::new(),
        }
    }

    /// Returns the configured locale identifier.
    pub fn locale(&self) -> &str {
        &self.locale
    }

    /// Registers or updates a translation for `msgid`.
    pub fn insert(&mut self, msgid: impl Into<String>, msgstr: impl Into<String>) {
        self.translations.insert(msgid.into(), msgstr.into());
    }

    /// Removes a translation entry, returning the previous translated string if present.
    pub fn remove(&mut self, msgid: &str) -> Option<String> {
        self.translations.remove(msgid)
    }

    /// Returns the number of translation entries stored in the catalog.
    pub fn len(&self) -> usize {
        self.translations.len()
    }

    /// Returns `true` if no translations are registered.
    pub fn is_empty(&self) -> bool {
        self.translations.is_empty()
    }
}

impl VlcGettextCatalog for MemoryGettextCatalog {
    fn vlc_gettext<'a>(&'a self, msgid: &'a str) -> &'a str {
        self.translations
            .get(msgid)
            .map(String::as_str)
            .unwrap_or(msgid)
    }
}

/// Identifiers for every function exported in `vlclua_gettext_reg`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LuaGettextFn {
    /// `vlclua_gettext` (`vlc.gettext._(str)`)
    Gettext,
    /// `vlclua_gettext_noop` (`vlc.gettext.N_(str)`)
    GettextNoop,
}

/// Entry in the `vlclua_gettext_reg` Lua registration table.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct LuaGettextRegEntry {
    pub name: &'static str,
    pub func: LuaGettextFn,
}

/// Static function table matching `vlclua_gettext_reg` in `modules/lua/libs/gettext.c`:
/// `{ "_", vlclua_gettext }`, `{ "N_", vlclua_gettext_noop }`.
pub const VLCLUA_GETTEXT_REG: &[LuaGettextRegEntry] = &[
    LuaGettextRegEntry {
        name: "_",
        func: LuaGettextFn::Gettext,
    },
    LuaGettextRegEntry {
        name: "N_",
        func: LuaGettextFn::GettextNoop,
    },
];

/// Descriptor for the `vlc.gettext` Lua submodule created by [`luaopen_gettext`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct LuaGettextModule {
    pub namespace: &'static str,
    pub entries: &'static [LuaGettextRegEntry],
}

impl LuaGettextModule {
    /// Looks up a registered `vlc.gettext` function by Lua name (`"_"` or `"N_"`).
    pub fn lookup(&self, name: &str) -> Option<LuaGettextFn> {
        self.entries.iter().find(|e| e.name == name).map(|e| e.func)
    }
}

/// Registers the `gettext` submodule (`luaopen_gettext` in `modules/lua/libs/gettext.c`).
pub const fn luaopen_gettext() -> LuaGettextModule {
    LuaGettextModule {
        namespace: LUA_GETTEXT_NAMESPACE,
        entries: VLCLUA_GETTEXT_REG,
    }
}

fn check_string_arg(args: &[VlcValue], idx: usize) -> VlcResult<String> {
    match args.get(idx) {
        Some(VlcValue::String(s)) => Ok(s.clone()),
        Some(VlcValue::Int(i)) => Ok(i.to_string()),
        Some(VlcValue::Float(f)) => Ok(f.to_string()),
        _ => Err(VlcError::InvalidArg(format!(
            "bad argument #{} (string expected)",
            idx + 1
        ))),
    }
}

/// Direct string helper for `vlclua_gettext` (`_(msgid)`).
pub fn vlclua_gettext_str<'a>(catalog: &'a dyn VlcGettextCatalog, msgid: &'a str) -> &'a str {
    catalog.vlc_gettext(msgid)
}

/// Translates the first argument via `vlc_gettext` (`vlclua_gettext` in `gettext.c`).
///
/// Mirrors `lua_pushstring(L, _(luaL_checkstring(L, 1))); return 1;`.
/// Accepts a string (or numeric value coerced to string, matching `luaL_checkstring`)
/// at argument position 1 and returns the translated `VlcValue::String`.
pub fn vlclua_gettext(catalog: &dyn VlcGettextCatalog, args: &[VlcValue]) -> VlcResult<VlcValue> {
    let msgid = check_string_arg(args, 0)?;
    Ok(VlcValue::String(catalog.vlc_gettext(&msgid).to_owned()))
}

/// No-op gettext marker (`vlclua_gettext_noop` / `N_` in `gettext.c`).
///
/// Mirrors `lua_settop(L, 1); return 1;`: returns the first argument unchanged without
/// translation or type checking, or `VlcValue::Void` (`nil`) if no argument was supplied.
pub fn vlclua_gettext_noop(args: &[VlcValue]) -> VlcValue {
    args.first().cloned().unwrap_or(VlcValue::Void)
}

/// Stack-oriented port of `vlclua_gettext(lua_State *L)`.
///
/// Checks stack slot 1 (`args[0]`), replaces the stack with the single translated string,
/// and returns `1` (number of pushed Lua return values).
pub fn vlclua_gettext_stack(
    catalog: &dyn VlcGettextCatalog,
    stack: &mut Vec<VlcValue>,
) -> VlcResult<usize> {
    let msgid = check_string_arg(stack, 0)?;
    let translated = catalog.vlc_gettext(&msgid).to_owned();
    stack.clear();
    stack.push(VlcValue::String(translated));
    Ok(1)
}

/// Stack-oriented port of `vlclua_gettext_noop(lua_State *L)`.
///
/// Faithfully reproduces `lua_settop(L, 1); return 1;`: truncates excess stack items
/// above index 1, or pushes `VlcValue::Void` (`nil`) if the stack was empty.
pub fn vlclua_gettext_noop_stack(stack: &mut Vec<VlcValue>) -> usize {
    if stack.is_empty() {
        stack.push(VlcValue::Void);
    } else {
        stack.truncate(1);
    }
    1
}

/// Dispatches a `vlc.gettext.<func_name>(args...)` invocation against `catalog`.
pub fn vlclua_gettext_dispatch(
    catalog: &dyn VlcGettextCatalog,
    func_name: &str,
    args: &[VlcValue],
) -> VlcResult<VlcValue> {
    let func = luaopen_gettext()
        .lookup(func_name)
        .ok_or_else(|| VlcError::NotFound(format!("vlc.gettext.{func_name}")))?;

    match func {
        LuaGettextFn::Gettext => vlclua_gettext(catalog, args),
        LuaGettextFn::GettextNoop => Ok(vlclua_gettext_noop(args)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luaopen_gettext_registers_underscore_and_n_underscore() {
        let module = luaopen_gettext();
        assert_eq!(module.namespace, "gettext");
        let names: Vec<&str> = module.entries.iter().map(|e| e.name).collect();
        assert_eq!(names, vec!["_", "N_"]);
        assert_eq!(module.lookup("_"), Some(LuaGettextFn::Gettext));
        assert_eq!(module.lookup("N_"), Some(LuaGettextFn::GettextNoop));
        assert_eq!(module.lookup("unknown"), None);
    }

    #[test]
    fn gettext_translates_known_and_falls_back_for_unknown() {
        let mut catalog = MemoryGettextCatalog::with_locale("fr_FR");
        catalog.insert("Play", "Lire");
        catalog.insert("Pause", "Pause");

        assert_eq!(catalog.locale(), "fr_FR");
        assert_eq!(catalog.len(), 2);
        assert!(!catalog.is_empty());

        let translated = vlclua_gettext_dispatch(
            &catalog,
            "_",
            &[VlcValue::String("Play".to_owned()), VlcValue::Int(99)],
        )
        .unwrap();
        assert_eq!(translated, VlcValue::String("Lire".to_owned()));

        let fallback = vlclua_gettext(&catalog, &[VlcValue::String("Stop".to_owned())]).unwrap();
        assert_eq!(fallback, VlcValue::String("Stop".to_owned()));

        // Numeric values coerce to strings in luaL_checkstring.
        let coerced = vlclua_gettext(&catalog, &[VlcValue::Int(42)]).unwrap();
        assert_eq!(coerced, VlcValue::String("42".to_owned()));

        // Identity catalog always returns input verbatim.
        assert_eq!(vlclua_gettext_str(&IdentityGettextCatalog, "Play"), "Play");
    }

    #[test]
    fn gettext_requires_string_or_number_argument() {
        let catalog = IdentityGettextCatalog;
        assert!(matches!(
            vlclua_gettext(&catalog, &[]),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            vlclua_gettext(&catalog, &[VlcValue::Bool(true)]),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            vlclua_gettext_dispatch(&catalog, "missing", &[]),
            Err(VlcError::NotFound(_))
        ));
    }

    #[test]
    fn gettext_noop_matches_lua_settop_1_semantics() {
        let mut catalog = MemoryGettextCatalog::with_locale("de_DE");
        catalog.insert("Play", "Wiedergeben");

        // N_ must NOT translate the string and preserves only argument 1.
        let res = vlclua_gettext_dispatch(
            &catalog,
            "N_",
            &[
                VlcValue::String("Play".to_owned()),
                VlcValue::String("ignored".to_owned()),
            ],
        )
        .unwrap();
        assert_eq!(res, VlcValue::String("Play".to_owned()));

        // N_ does not fail on non-strings or missing arguments (lua_settop(L, 1)).
        assert_eq!(vlclua_gettext_noop(&[]), VlcValue::Void);
        assert_eq!(
            vlclua_gettext_noop(&[VlcValue::Bool(false)]),
            VlcValue::Bool(false)
        );

        let mut stack = vec![
            VlcValue::String("Play".to_owned()),
            VlcValue::Int(2),
            VlcValue::Bool(true),
        ];
        assert_eq!(vlclua_gettext_noop_stack(&mut stack), 1);
        assert_eq!(stack, vec![VlcValue::String("Play".to_owned())]);

        let mut empty_stack = Vec::new();
        assert_eq!(vlclua_gettext_noop_stack(&mut empty_stack), 1);
        assert_eq!(empty_stack, vec![VlcValue::Void]);

        let mut tx_stack = vec![VlcValue::String("Play".to_owned()), VlcValue::Int(5)];
        assert_eq!(vlclua_gettext_stack(&catalog, &mut tx_stack).unwrap(), 1);
        assert_eq!(tx_stack, vec![VlcValue::String("Wiedergeben".to_owned())]);
    }
}
