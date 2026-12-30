//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/ini_file.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/src/ini_file.hpp` (and companion `ini_file.cpp`)
//! - Copyright (C) 2006 the VideoLAN team
//! - Author: Cyril Deguet <asmax@via.ecp.fr>
//! - License: GPL-2.0-or-later (GNU General Public License v2 or later)

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::prelude::{VlcError, VlcResult};

/// Sink receiving constant variable bindings produced by [`IniFile::parse_file`]
/// (mirrors `VarManager::registerConst` in skins2).
pub trait VarRegistry {
    /// Register a constant string variable `name` with `value`.
    fn register_const(&mut self, name: String, value: String);
}

/// Default in-memory constant variable map implementing [`VarRegistry`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IniVarMap {
    vars: BTreeMap<String, String>,
}

impl IniVarMap {
    /// Create an empty variable map.
    pub fn new() -> Self {
        Self::default()
    }

    /// Look up a registered variable by its normalized lowercase key.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.vars.get(name).map(String::as_str)
    }

    /// Number of registered variables.
    pub fn len(&self) -> usize {
        self.vars.len()
    }

    /// Return `true` if no variables have been registered.
    pub fn is_empty(&self) -> bool {
        self.vars.is_empty()
    }

    /// Borrow the underlying ordered map of variables.
    pub fn as_map(&self) -> &BTreeMap<String, String> {
        &self.vars
    }

    /// Consume the wrapper and return the underlying ordered map.
    pub fn into_map(self) -> BTreeMap<String, String> {
        self.vars
    }
}

impl VarRegistry for IniVarMap {
    fn register_const(&mut self, name: String, value: String) {
        self.vars.insert(name, value);
    }
}

/// INI file parser for VLC skins2 (`IniFile` extending `SkinObject`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IniFile {
    name: String,
    path: PathBuf,
}

impl IniFile {
    /// Create a new [`IniFile`] parser bound to skin namespace `name` and file `path`.
    ///
    /// Mirrors `IniFile::IniFile(intf_thread_t *pIntf, const std::string &rName, const std::string &rPath)`.
    pub fn new(name: impl Into<String>, path: impl Into<PathBuf>) -> Self {
        Self {
            name: name.into(),
            path: path.into(),
        }
    }

    /// Return the configured INI namespace prefix (`m_name`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Return the configured INI file path (`m_path`).
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Parse the INI file from disk and populate `registry` (`IniFile::parseFile`).
    pub fn parse_file(&self, registry: &mut dyn VarRegistry) -> VlcResult<()> {
        let contents = fs::read_to_string(&self.path).map_err(|err| {
            VlcError::Io(format!(
                "failed to open INI file {}: {err}",
                self.path.display()
            ))
        })?;
        self.parse_str(&contents, registry);
        Ok(())
    }

    /// Parse the INI file from disk directly into an [`IniVarMap`].
    pub fn parse_to_map(&self) -> VlcResult<IniVarMap> {
        let mut map = IniVarMap::new();
        self.parse_file(&mut map)?;
        Ok(map)
    }

    /// Parse INI text in memory and populate `registry`.
    ///
    /// Mirrors upstream behavior:
    /// - `[section]` lines update the active section name
    /// - lines starting with `;` or `#` are ignored as comments
    /// - `var=val` entries register `<name>.<section>.<var>` converted to ASCII lowercase
    pub fn parse_str(&self, input: &str, registry: &mut dyn VarRegistry) {
        let mut section = String::new();

        for raw_line in input.lines() {
            let line = raw_line.trim();
            if line.is_empty() {
                continue;
            }

            if let Some(rest) = line.strip_prefix('[') {
                if let Some(sec) = rest.strip_suffix(']') {
                    section.clear();
                    section.push_str(sec.trim());
                }
                continue;
            }

            if line.starts_with(';') || line.starts_with('#') {
                continue;
            }

            if let Some((var, val)) = line.split_once('=') {
                let mut key = format!("{}.{}.{}", self.name, section, var.trim());
                key.make_ascii_lowercase();
                registry.register_const(key, val.trim().to_string());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn parses_sections_comments_and_lowercases_keys() {
        let ini = IniFile::new("Theme", "pledit.txt");
        let input = "\
; Winamp2 playlist configuration
# Another comment

[Text]
Normal=#00FF00
Current=#FFFFFF
Font=Arial
";
        let mut vars = IniVarMap::new();
        ini.parse_str(input, &mut vars);

        assert_eq!(vars.len(), 3);
        assert_eq!(vars.get("theme.text.normal"), Some("#00FF00"));
        assert_eq!(vars.get("theme.text.current"), Some("#FFFFFF"));
        assert_eq!(vars.get("theme.text.font"), Some("Arial"));
    }

    #[test]
    fn switches_sections_and_handles_edge_lines() {
        let ini = IniFile::new("Skin", "skin.ini");
        let input = "\
[First]
A=1=2
malformed_without_equals
[Second]
B = value
";
        let mut vars = IniVarMap::new();
        ini.parse_str(input, &mut vars);

        assert_eq!(vars.len(), 2);
        assert_eq!(vars.get("skin.first.a"), Some("1=2"));
        assert_eq!(vars.get("skin.second.b"), Some("value"));
    }

    #[test]
    fn parse_file_reads_disk_and_reports_missing_file() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let temp_path = std::env::temp_dir().join(format!(
            "vlc_rust_ini_test_{}_{nanos}.ini",
            std::process::id()
        ));

        fs::write(&temp_path, "[Main]\nColor=#123456\n").expect("write temp ini");
        let ini = IniFile::new("Eq", &temp_path);
        let parsed = ini.parse_to_map().expect("parse temp ini");
        let _ = fs::remove_file(&temp_path);

        assert_eq!(parsed.get("eq.main.color"), Some("#123456"));

        let missing = IniFile::new("Eq", temp_path);
        let err = missing.parse_to_map().expect_err("missing file must error");
        assert!(matches!(err, VlcError::Io(_)));
    }
}
