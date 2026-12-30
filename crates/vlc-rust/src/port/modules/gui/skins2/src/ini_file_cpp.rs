//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/ini_file.cpp`
//! (and `modules/gui/skins2/src/ini_file.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2006 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>
//! - Licensed under GPL-2.0-or-later (and compatible with VLC's LGPL-2.1-or-later / GPL-2.0-or-later codebase).

use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};

use crate::prelude::*;

/// Sink receiving parsed INI constant declarations (`VarManager::registerConst`).
pub trait IniConstSink {
    /// Registers a constant variable `name` (lowercased `<prefix>.<section>.<key>`)
    /// with its raw string `value`.
    fn register_const(&mut self, name: &str, value: &str);
}

impl IniConstSink for VlcMeta {
    fn register_const(&mut self, name: &str, value: &str) {
        self.set(name, value);
    }
}

impl IniConstSink for BTreeMap<String, String> {
    fn register_const(&mut self, name: &str, value: &str) {
        self.insert(name.to_owned(), value.to_owned());
    }
}

impl IniConstSink for HashMap<String, String> {
    fn register_const(&mut self, name: &str, value: &str) {
        self.insert(name.to_owned(), value.to_owned());
    }
}

impl IniConstSink for Vec<(String, String)> {
    fn register_const(&mut self, name: &str, value: &str) {
        self.push((name.to_owned(), value.to_owned()));
    }
}

/// INI file parser for VLC skins2 (such as Winamp2 `pledit.txt` / `viscolor.txt` files).
///
/// Mirrors `IniFile` from `modules/gui/skins2/src/ini_file.cpp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IniFile {
    name: String,
    path: PathBuf,
}

impl IniFile {
    /// Creates a new `IniFile` parser with logical prefix `name` and filesystem `path`.
    pub fn new(name: impl Into<String>, path: impl AsRef<Path>) -> Self {
        Self {
            name: name.into(),
            path: path.as_ref().to_path_buf(),
        }
    }

    /// Returns the logical prefix name (`m_name`) prepended to parsed keys.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the configured path (`m_path`) to the INI file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Opens and parses the INI file on disk, registering constants into `sink`.
    ///
    /// Returns the number of registered key-value entries, or `VlcError::Io` if
    /// the file cannot be opened or read.
    pub fn parse_file(&self, sink: &mut impl IniConstSink) -> VlcResult<usize> {
        let file = File::open(&self.path).map_err(|err| {
            VlcError::Io(format!(
                "Failed to open INI file {}: {err}",
                self.path.display()
            ))
        })?;
        self.parse_reader(file, sink)
    }

    /// Opens and parses the INI file on disk into a `BTreeMap<String, String>`.
    pub fn parse_to_map(&self) -> VlcResult<BTreeMap<String, String>> {
        let mut map = BTreeMap::new();
        self.parse_file(&mut map)?;
        Ok(map)
    }

    /// Parses INI data from an arbitrary `Read` stream, registering constants into `sink`.
    pub fn parse_reader<R: Read>(
        &self,
        reader: R,
        sink: &mut impl IniConstSink,
    ) -> VlcResult<usize> {
        let mut buf = BufReader::new(reader);
        let mut section = String::new();
        let mut line = String::new();
        let mut count = 0usize;

        loop {
            line.clear();
            let read = buf.read_line(&mut line).map_err(|err| {
                VlcError::Io(format!(
                    "Failed to read INI file {}: {err}",
                    self.path.display()
                ))
            })?;
            if read == 0 {
                break;
            }
            if self.parse_line(&line, &mut section, sink) {
                count += 1;
            }
        }

        Ok(count)
    }

    /// Parses INI data from an in-memory string slice, registering constants into `sink`.
    ///
    /// Returns the number of registered key-value entries.
    pub fn parse_str(&self, content: &str, sink: &mut impl IniConstSink) -> usize {
        let mut section = String::new();
        let mut count = 0usize;
        for line in content.lines() {
            if self.parse_line(line, &mut section, sink) {
                count += 1;
            }
        }
        count
    }

    fn parse_line(
        &self,
        raw_line: &str,
        section: &mut String,
        sink: &mut impl IniConstSink,
    ) -> bool {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            return false;
        }

        // "[section]" line
        if let Some(rest) = trimmed.strip_prefix('[') {
            *section = rest.strip_suffix(']').unwrap_or(rest).to_owned();
            return false;
        }

        // Comment line (';' or '#')
        if trimmed.starts_with(';') || trimmed.starts_with('#') {
            return false;
        }

        // Variable declaration ("key=value")
        let Some((var, val)) = trimmed.split_once('=') else {
            return false;
        };

        // Convert key name to lower case because of some buggy Winamp2 skins
        let full_name = format!("{}.{}.{}", self.name, section, var).to_ascii_lowercase();
        sink.register_const(&full_name, val);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn parses_sections_comments_and_lowercases_keys() {
        let ini = IniFile::new("Pledit", "pledit.txt");
        let input = "\
; Winamp2 playlist editor colors
# Hash comment

[Text]
Normal=#00FF00
Current=#FFFFFF
NormalBG=#000000
Font=Arial
Url=https://example.org/?a=1&b=2
";

        let mut vars = BTreeMap::new();
        let count = ini.parse_str(input, &mut vars);

        assert_eq!(count, 5);
        assert_eq!(vars.get("pledit.text.normal").map(String::as_str), Some("#00FF00"));
        assert_eq!(vars.get("pledit.text.current").map(String::as_str), Some("#FFFFFF"));
        assert_eq!(vars.get("pledit.text.normalbg").map(String::as_str), Some("#000000"));
        assert_eq!(vars.get("pledit.text.font").map(String::as_str), Some("Arial"));
        assert_eq!(
            vars.get("pledit.text.url").map(String::as_str),
            Some("https://example.org/?a=1&b=2")
        );
    }

    #[test]
    fn handles_empty_section_and_malformed_lines_safely() {
        let ini = IniFile::new("Skin", "skin.ini");
        let input = "\r\nNoEqualsHere\r\nKeyBeforeSection=Val1\r\n[\r\n[]\r\nAfterEmpty=Val2\r\n[Sec]\r\nEmptyVal=\r\n";

        let mut entries = Vec::new();
        let count = ini.parse_str(input, &mut entries);

        assert_eq!(count, 3);
        assert_eq!(
            entries,
            vec![
                ("skin..keybeforesection".to_owned(), "Val1".to_owned()),
                ("skin..afterempty".to_owned(), "Val2".to_owned()),
                ("skin.sec.emptyval".to_owned(), String::new()),
            ]
        );
    }

    #[test]
    fn parses_reader_into_vlc_meta() {
        let ini = IniFile::new("Vis", "viscolor.txt");
        let data = b"[Color]\nPeak=#FF0000\nBar=#00AAFF\n";
        let mut meta = VlcMeta::new();

        let count = ini.parse_reader(Cursor::new(data), &mut meta).unwrap();

        assert_eq!(count, 2);
        assert_eq!(meta.get("vis.color.peak"), Some("#FF0000"));
        assert_eq!(meta.get("vis.color.bar"), Some("#00AAFF"));
    }

    #[test]
    fn parse_file_reads_disk_and_reports_missing_file() {
        let missing = IniFile::new(
            "Missing",
            std::env::temp_dir().join(format!("vlc_ini_nonexistent_{}.ini", std::process::id())),
        );
        let err = missing.parse_to_map().unwrap_err();
        assert!(matches!(err, VlcError::Io(_)));

        let tmp_path = std::env::temp_dir().join(format!("vlc_ini_test_{}.ini", std::process::id()));
        std::fs::write(&tmp_path, "[Main]\nAlpha=Beta\n").unwrap();

        let present = IniFile::new("Test", &tmp_path);
        assert_eq!(present.name(), "Test");
        assert_eq!(present.path(), tmp_path.as_path());
        let map = present.parse_to_map().unwrap();
        let _ = std::fs::remove_file(&tmp_path);

        assert_eq!(map.get("test.main.alpha").map(String::as_str), Some("Beta"));
    }
}
