//! Pure-Rust port of `videolan/vlc` `modules/misc/addons/fsstorage.c`
//! (with helpers from `modules/misc/addons/xmlreading.h` and `include/vlc_addons.h`).
//!
//! Copyright (C) 2014 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use crate::prelude::*;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// Module metadata mirroring `vlc_module_begin()` in `fsstorage.c`.
pub const ADDONS_STORAGE_SHORTNAME: &str = "addons local storage";
pub const ADDONS_STORAGE_SHORTCUT: &str = "addons.store.install";
pub const ADDONS_STORAGE_DESCRIPTION: &str = "Addons local storage installer";
pub const ADDONS_STORAGE_CAPABILITY: &str = "addons storage";
pub const ADDONS_STORAGE_SCORE: i32 = 10;

pub const ADDONS_LISTER_SHORTCUT: &str = "addons.store.list";
pub const ADDONS_LISTER_DESCRIPTION: &str = "Addons local storage lister";
pub const ADDONS_LISTER_CAPABILITY: &str = "addons finder";
pub const ADDONS_LISTER_SCORE: i32 = 0;

/// Relative subdirectory and catalog constants from `fsstorage.c`.
pub const ADDONS_DIR: &str = "";
pub const ADDONS_SCRIPTS_DIR: &str = "lua";
pub const ADDONS_CATALOG: &str = "catalog.xml";
pub const ADDONS_XML_NAMESPACE: &str = "http://videolan.org/ns/vlc/addons/1.0";

/// Addon score and UUID constants from `vlc_addons.h`.
pub const ADDON_MAX_SCORE: i32 = 5 * 100;
pub const ADDON_UUID_SIZE: usize = 16;
pub const ADDON_UUID_PSZ_SIZE: usize = ADDON_UUID_SIZE * 2 + 4;

/// Addon capability flags (`addon_flags_t`).
pub const ADDON_BROKEN: u32 = 1;
pub const ADDON_MANAGEABLE: u32 = 1 << 1;
pub const ADDON_UPDATABLE: u32 = 1 << 2;

/// Binary UUID for an addon (`addon_uuid_t`).
pub type AddonUuid = [u8; ADDON_UUID_SIZE];

/// Addon category (`addon_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AddonType {
    #[default]
    Unknown = 0,
    Extension = 1,
    PlaylistParser = 2,
    ServiceDiscovery = 3,
    Skin2 = 4,
    Plugin = 5,
    Interface = 6,
    Meta = 7,
    Other = 8,
}

/// Addon installation lifecycle state (`addon_state_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AddonState {
    #[default]
    NotInstalled = 0,
    Installing = 1,
    Installed = 2,
    Uninstalling = 3,
}

/// Single file belonging to an addon (`addon_file_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AddonFile {
    pub filetype: AddonType,
    pub download_uri: Option<String>,
    pub filename: String,
}

/// Metadata and file manifest for an addon (`addon_entry_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AddonEntry {
    pub addon_type: AddonType,
    pub state: AddonState,
    pub flags: u32,
    pub uuid: AddonUuid,
    pub name: Option<String>,
    pub summary: Option<String>,
    pub description: Option<String>,
    pub author: Option<String>,
    pub source_uri: Option<String>,
    pub image_uri: Option<String>,
    pub image_data: Option<String>,
    pub version: Option<String>,
    pub downloads: i64,
    pub score: i32,
    pub source_module: Option<String>,
    pub archive_uri: Option<String>,
    pub files: Vec<AddonFile>,
}

impl AddonEntry {
    /// Creates a new default `AddonEntry` mirroring `addon_entry_New()`.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Metadata extracted from a Skins2 `theme.xml` (`ParseSkins2Info`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Skins2Info {
    pub title: Option<String>,
    pub source: Option<String>,
}

/// Abstraction for opening download streams and reading Skins2 `theme.xml` entries
/// inside `.vlt` archives (`vlc_stream_NewMRL` / `vlc_stream_NewURL`).
pub trait AddonStreamSource {
    fn open_stream(&mut self, uri: &str) -> VlcResult<Box<dyn Read>>;

    fn read_skin_theme_xml(&mut self, vlt_path: &Path) -> VlcResult<String> {
        let mrl = format!("file://{}#!/theme.xml", vlt_path.display());
        let mut reader = self.open_stream(&mrl)?;
        let mut xml = String::new();
        reader
            .read_to_string(&mut xml)
            .map_err(|e| VlcError::Io(e.to_string()))?;
        Ok(xml)
    }
}

/// Abstraction for retrieving addon download metadata from an origin finder module
/// (`addons_finder_t::pf_retrieve`).
pub trait AddonFinder {
    fn retrieve(&mut self, source_module: &str, entry: &mut AddonEntry) -> VlcResult<()>;
}

/// Default local-filesystem stream source supporting `file://` URIs and plain paths.
#[derive(Debug, Default)]
pub struct LocalFileStreamSource;

impl AddonStreamSource for LocalFileStreamSource {
    fn open_stream(&mut self, uri: &str) -> VlcResult<Box<dyn Read>> {
        let path_str = if let Some(stripped) = uri.strip_prefix("file://") {
            stripped
        } else if uri.contains("://") {
            return Err(VlcError::Unsupported(format!(
                "unsupported stream scheme in URI: {uri}"
            )));
        } else {
            uri
        };
        let file = File::open(path_str)
            .map_err(|e| VlcError::Io(format!("failed to open stream '{uri}': {e}")))?;
        Ok(Box::new(file))
    }
}

/// Addon storage module handle (`addons_storage_t`).
#[derive(Debug, Default)]
pub struct FsAddonsStorage {
    pub user_data_dir: PathBuf,
    pub opened: bool,
}

impl FsAddonsStorage {
    /// Opens the local filesystem storage module (`OpenStorage`).
    pub fn open(user_data_dir: impl Into<PathBuf>) -> VlcResult<Self> {
        Ok(Self {
            user_data_dir: user_data_dir.into(),
            opened: true,
        })
    }

    /// Closes the storage module (`CloseStorage`).
    pub fn close(&mut self) {
        self.opened = false;
    }

    /// Installs an addon via its origin finder and local stream source (`Install`).
    pub fn install<F: AddonFinder + ?Sized, S: AddonStreamSource + ?Sized>(
        &self,
        finder: &mut F,
        stream_source: &mut S,
        entry: &mut AddonEntry,
    ) -> VlcResult<()> {
        install(&self.user_data_dir, finder, stream_source, entry)
    }

    /// Removes all installed files associated with `entry` (`Remove`).
    pub fn remove(&self, entry: &mut AddonEntry) -> VlcResult<()> {
        remove(&self.user_data_dir, entry)
    }

    /// Atomically writes `catalog.xml` for installed manageable addons (`WriteCatalog`).
    pub fn write_catalog(&self, entries: &[AddonEntry]) -> VlcResult<()> {
        write_catalog(&self.user_data_dir, entries)
    }
}

/// Addon lister / finder module handle (`addons_finder_t`).
#[derive(Debug, Default)]
pub struct FsAddonsLister {
    pub user_data_dir: PathBuf,
    pub entries: Vec<AddonEntry>,
    pub opened: bool,
}

impl FsAddonsLister {
    /// Opens the local filesystem lister module (`OpenLister`).
    pub fn open(user_data_dir: impl Into<PathBuf>) -> VlcResult<Self> {
        Ok(Self {
            user_data_dir: user_data_dir.into(),
            entries: Vec::new(),
            opened: true,
        })
    }

    /// Closes the lister module (`CloseLister`).
    pub fn close(&mut self) {
        self.opened = false;
    }

    /// Populates `self.entries` from `catalog.xml` and local script/skin directories (`List`).
    pub fn list(&mut self, stream_source: Option<&mut dyn AddonStreamSource>) -> VlcResult<()> {
        self.entries = list_addons(&self.user_data_dir, stream_source)?;
        Ok(())
    }
}

const SCRIPT_ADDON_TYPES: [AddonType; 5] = [
    AddonType::Extension,
    AddonType::PlaylistParser,
    AddonType::ServiceDiscovery,
    AddonType::Interface,
    AddonType::Meta,
];

const ADDONS_DIRS: &[(AddonType, &[&str])] = &[
    (AddonType::Extension, &[ADDONS_SCRIPTS_DIR, "extensions"]),
    (AddonType::PlaylistParser, &[ADDONS_SCRIPTS_DIR, "playlist"]),
    (AddonType::ServiceDiscovery, &[ADDONS_SCRIPTS_DIR, "sd"]),
    (AddonType::Interface, &[ADDONS_SCRIPTS_DIR, "intf"]),
    (AddonType::Meta, &[ADDONS_SCRIPTS_DIR, "meta"]),
    (AddonType::Skin2, &["skins2"]),
];

/// Parses an XML `type` string into an `AddonType` (`ReadType` from `xmlreading.h`).
pub fn read_type(value: &str) -> AddonType {
    match value {
        "playlist" => AddonType::PlaylistParser,
        "skin" => AddonType::Skin2,
        "discovery" => AddonType::ServiceDiscovery,
        "extension" => AddonType::Extension,
        "interface" => AddonType::Interface,
        "meta" => AddonType::Meta,
        _ => AddonType::Unknown,
    }
}

/// Converts an `AddonType` to its XML string representation (`getTypePsz` from `xmlreading.h`).
pub fn get_type_psz(addon_type: AddonType) -> &'static str {
    match addon_type {
        AddonType::PlaylistParser => "playlist",
        AddonType::Skin2 => "skin",
        AddonType::ServiceDiscovery => "discovery",
        AddonType::Extension => "extension",
        AddonType::Interface => "interface",
        AddonType::Meta => "meta",
        AddonType::Unknown | AddonType::Plugin | AddonType::Other => "unknown",
    }
}

/// Parses a hyphenated 36-char hex UUID string into `AddonUuid` (`addons_uuid_read`).
pub fn addons_uuid_read(psz_uuid: &str) -> Option<AddonUuid> {
    if psz_uuid.len() < ADDON_UUID_PSZ_SIZE {
        return None;
    }
    let bytes = psz_uuid.as_bytes();
    let mut uuid = [0u8; ADDON_UUID_SIZE];
    let mut i = 0usize;
    let mut j = 0usize;
    while i < ADDON_UUID_PSZ_SIZE && j < ADDON_UUID_SIZE {
        if bytes[i] == b'-' {
            i += 1;
            continue;
        }
        if i + 1 >= bytes.len() {
            return None;
        }
        let hex_pair = std::str::from_utf8(&bytes[i..i + 2]).ok()?;
        uuid[j] = u8::from_str_radix(hex_pair, 16).ok()?;
        j += 1;
        i += 2;
    }
    if j == ADDON_UUID_SIZE {
        Some(uuid)
    } else {
        None
    }
}

/// Formats an `AddonUuid` to its string form (`addons_uuid_to_psz`).
///
/// Preserves upstream VLC's hyphen placement (`i == 4 || i == 7 || i == 9 || i == 11`).
pub fn addons_uuid_to_string(uuid: &AddonUuid) -> String {
    let mut out = String::with_capacity(ADDON_UUID_PSZ_SIZE);
    for (i, &byte) in uuid.iter().enumerate() {
        if i == 4 || i == 7 || i == 9 || i == 11 {
            out.push('-');
        }
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// Resolves the installation directory for a given `AddonType` (`getAddonInstallDir`).
pub fn get_addon_install_dir(user_data_dir: &Path, addon_type: AddonType) -> Option<PathBuf> {
    let segments = ADDONS_DIRS
        .iter()
        .find(|(t, _)| *t == addon_type)
        .map(|(_, segs)| *segs)?;
    let mut path = user_data_dir.to_path_buf();
    for seg in segments {
        path.push(seg);
    }
    Some(path)
}

/// Returns the path to `catalog.xml` under `user_data_dir`.
pub fn get_catalog_path(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join(ADDONS_CATALOG)
}

/// Directory entry filter for Skins2 archives (`ListSkin_filter`).
pub fn list_skin_filter(filename: &str) -> bool {
    filename.len() > 4 && filename.ends_with(".vlt")
}

/// Directory entry filter for Lua scripts (`ListScript_filter`).
pub fn list_script_filter(filename: &str) -> bool {
    filename.len() > 4 && filename.ends_with(".lua")
}

/// Returns `true` if `filename` of `addon_type` belongs to any `ADDON_MANAGEABLE` entry
/// already loaded in `entries` (`FileBelongsToManagedAddon`).
pub fn file_belongs_to_managed_addon(
    entries: &[AddonEntry],
    addon_type: AddonType,
    filename: &str,
) -> bool {
    entries.iter().any(|entry| {
        (entry.flags & ADDON_MANAGEABLE) != 0
            && entry
                .files
                .iter()
                .any(|f| f.filetype == addon_type && f.filename == filename)
    })
}

/// Encodes XML special characters (`vlc_xml_encode`).
pub fn xml_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Decodes standard XML character entities.
pub fn xml_unescape(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp_idx) = rest.find('&') {
        out.push_str(&rest[..amp_idx]);
        let after_amp = &rest[amp_idx + 1..];
        if let Some(semi_idx) = after_amp.find(';') {
            let entity = &after_amp[..semi_idx];
            let decoded = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                    u32::from_str_radix(&entity[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                }
                _ if entity.starts_with('#') => entity[1..]
                    .parse::<u32>()
                    .ok()
                    .and_then(char::from_u32),
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                rest = &after_amp[semi_idx + 1..];
                continue;
            }
        }
        out.push('&');
        rest = after_amp;
    }
    out.push_str(rest);
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum XmlToken {
    StartElem {
        name: String,
        attrs: Vec<(String, String)>,
    },
    EndElem(String),
    Text(String),
}

struct XmlPullReader<'a> {
    src: &'a str,
    pos: usize,
    pending_end: Option<String>,
}

impl<'a> XmlPullReader<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            src,
            pos: 0,
            pending_end: None,
        }
    }

    fn remaining(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn skip_ws(&mut self) {
        while let Some(ch) = self.remaining().chars().next() {
            if ch.is_ascii_whitespace() {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn read_name(&mut self) -> VlcResult<String> {
        let start = self.pos;
        while let Some(ch) = self.remaining().chars().next() {
            if ch.is_ascii_whitespace() || ch == '>' || ch == '/' || ch == '=' {
                break;
            }
            self.pos += ch.len_utf8();
        }
        if self.pos == start {
            return Err(VlcError::Generic("unexpected empty XML identifier".into()));
        }
        Ok(self.src[start..self.pos].to_string())
    }

    fn next_token(&mut self) -> VlcResult<Option<XmlToken>> {
        if let Some(end_name) = self.pending_end.take() {
            return Ok(Some(XmlToken::EndElem(end_name)));
        }

        let mut text_accum = String::new();
        let mut has_text = false;

        loop {
            if self.pos >= self.src.len() {
                if has_text {
                    return Ok(Some(XmlToken::Text(text_accum)));
                }
                return Ok(None);
            }

            if self.remaining().starts_with("<![CDATA[") {
                self.pos += "<![CDATA[".len();
                let Some(end_idx) = self.remaining().find("]]>") else {
                    return Err(VlcError::Generic("unterminated CDATA section".into()));
                };
                text_accum.push_str(&self.remaining()[..end_idx]);
                has_text = true;
                self.pos += end_idx + 3;
                continue;
            }

            if self.remaining().starts_with("<!--") {
                self.pos += 4;
                let Some(end_idx) = self.remaining().find("-->") else {
                    return Err(VlcError::Generic("unterminated XML comment".into()));
                };
                self.pos += end_idx + 3;
                continue;
            }

            if self.remaining().starts_with("<?") {
                self.pos += 2;
                let Some(end_idx) = self.remaining().find("?>") else {
                    return Err(VlcError::Generic(
                        "unterminated XML processing instruction".into(),
                    ));
                };
                self.pos += end_idx + 2;
                continue;
            }

            if self.remaining().starts_with("<!") {
                self.pos += 2;
                let Some(end_idx) = self.remaining().find('>') else {
                    return Err(VlcError::Generic("unterminated XML declaration".into()));
                };
                self.pos += end_idx + 1;
                continue;
            }

            if self.remaining().starts_with('<') {
                if has_text {
                    return Ok(Some(XmlToken::Text(text_accum)));
                }
                self.pos += 1;
                if self.remaining().starts_with('/') {
                    self.pos += 1;
                    let name = self.read_name()?;
                    self.skip_ws();
                    if !self.remaining().starts_with('>') {
                        return Err(VlcError::Generic(format!(
                            "malformed closing tag </{name}>"
                        )));
                    }
                    self.pos += 1;
                    return Ok(Some(XmlToken::EndElem(name)));
                }

                let name = self.read_name()?;
                let mut attrs = Vec::new();
                let self_closing;
                loop {
                    self.skip_ws();
                    if self.remaining().starts_with("/>") {
                        self.pos += 2;
                        self_closing = true;
                        break;
                    }
                    if self.remaining().starts_with('>') {
                        self.pos += 1;
                        self_closing = false;
                        break;
                    }
                    if self.pos >= self.src.len() {
                        return Err(VlcError::Generic(format!(
                            "unterminated start tag <{name}>"
                        )));
                    }
                    let attr_name = self.read_name()?;
                    self.skip_ws();
                    if !self.remaining().starts_with('=') {
                        return Err(VlcError::Generic(format!(
                            "expected '=' after attribute '{attr_name}'"
                        )));
                    }
                    self.pos += 1;
                    self.skip_ws();
                    let quote = self
                        .remaining()
                        .chars()
                        .next()
                        .filter(|&c| c == '"' || c == '\'')
                        .ok_or_else(|| {
                            VlcError::Generic(format!(
                                "expected quoted value for attribute '{attr_name}'"
                            ))
                        })?;
                    self.pos += 1;
                    let Some(val_end) = self.remaining().find(quote) else {
                        return Err(VlcError::Generic(format!(
                            "unterminated string for attribute '{attr_name}'"
                        )));
                    };
                    let raw_val = &self.remaining()[..val_end];
                    attrs.push((attr_name, xml_unescape(raw_val)));
                    self.pos += val_end + 1;
                }
                if self_closing {
                    self.pending_end = Some(name.clone());
                }
                return Ok(Some(XmlToken::StartElem { name, attrs }));
            }

            let next_lt = self.remaining().find('<').unwrap_or(self.remaining().len());
            let raw_text = &self.remaining()[..next_lt];
            text_accum.push_str(&xml_unescape(raw_text));
            has_text = true;
            self.pos += next_lt;
        }
    }
}

/// Parses a Skins2 `theme.xml` document to extract theme title and webpage (`ParseSkins2Info`).
pub fn parse_skins2_info(xml: &str) -> VlcResult<Skins2Info> {
    let mut reader = XmlPullReader::new(xml);

    let first_elem = loop {
        match reader.next_token()? {
            Some(XmlToken::Text(t)) if t.trim().is_empty() => continue,
            Some(XmlToken::StartElem { name, .. }) => break name,
            _ => return Err(VlcError::Generic("invalid xml file".into())),
        }
    };

    if first_elem != "Theme" {
        return Err(VlcError::Generic("unsupported XML data format".into()));
    }

    let mut info = Skins2Info::default();
    let mut done = false;

    while !done {
        let Some(tok) = reader.next_token()? else {
            break;
        };
        if let XmlToken::StartElem { name, attrs } = tok {
            if name == "ThemeInfo" {
                for (attr, val) in attrs {
                    if attr == "name" {
                        info.title = Some(val);
                    } else if attr == "webpage" {
                        info.source = Some(val);
                    }
                }
                done = true;
            }
        }
    }

    if done {
        Ok(info)
    } else {
        Err(VlcError::Generic("missing ThemeInfo element".into()))
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum BoundField {
    None,
    Name,
    ArchiveUri,
    Summary,
    Description,
    ImageData,
    Resource,
    Author,
    SourceUri,
}

/// Parses `catalog.xml` XML contents into `AddonEntry` records (`LoadCatalog` XML loop).
pub fn parse_catalog_xml(xml: &str) -> VlcResult<Vec<AddonEntry>> {
    let mut reader = XmlPullReader::new(xml);

    let root = loop {
        match reader.next_token()? {
            Some(XmlToken::Text(t)) if t.trim().is_empty() => continue,
            Some(XmlToken::StartElem { name, .. }) => break name,
            _ => return Err(VlcError::Generic("invalid catalog".into())),
        }
    };

    if root != "videolan" {
        return Err(VlcError::Generic("unsupported catalog data format".into()));
    }

    let mut entries = Vec::new();
    let mut current_entry: Option<AddonEntry> = None;
    let mut bound = BoundField::None;
    let mut text_buf = String::new();
    let mut saw_text = false;
    let mut resource_filename: Option<String> = None;
    let mut resource_filetype: Option<AddonType> = None;

    while let Some(tok) = reader.next_token()? {
        match tok {
            XmlToken::StartElem { name, attrs } => {
                if name == "addon" {
                    let mut entry = AddonEntry::new();
                    entry.flags = ADDON_MANAGEABLE;
                    entry.state = AddonState::Installed;

                    for (attr, val) in attrs {
                        match attr.as_str() {
                            "type" => entry.addon_type = read_type(&val),
                            "id" => {
                                if let Some(uuid) = addons_uuid_read(&val) {
                                    entry.uuid = uuid;
                                }
                            }
                            "downloads" => {
                                let d = val.trim().parse::<i64>().unwrap_or(0);
                                entry.downloads = d.max(0);
                            }
                            "score" => {
                                let s = val.trim().parse::<i32>().unwrap_or(0);
                                entry.score = s.clamp(0, ADDON_MAX_SCORE);
                            }
                            "source" => entry.source_module = Some(val),
                            "version" => entry.version = Some(val),
                            _ => {}
                        }
                    }

                    current_entry = Some(entry);
                    bound = BoundField::None;
                    text_buf.clear();
                    saw_text = false;
                    continue;
                }

                if current_entry.is_none() {
                    continue;
                }

                bound = match name.as_str() {
                    "name" => BoundField::Name,
                    "archive" => BoundField::ArchiveUri,
                    "summary" => BoundField::Summary,
                    "description" => BoundField::Description,
                    "image" => BoundField::ImageData,
                    "resource" => BoundField::Resource,
                    "creator" => BoundField::Author,
                    "sourceurl" => BoundField::SourceUri,
                    _ => BoundField::None,
                };
                text_buf.clear();
                saw_text = false;

                if name == "resource" {
                    resource_filename = None;
                    resource_filetype = None;
                    for (attr, val) in attrs {
                        if attr == "type" {
                            resource_filetype = Some(read_type(&val));
                        }
                    }
                }
            }
            XmlToken::Text(t) => {
                if current_entry.is_some() && bound != BoundField::None {
                    text_buf.push_str(&t);
                    saw_text = true;
                }
            }
            XmlToken::EndElem(name) => {
                let Some(entry) = current_entry.as_mut() else {
                    continue;
                };

                if saw_text {
                    let val = std::mem::take(&mut text_buf);
                    match bound {
                        BoundField::Name => entry.name = Some(val),
                        BoundField::ArchiveUri => entry.archive_uri = Some(val),
                        BoundField::Summary => entry.summary = Some(val),
                        BoundField::Description => entry.description = Some(val),
                        BoundField::ImageData => entry.image_data = Some(val),
                        BoundField::Resource => resource_filename = Some(val),
                        BoundField::Author => entry.author = Some(val),
                        BoundField::SourceUri => entry.source_uri = Some(val),
                        BoundField::None => {}
                    }
                }
                saw_text = false;
                bound = BoundField::None;

                if name == "resource" {
                    if let (Some(filename), Some(filetype)) =
                        (resource_filename.take(), resource_filetype.take())
                    {
                        entry.files.push(AddonFile {
                            filetype,
                            download_uri: None,
                            filename,
                        });
                    } else {
                        resource_filename = None;
                        resource_filetype = None;
                    }
                } else if name == "addon" {
                    if let Some(finished) = current_entry.take() {
                        entries.push(finished);
                    }
                }
            }
        }
    }

    Ok(entries)
}

/// Loads `catalog.xml` from `user_data_dir` (`LoadCatalog`).
pub fn load_catalog(user_data_dir: &Path) -> VlcResult<Vec<AddonEntry>> {
    let catalog_path = get_catalog_path(user_data_dir);
    let xml = fs::read_to_string(&catalog_path).map_err(|e| {
        VlcError::Io(format!(
            "failed to read catalog '{}': {e}",
            catalog_path.display()
        ))
    })?;
    parse_catalog_xml(&xml)
}

fn push_opt_tag(out: &mut String, prefix: &str, value: Option<&str>, suffix: &str) {
    if let Some(v) = value {
        out.push_str(prefix);
        out.push_str(&xml_encode(v));
        out.push_str(suffix);
    }
}

/// Serializes installed manageable addon entries into `catalog.xml` XML format (`WriteCatalog`).
pub fn format_catalog_xml(entries: &[AddonEntry]) -> String {
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str("<videolan xmlns=\"");
    out.push_str(ADDONS_XML_NAMESPACE);
    out.push_str("\">\n");
    out.push_str("\t<addons>\n");

    for entry in entries {
        if entry.state != AddonState::Installed || (entry.flags & ADDON_MANAGEABLE) == 0 {
            continue;
        }

        let source = entry
            .source_module
            .as_deref()
            .map(xml_encode)
            .unwrap_or_default();
        let uuid_str = addons_uuid_to_string(&entry.uuid);
        out.push_str(&format!(
            "\t\t<addon source=\"{}\" type=\"{}\" id=\"{}\" downloads=\"{}\" score=\"{}\"",
            source,
            get_type_psz(entry.addon_type),
            uuid_str,
            entry.downloads,
            entry.score
        ));
        push_opt_tag(&mut out, " version=\"", entry.version.as_deref(), "\"");
        out.push_str(">\n");

        push_opt_tag(&mut out, "\t\t\t<name>", entry.name.as_deref(), "</name>\n");
        push_opt_tag(
            &mut out,
            "\t\t\t<summary>",
            entry.summary.as_deref(),
            "</summary>\n",
        );

        if let Some(desc) = entry.description.as_deref() {
            // Mirrors C loop: replace leading ']' in "]]>" with ' '.
            let sanitized = desc.replace("]]>", " ]>");
            out.push_str("\t\t\t<description><![CDATA[");
            out.push_str(&sanitized);
            out.push_str("]]></description>\n");
        }

        push_opt_tag(
            &mut out,
            "\t\t\t<image>",
            entry.image_data.as_deref(),
            "</image>\n",
        );
        push_opt_tag(
            &mut out,
            "\t\t\t<archive>",
            entry.archive_uri.as_deref(),
            "</archive>\n",
        );

        out.push_str("\t\t\t<authorship>\n");
        push_opt_tag(
            &mut out,
            "\t\t\t\t<creator>",
            entry.author.as_deref(),
            "</creator>\n",
        );
        push_opt_tag(
            &mut out,
            "\t\t\t\t<sourceurl>",
            entry.source_uri.as_deref(),
            "</sourceurl>\n",
        );
        out.push_str("\t\t\t</authorship>\n");

        for file in &entry.files {
            out.push_str(&format!(
                "\t\t\t<resource type=\"{}\">{}</resource>\n",
                get_type_psz(file.filetype),
                xml_encode(&file.filename)
            ));
        }

        out.push_str("\t\t</addon>\n");
    }

    out.push_str("\t</addons>\n");
    out.push_str("</videolan>\n");
    out
}

/// Writes `catalog.xml` atomically via a PID-suffixed temp file and rename (`WriteCatalog`).
pub fn write_catalog(user_data_dir: &Path, entries: &[AddonEntry]) -> VlcResult<()> {
    let catalog_path = get_catalog_path(user_data_dir);
    if let Some(parent) = catalog_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| {
                VlcError::Io(format!(
                    "could not create catalog directory '{}': {e}",
                    parent.display()
                ))
            })?;
        }
    }

    let tmp_path = PathBuf::from(format!(
        "{}.tmp{}",
        catalog_path.display(),
        std::process::id()
    ));
    let xml = format_catalog_xml(entries);

    {
        let mut tmp_file = File::create(&tmp_path).map_err(|e| {
            VlcError::Io(format!(
                "could not create temp catalog '{}': {e}",
                tmp_path.display()
            ))
        })?;
        tmp_file
            .write_all(xml.as_bytes())
            .and_then(|_| tmp_file.flush())
            .map_err(|e| {
                let _ = fs::remove_file(&tmp_path);
                VlcError::Io(format!(
                    "could not write temp catalog '{}': {e}",
                    tmp_path.display()
                ))
            })?;
    }

    if let Err(e) = fs::rename(&tmp_path, &catalog_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(VlcError::Io(format!(
            "could not rename temp catalog '{}': {e}",
            catalog_path.display()
        )));
    }

    Ok(())
}

fn scan_filtered_filenames<F>(dir: &Path, filter: F) -> Vec<String>
where
    F: Fn(&str) -> bool,
{
    let Ok(read_dir) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for dir_entry in read_dir.flatten() {
        let Some(name_str) = dir_entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if filter(&name_str) {
            names.push(name_str);
        }
    }
    names.sort();
    names
}

/// Discovers unmanaged `.lua` scripts for a single script `AddonType` (`ListScripts`).
pub fn list_scripts(
    entries: &mut Vec<AddonEntry>,
    user_data_dir: &Path,
    addon_type: AddonType,
) -> VlcResult<()> {
    let Some(dir) = get_addon_install_dir(user_data_dir, addon_type) else {
        return Err(VlcError::Generic(format!(
            "no install directory for addon type {addon_type:?}"
        )));
    };

    for filename in scan_filtered_filenames(&dir, list_script_filter) {
        if file_belongs_to_managed_addon(entries, addon_type, &filename) {
            continue;
        }
        let mut entry = AddonEntry::new();
        entry.state = AddonState::Installed;
        entry.addon_type = addon_type;
        entry.flags |= ADDON_BROKEN;
        entry.name = Some(filename);
        entry.description = Some("Lua script".to_string());
        entries.push(entry);
    }

    Ok(())
}

/// Discovers unmanaged `.vlt` Skins2 archives (`ListSkins`).
pub fn list_skins(
    entries: &mut Vec<AddonEntry>,
    user_data_dir: &Path,
    mut stream_source: Option<&mut dyn AddonStreamSource>,
) -> VlcResult<()> {
    let Some(dir) = get_addon_install_dir(user_data_dir, AddonType::Skin2) else {
        return Err(VlcError::Generic(
            "no install directory for Skin2 addons".into(),
        ));
    };

    for filename in scan_filtered_filenames(&dir, list_skin_filter) {
        if file_belongs_to_managed_addon(entries, AddonType::Skin2, &filename) {
            continue;
        }

        let vlt_path = dir.join(&filename);
        let parsed = stream_source
            .as_deref_mut()
            .ok_or_else(|| VlcError::Unsupported("no skin stream extractor configured".into()))
            .and_then(|src| src.read_skin_theme_xml(&vlt_path))
            .and_then(|xml| parse_skins2_info(&xml));

        let mut entry = AddonEntry::new();
        entry.addon_type = AddonType::Skin2;
        entry.state = AddonState::Installed;
        entry.description = Some("Skins2 theme".to_string());

        match parsed {
            Ok(info) => {
                entry.name = info.title;
                entry.source_uri = info.source;
            }
            Err(_) => {
                entry.flags |= ADDON_BROKEN;
                entry.name = Some(filename);
            }
        }

        entries.push(entry);
    }

    Ok(())
}

/// Lists cataloged addons plus rogue/unmanaged script and skin files (`List`).
pub fn list_addons(
    user_data_dir: &Path,
    stream_source: Option<&mut dyn AddonStreamSource>,
) -> VlcResult<Vec<AddonEntry>> {
    let mut entries = load_catalog(user_data_dir).unwrap_or_default();

    for addon_type in SCRIPT_ADDON_TYPES {
        let _ = list_scripts(&mut entries, user_data_dir, addon_type);
    }
    let _ = list_skins(&mut entries, user_data_dir, stream_source);

    Ok(entries)
}

fn safe_relative_subpath(filename: &str) -> VlcResult<PathBuf> {
    if filename.is_empty() || filename.contains("..") {
        return Err(VlcError::InvalidArg(format!(
            "invalid addon file path: '{filename}'"
        )));
    }
    let mut rel = PathBuf::new();
    for segment in filename.split(['/', '\\']) {
        if segment.is_empty() || segment == "." || segment == ".." {
            continue;
        }
        if segment.contains(':') {
            return Err(VlcError::InvalidArg(format!(
                "invalid addon file path segment: '{segment}'"
            )));
        }
        rel.push(segment);
    }
    if rel.as_os_str().is_empty() {
        return Err(VlcError::InvalidArg(format!(
            "empty addon file path: '{filename}'"
        )));
    }
    Ok(rel)
}

fn is_managed_install_type(addon_type: AddonType) -> bool {
    matches!(
        addon_type,
        AddonType::Extension
            | AddonType::PlaylistParser
            | AddonType::ServiceDiscovery
            | AddonType::Interface
            | AddonType::Meta
            | AddonType::Skin2
    )
}

/// Downloads a single file from `download_uri` to `dest_path` (`InstallFile`).
pub fn install_file<S: AddonStreamSource + ?Sized>(
    stream_source: &mut S,
    download_uri: &str,
    dest_path: &Path,
) -> VlcResult<()> {
    let mut reader = stream_source.open_stream(download_uri)?;

    if let Some(parent) = dest_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| {
                VlcError::Io(format!(
                    "could not create directory '{}': {e}",
                    parent.display()
                ))
            })?;
        }
    }

    let mut dest_file = File::create(dest_path).map_err(|e| {
        VlcError::Io(format!(
            "failed to open addon storage file '{}': {e}",
            dest_path.display()
        ))
    })?;

    let mut buf = [0u8; 1 << 10];
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if let Err(e) = dest_file.write_all(&buf[..n]) {
                    drop(dest_file);
                    let _ = fs::remove_file(dest_path);
                    return Err(VlcError::Io(format!(
                        "failed to write to addon file '{}': {e}",
                        dest_path.display()
                    )));
                }
            }
            Err(e) => {
                drop(dest_file);
                let _ = fs::remove_file(dest_path);
                return Err(VlcError::Io(format!(
                    "failed to read addon download '{download_uri}': {e}"
                )));
            }
        }
    }

    dest_file.flush().map_err(|e| {
        let _ = fs::remove_file(dest_path);
        VlcError::Io(format!(
            "failed to flush addon file '{}': {e}",
            dest_path.display()
        ))
    })?;

    Ok(())
}

/// Installs all files declared in `entry.files` into `user_data_dir` (`InstallAllFiles`).
pub fn install_all_files<S: AddonStreamSource + ?Sized>(
    user_data_dir: &Path,
    stream_source: &mut S,
    entry: &AddonEntry,
) -> VlcResult<()> {
    if entry.files.is_empty() {
        return Err(VlcError::Generic("addon entry contains no files".into()));
    }

    for file in &entry.files {
        if !is_managed_install_type(file.filetype) {
            continue;
        }
        let rel = safe_relative_subpath(&file.filename)?;
        let dir = get_addon_install_dir(user_data_dir, file.filetype).ok_or_else(|| {
            VlcError::Generic(format!(
                "missing install directory for {:?}",
                file.filetype
            ))
        })?;
        let dest = dir.join(rel);
        let download_uri = file.download_uri.as_deref().ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "missing download URI for addon file '{}'",
                file.filename
            ))
        })?;
        install_file(stream_source, download_uri, &dest)?;
    }

    Ok(())
}

/// Retrieves addon download manifest from `finder` and installs all files (`Install`).
pub fn install<F: AddonFinder + ?Sized, S: AddonStreamSource + ?Sized>(
    user_data_dir: &Path,
    finder: &mut F,
    stream_source: &mut S,
    entry: &mut AddonEntry,
) -> VlcResult<()> {
    let source_module = entry
        .source_module
        .clone()
        .ok_or_else(|| VlcError::Generic("addon entry has no source module".into()))?;
    finder.retrieve(&source_module, entry)?;
    install_all_files(user_data_dir, stream_source, entry)
}

/// Removes installed addon files from disk and clears `entry.files` (`Remove`).
pub fn remove(user_data_dir: &Path, entry: &mut AddonEntry) -> VlcResult<()> {
    for file in &entry.files {
        if !is_managed_install_type(file.filetype) {
            continue;
        }
        let rel = safe_relative_subpath(&file.filename)?;
        let dir = get_addon_install_dir(user_data_dir, file.filetype).ok_or_else(|| {
            VlcError::Generic(format!(
                "missing install directory for {:?}",
                file.filetype
            ))
        })?;
        let dest = dir.join(rel);
        let _ = fs::remove_file(dest);
    }

    entry.files.clear();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::io::Cursor;

    struct TempTestDir {
        path: PathBuf,
    }

    impl TempTestDir {
        fn new(label: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "mediastrike_fsstorage_{}_{}",
                label,
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("create temp test dir");
            Self { path }
        }
    }

    impl Drop for TempTestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    struct MockStreamSource {
        streams: HashMap<String, Vec<u8>>,
        skin_xmls: HashMap<String, String>,
        fail_after_bytes: Option<(String, usize)>,
    }

    impl MockStreamSource {
        fn new() -> Self {
            Self {
                streams: HashMap::new(),
                skin_xmls: HashMap::new(),
                fail_after_bytes: None,
            }
        }
    }

    struct FailingReader {
        data: Vec<u8>,
        pos: usize,
        fail_at: usize,
    }

    impl Read for FailingReader {
        fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
            if self.pos >= self.fail_at {
                return Err(std::io::Error::other("simulated stream read error"));
            }
            let avail = (self.fail_at - self.pos).min(out.len());
            let end = (self.pos + avail).min(self.data.len());
            let count = end.saturating_sub(self.pos);
            if count == 0 {
                return Ok(0);
            }
            out[..count].copy_from_slice(&self.data[self.pos..self.pos + count]);
            self.pos += count;
            Ok(count)
        }
    }

    impl AddonStreamSource for MockStreamSource {
        fn open_stream(&mut self, uri: &str) -> VlcResult<Box<dyn Read>> {
            if let Some((ref target, fail_at)) = self.fail_after_bytes {
                if target == uri {
                    let data = self.streams.get(uri).cloned().unwrap_or_default();
                    return Ok(Box::new(FailingReader {
                        data,
                        pos: 0,
                        fail_at,
                    }));
                }
            }
            let data = self
                .streams
                .get(uri)
                .cloned()
                .ok_or_else(|| VlcError::NotFound(uri.to_string()))?;
            Ok(Box::new(Cursor::new(data)))
        }

        fn read_skin_theme_xml(&mut self, vlt_path: &Path) -> VlcResult<String> {
            let key = vlt_path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or_default();
            self.skin_xmls
                .get(key)
                .cloned()
                .ok_or_else(|| VlcError::NotFound(key.to_string()))
        }
    }

    struct MockFinder {
        files_by_name: Vec<AddonFile>,
    }

    impl AddonFinder for MockFinder {
        fn retrieve(&mut self, _source_module: &str, entry: &mut AddonEntry) -> VlcResult<()> {
            entry.files = self.files_by_name.clone();
            Ok(())
        }
    }

    #[test]
    fn test_type_filters_uuid_and_install_dirs() {
        assert_eq!(read_type("extension"), AddonType::Extension);
        assert_eq!(read_type("playlist"), AddonType::PlaylistParser);
        assert_eq!(read_type("discovery"), AddonType::ServiceDiscovery);
        assert_eq!(read_type("interface"), AddonType::Interface);
        assert_eq!(read_type("meta"), AddonType::Meta);
        assert_eq!(read_type("skin"), AddonType::Skin2);
        assert_eq!(read_type("bogus"), AddonType::Unknown);

        assert_eq!(get_type_psz(AddonType::Skin2), "skin");
        assert_eq!(get_type_psz(AddonType::Plugin), "unknown");

        assert!(!list_skin_filter(".vlt"));
        assert!(list_skin_filter("dark.vlt"));
        assert!(!list_skin_filter("dark.lua"));
        assert!(!list_script_filter(".lua"));
        assert!(list_script_filter("sub.lua"));

        let base = Path::new("/tmp/vlc_data");
        assert_eq!(
            get_addon_install_dir(base, AddonType::Extension),
            Some(base.join("lua").join("extensions"))
        );
        assert_eq!(
            get_addon_install_dir(base, AddonType::Skin2),
            Some(base.join("skins2"))
        );
        assert_eq!(get_addon_install_dir(base, AddonType::Plugin), None);

        let uuid: AddonUuid = [
            0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x10, 0x32, 0x54, 0x76, 0x98, 0xba,
            0xdc, 0xfe,
        ];
        let s = addons_uuid_to_string(&uuid);
        assert_eq!(s.len(), ADDON_UUID_PSZ_SIZE);
        assert_eq!(addons_uuid_read(&s), Some(uuid));
        assert_eq!(addons_uuid_read("too-short"), None);
    }

    #[test]
    fn test_parse_skins2_info() {
        let valid = r#"<?xml version="1.0"?>
        <Theme version="2.0">
            <ThemeInfo name="Arc &amp; Dark" webpage="https://example.org/arc"/>
        </Theme>"#;
        let info = parse_skins2_info(valid).expect("parse valid skin");
        assert_eq!(info.title.as_deref(), Some("Arc & Dark"));
        assert_eq!(info.source.as_deref(), Some("https://example.org/arc"));

        let wrong_root = "<NotTheme><ThemeInfo name=\"x\"/></NotTheme>";
        assert!(parse_skins2_info(wrong_root).is_err());

        let missing_info = "<Theme><Bitmap id=\"1\"/></Theme>";
        assert!(parse_skins2_info(missing_info).is_err());
    }

    #[test]
    fn test_catalog_roundtrip_and_filtering() {
        let tmp = TempTestDir::new("catalog");
        let uuid: AddonUuid = [7u8; ADDON_UUID_SIZE];

        let mut managed = AddonEntry::new();
        managed.addon_type = AddonType::Extension;
        managed.state = AddonState::Installed;
        managed.flags = ADDON_MANAGEABLE;
        managed.uuid = uuid;
        managed.name = Some("Subtitles & Co".into());
        managed.summary = Some("Finds subs".into());
        managed.description = Some("Line 1 ]]> Line 2".into());
        managed.author = Some("Jane <dev>".into());
        managed.source_uri = Some("https://addons.videolan.org/p/1".into());
        managed.source_module = Some("addons.vo".into());
        managed.version = Some("1.2.3".into());
        managed.downloads = 42;
        managed.score = 450;
        managed.files.push(AddonFile {
            filetype: AddonType::Extension,
            download_uri: Some("https://example.org/ignored".into()),
            filename: "subs.lua".into(),
        });

        let mut unmanaged = AddonEntry::new();
        unmanaged.state = AddonState::Installed;
        unmanaged.flags = ADDON_BROKEN;
        unmanaged.name = Some("ShouldNotPersist".into());

        write_catalog(&tmp.path, &[managed, unmanaged]).expect("write catalog");
        let loaded = load_catalog(&tmp.path).expect("load catalog");
        assert_eq!(loaded.len(), 1);
        let e = &loaded[0];
        assert_eq!(e.addon_type, AddonType::Extension);
        assert_eq!(e.state, AddonState::Installed);
        assert_eq!(e.flags, ADDON_MANAGEABLE);
        assert_eq!(e.uuid, uuid);
        assert_eq!(e.name.as_deref(), Some("Subtitles & Co"));
        assert_eq!(e.description.as_deref(), Some("Line 1  ]> Line 2"));
        assert_eq!(e.author.as_deref(), Some("Jane <dev>"));
        assert_eq!(e.downloads, 42);
        assert_eq!(e.score, 450);
        assert_eq!(e.files.len(), 1);
        assert_eq!(e.files[0].filename, "subs.lua");
        assert_eq!(e.files[0].download_uri, None);

        // Verify score/downloads clamping when parsing malformed catalog values.
        let clamped_xml = r#"<videolan><addons>
            <addon type="meta" id="00010203-040506-0708-090a-0b0c0d0e0f10" downloads="-5" score="9999"/>
        </addons></videolan>"#;
        let clamped = parse_catalog_xml(clamped_xml).expect("parse clamped");
        assert_eq!(clamped[0].downloads, 0);
        assert_eq!(clamped[0].score, ADDON_MAX_SCORE);
    }

    #[test]
    fn test_list_discovers_rogue_scripts_and_skins() {
        let tmp = TempTestDir::new("list");

        let mut managed = AddonEntry::new();
        managed.addon_type = AddonType::Extension;
        managed.state = AddonState::Installed;
        managed.flags = ADDON_MANAGEABLE;
        managed.name = Some("ManagedExt".into());
        managed.files.push(AddonFile {
            filetype: AddonType::Extension,
            download_uri: None,
            filename: "managed.lua".into(),
        });
        write_catalog(&tmp.path, &[managed]).expect("write catalog");

        let ext_dir = get_addon_install_dir(&tmp.path, AddonType::Extension).unwrap();
        fs::create_dir_all(&ext_dir).unwrap();
        fs::write(ext_dir.join("managed.lua"), b"-- managed").unwrap();
        fs::write(ext_dir.join("rogue.lua"), b"-- rogue").unwrap();

        let skins_dir = get_addon_install_dir(&tmp.path, AddonType::Skin2).unwrap();
        fs::create_dir_all(&skins_dir).unwrap();
        fs::write(skins_dir.join("good.vlt"), b"zip").unwrap();
        fs::write(skins_dir.join("broken.vlt"), b"bad").unwrap();

        let mut streams = MockStreamSource::new();
        streams.skin_xmls.insert(
            "good.vlt".into(),
            r#"<Theme><ThemeInfo name="GoodSkin" webpage="https://skins.test/good"/></Theme>"#
                .into(),
        );

        let mut lister = FsAddonsLister::open(&tmp.path).unwrap();
        lister.list(Some(&mut streams)).unwrap();
        assert_eq!(lister.entries.len(), 4);

        let rogue = lister
            .entries
            .iter()
            .find(|e| e.name.as_deref() == Some("rogue.lua"))
            .expect("rogue script discovered");
        assert_eq!(rogue.flags & ADDON_BROKEN, ADDON_BROKEN);

        let good_skin = lister
            .entries
            .iter()
            .find(|e| e.name.as_deref() == Some("GoodSkin"))
            .expect("valid skin discovered");
        assert_eq!(good_skin.flags & ADDON_BROKEN, 0);
        assert_eq!(good_skin.source_uri.as_deref(), Some("https://skins.test/good"));

        let broken_skin = lister
            .entries
            .iter()
            .find(|e| e.name.as_deref() == Some("broken.vlt"))
            .expect("broken skin discovered");
        assert_eq!(broken_skin.flags & ADDON_BROKEN, ADDON_BROKEN);
        lister.close();
    }

    #[test]
    fn test_install_remove_and_traversal_guard() {
        let tmp = TempTestDir::new("install");
        let storage = FsAddonsStorage::open(&tmp.path).unwrap();

        let mut streams = MockStreamSource::new();
        streams.streams.insert(
            "https://addons.test/ext.lua".into(),
            b"function descriptor() end".to_vec(),
        );
        streams
            .streams
            .insert("https://addons.test/partial.lua".into(), b"abcdef".to_vec());
        streams.fail_after_bytes = Some(("https://addons.test/partial.lua".into(), 3));

        let mut finder = MockFinder {
            files_by_name: vec![AddonFile {
                filetype: AddonType::Extension,
                download_uri: Some("https://addons.test/ext.lua".into()),
                filename: "sub/my_ext.lua".into(),
            }],
        };

        let mut entry = AddonEntry::new();
        entry.source_module = Some("addons.vo".into());
        storage
            .install(&mut finder, &mut streams, &mut entry)
            .expect("install succeeds");

        let expected_path = get_addon_install_dir(&tmp.path, AddonType::Extension)
            .unwrap()
            .join("sub")
            .join("my_ext.lua");
        assert!(expected_path.exists());

        storage.remove(&mut entry).expect("remove succeeds");
        assert!(!expected_path.exists());
        assert!(entry.files.is_empty());

        // Path traversal must be rejected.
        entry.files.push(AddonFile {
            filetype: AddonType::Extension,
            download_uri: Some("https://addons.test/ext.lua".into()),
            filename: "../escape.lua".into(),
        });
        assert!(install_all_files(&tmp.path, &mut streams, &entry).is_err());

        // Partial read failure must clean up incomplete target file.
        let partial_dest = tmp.path.join("partial.lua");
        assert!(
            install_file(&mut streams, "https://addons.test/partial.lua", &partial_dest).is_err()
        );
        assert!(!partial_dest.exists());
    }
}
