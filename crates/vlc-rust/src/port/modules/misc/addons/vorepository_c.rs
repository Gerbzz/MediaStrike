//! Pure-Rust port of `videolan/vlc` `modules/misc/addons/vorepository.c`
//! (Videolan.org's Addons Lister & `.vlp` archive manifest parser).
//!
//! Upstream provenance:
//! - Source: `modules/misc/addons/vorepository.c` (and accompanying declarations
//!   from `modules/misc/addons/xmlreading.h` and `include/vlc_addons.h`)
//! - Copyright (C) 2013-2014 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::prelude::*;

/// Module shortcut for the online addons.videolan.org repository finder.
pub const ADDONS_MODULE_SHORTCUT: &str = "addons.vo";
/// Module shortcut for the single `.vlp` archive addons finder submodule.
pub const ADDONS_DESIGNATED_SHORTCUT: &str = "addons.vo.vlp";
/// Base scheme and host for the VideoLAN addons repository API.
pub const ADDONS_REPO_SCHEMEHOST: &str = "https://api-addons.videolan.org";
/// Endpoint path appended to [`ADDONS_REPO_SCHEMEHOST`] when listing addons.
pub const ADDONS_REPO_XML_PATH: &str = "/xml";

/// Maximum addon score (0..=500, representing 0.00..=5.00 in hundredths).
pub const ADDON_MAX_SCORE: i32 = 5 * 100;
/// Binary UUID byte length (`ADDON_UUID_SIZE`).
pub const ADDON_UUID_SIZE: usize = 16;
/// Canonical dashed UUID string length (`ADDON_UUID_PSZ_SIZE`).
pub const ADDON_UUID_PSZ_SIZE: usize = ADDON_UUID_SIZE * 2 + 4;

/// Binary 128-bit addon identifier (`addon_uuid_t`).
pub type AddonUuid = [u8; ADDON_UUID_SIZE];

static TEMP_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Addon category (`addon_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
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
#[repr(i32)]
pub enum AddonState {
    #[default]
    NotInstalled = 0,
    Installing = 1,
    Installed = 2,
    Uninstalling = 3,
}

/// Addon capability/consistency bitflags (`addon_flags_t`).
pub mod addon_flags {
    /// Addon has an installation inconsistency.
    pub const ADDON_BROKEN: u32 = 1;
    /// Addon has a manifest and can install or uninstall files.
    pub const ADDON_MANAGEABLE: u32 = 1 << 1;
    /// Addon has a newer version available.
    pub const ADDON_UPDATABLE: u32 = 1 << 2;
}

/// Maps an XML `type` attribute value to [`AddonType`] (`ReadType` in `xmlreading.h`).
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

/// Maps an [`AddonType`] back to its XML string name (`getTypePsz` in `xmlreading.h`).
pub const fn type_to_str(addon_type: AddonType) -> &'static str {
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

/// Parses a dashed hex UUID string into [`AddonUuid`] (`addons_uuid_read` in `vlc_addons.h`).
pub fn addons_uuid_read(uuid_str: &str) -> Option<AddonUuid> {
    let bytes = uuid_str.as_bytes();
    if bytes.len() < ADDON_UUID_PSZ_SIZE {
        return None;
    }

    let mut out = [0u8; ADDON_UUID_SIZE];
    let mut i = 0usize;
    let mut j = 0usize;

    while i < ADDON_UUID_PSZ_SIZE {
        if bytes[i] == b'-' {
            i += 1;
            continue;
        }
        if i + 1 >= bytes.len() || j >= ADDON_UUID_SIZE {
            return None;
        }
        let hex = std::str::from_utf8(&bytes[i..i + 2]).ok()?;
        out[j] = u8::from_str_radix(hex, 16).ok()?;
        j += 1;
        i += 2;
    }

    if j == ADDON_UUID_SIZE { Some(out) } else { None }
}

/// Formats a binary [`AddonUuid`] as lowercase hex with dashes.
pub fn addons_uuid_to_string(uuid: &AddonUuid) -> String {
    let mut out = String::with_capacity(ADDON_UUID_PSZ_SIZE);
    for (idx, byte) in uuid.iter().enumerate() {
        if matches!(idx, 4 | 6 | 8 | 10) {
            out.push('-');
        }
        use std::fmt::Write as _;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// Single installable resource belonging to an addon (`addon_file_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AddonFile {
    pub filetype: AddonType,
    pub download_uri: String,
    pub filename: String,
}

/// Metadata and file manifest for a repository or archive addon (`addon_entry_t`).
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
    /// Allocates a new default addon entry (`addon_entry_New`).
    pub fn new() -> Self {
        Self::default()
    }
}

/// Abstraction over VLC stream access (`vlc_stream_NewURL_ND` and `vlc_stream_NewMRL`).
pub trait StreamProvider {
    /// Opens a remote or local URL and reads its decompressed payload
    /// (mirrors `vlc_stream_NewURL_ND`, which applies an `"inflate"` filter).
    fn fetch_url(&mut self, uri: &str) -> VlcResult<Vec<u8>>;

    /// Opens a VLC MRL (including archive sub-entry paths like `file://...#!/manifest.xml`).
    fn open_mrl(&mut self, mrl: &str) -> VlcResult<Vec<u8>>;
}

/// Finder operating mode corresponding to `Open` vs `OpenDesignated`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FinderMode {
    /// Online repository finder (`repo://` / `repo://addons.vo`).
    Repository,
    /// Single local `.vlp` archive finder (`file://...vlp`).
    Designated,
}

/// Pure-Rust port of `addons_finder_t` + `addons_finder_sys_t` for `vorepository.c`.
#[derive(Debug)]
pub struct VoRepositoryFinder {
    pub mode: FinderMode,
    pub uri: Option<String>,
    pub entries: Vec<AddonEntry>,
    tempfile: Option<PathBuf>,
}

impl VoRepositoryFinder {
    /// Opens the repository finder (`Open` in `vorepository.c`).
    ///
    /// Accepts `None`, `"repo://"`, or `"repo://addons.vo"`.
    pub fn open(uri: Option<&str>) -> VlcResult<Self> {
        if let Some(u) = uri {
            let expected_shortcut = format!("repo://{ADDONS_MODULE_SHORTCUT}");
            if u != expected_shortcut && u != "repo://" {
                return Err(VlcError::Generic(format!(
                    "unsupported repository finder URI: {u}"
                )));
            }
        }

        Ok(Self {
            mode: FinderMode::Repository,
            uri: uri.map(str::to_owned),
            entries: Vec::new(),
            tempfile: None,
        })
    }

    /// Opens the single `.vlp` archive finder (`OpenDesignated` in `vorepository.c`).
    ///
    /// Requires a `file://` URI ending with `.vlp`.
    pub fn open_designated(uri: Option<&str>) -> VlcResult<Self> {
        let Some(u) = uri else {
            return Err(VlcError::Generic(
                "designated finder requires a file://...vlp URI".to_owned(),
            ));
        };

        if !u.starts_with("file://") || !u.ends_with(".vlp") {
            return Err(VlcError::Generic(format!(
                "invalid designated .vlp URI: {u}"
            )));
        }

        Ok(Self {
            mode: FinderMode::Designated,
            uri: Some(u.to_owned()),
            entries: Vec::new(),
            tempfile: None,
        })
    }

    /// Returns the currently held temporary `.vlp` archive path, if any.
    pub fn tempfile_path(&self) -> Option<&Path> {
        self.tempfile.as_deref()
    }

    /// Discovers addons according to the active [`FinderMode`] (`Find` / `FindDesignated`).
    pub fn find(&mut self, provider: &mut dyn StreamProvider) -> VlcResult<usize> {
        match self.mode {
            FinderMode::Repository => self.find_repository(provider),
            FinderMode::Designated => self.find_designated(provider),
        }
    }

    /// Downloads the addon's `.vlp` archive and parses its `manifest.xml` (`Retrieve`).
    pub fn retrieve(
        &mut self,
        entry: &mut AddonEntry,
        provider: &mut dyn StreamProvider,
    ) -> VlcResult<usize> {
        let archive_uri = entry.archive_uri.clone().ok_or_else(|| {
            VlcError::Generic("addon entry has no archive URI".to_owned())
        })?;

        let resolved_uri = if archive_uri.starts_with('/') {
            format!("{ADDONS_REPO_SCHEMEHOST}{archive_uri}")
        } else {
            archive_uri
        };

        let archive_bytes = provider.fetch_url(&resolved_uri)?;

        // In case of pf_retrieve reuse, unlink any previous temp archive first.
        self.cleanup_tempfile();

        let temp_path = create_unique_temp_file("vlp", &archive_bytes)?;
        let temp_uri = path_to_file_uri(&temp_path);
        self.tempfile = Some(temp_path);

        let manifest_mrl = format!("{temp_uri}#!/manifest.xml");
        let manifest_bytes = provider.open_mrl(&manifest_mrl)?;
        let manifest_xml = std::str::from_utf8(&manifest_bytes).map_err(|e| {
            VlcError::InvalidArg(format!("manifest.xml is not valid UTF-8: {e}"))
        })?;

        let count = parse_manifest(manifest_xml, &temp_uri, entry)?;
        if count > 0 {
            Ok(count)
        } else {
            Err(VlcError::Generic(
                "manifest.xml contained no valid resources".to_owned(),
            ))
        }
    }

    fn find_repository(&mut self, provider: &mut dyn StreamProvider) -> VlcResult<usize> {
        let repo_url = format!("{ADDONS_REPO_SCHEMEHOST}{ADDONS_REPO_XML_PATH}");
        let xml_bytes = provider.fetch_url(&repo_url)?;
        let xml = std::str::from_utf8(&xml_bytes).map_err(|e| {
            VlcError::InvalidArg(format!("repository XML is not valid UTF-8: {e}"))
        })?;

        let parsed = parse_categories_info(xml)?;
        if parsed.is_empty() {
            return Err(VlcError::Generic(
                "repository XML contained zero addon entries".to_owned(),
            ));
        }

        let count = parsed.len();
        self.entries.extend(parsed);
        Ok(count)
    }

    fn find_designated(&mut self, provider: &mut dyn StreamProvider) -> VlcResult<usize> {
        let uri = self.uri.as_deref().ok_or_else(|| {
            VlcError::Generic("missing designated addon URI".to_owned())
        })?;
        if !uri.starts_with("file://") {
            return Err(VlcError::Generic("designated URI must use file://".to_owned()));
        }

        let path_part = &uri[7..];
        let manifest_mrl = format!("file://{path_part}#!/manifest.xml");
        let xml_bytes = provider.open_mrl(&manifest_mrl)?;
        let xml = std::str::from_utf8(&xml_bytes).map_err(|e| {
            VlcError::InvalidArg(format!("manifest.xml is not valid UTF-8: {e}"))
        })?;

        let mut parsed = parse_categories_info(xml)?;
        if parsed.is_empty() {
            return Err(VlcError::Generic(
                "designated manifest contained zero addon entries".to_owned(),
            ));
        }

        for entry in &mut parsed {
            if entry.archive_uri.is_none() {
                entry.archive_uri = Some(uri.to_owned());
            }
        }

        let count = parsed.len();
        self.entries.extend(parsed);
        Ok(count)
    }

    fn cleanup_tempfile(&mut self) {
        if let Some(path) = self.tempfile.take() {
            let _ = fs::remove_file(path);
        }
    }
}

impl Drop for VoRepositoryFinder {
    /// Unlinks the temporary `.vlp` archive (`Close` in `vorepository.c`).
    fn drop(&mut self) {
        self.cleanup_tempfile();
    }
}

/// Parses an addon's `manifest.xml` (`ParseManifest` in `vorepository.c`).
///
/// Manifests may set `entry.addon_type` and append [`AddonFile`] entries from
/// `<resource type="...">filename</resource>` elements, while intentionally
/// leaving repository-managed properties (`uuid`, `score`, `downloads`, etc.) untouched.
pub fn parse_manifest(
    xml: &str,
    tempfile_uri: &str,
    entry: &mut AddonEntry,
) -> VlcResult<usize> {
    let mut reader = XmlReader::new(xml);
    validate_videolan_root(&mut reader)?;

    let mut num_entries_created = 0usize;
    let mut current_filename: Option<String> = None;
    let mut current_filetype: Option<AddonType> = None;
    let mut bind_resource = false;

    while let Some(node) = reader.next_node()? {
        match node {
            XmlNode::StartElem { name, attrs } => {
                bind_resource = false;
                if name == "resource" {
                    bind_resource = true;
                    current_filename = None;
                    current_filetype = None;
                    for (attr, value) in attrs {
                        if attr == "type" {
                            current_filetype = Some(read_type(&value));
                        }
                    }
                } else if name == "addon" {
                    for (attr, value) in attrs {
                        if attr == "type" {
                            entry.addon_type = read_type(&value);
                        }
                    }
                }
            }
            XmlNode::Text(text) => {
                if bind_resource {
                    match &mut current_filename {
                        Some(existing) => existing.push_str(&text),
                        None => current_filename = Some(text),
                    }
                }
            }
            XmlNode::EndElem { name } => {
                if name == "resource" {
                    if let (Some(filename), Some(filetype)) =
                        (current_filename.take(), current_filetype.take())
                    {
                        let download_uri = format!("{tempfile_uri}#!/{filename}");
                        entry.files.push(AddonFile {
                            filetype,
                            download_uri,
                            filename,
                        });
                        num_entries_created += 1;
                    }
                    current_filename = None;
                    current_filetype = None;
                }
                bind_resource = false;
            }
        }
    }

    Ok(num_entries_created)
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum CategoryTextTarget {
    None,
    Name,
    Archive,
    Summary,
    Description,
    Image,
    Creator,
    SourceUrl,
}

/// Parses the repository `/xml` catalog or a `.vlp` manifest's addon metadata
/// (`ParseCategoriesInfo` in `vorepository.c`).
pub fn parse_categories_info(xml: &str) -> VlcResult<Vec<AddonEntry>> {
    let mut reader = XmlReader::new(xml);
    validate_videolan_root(&mut reader)?;

    let mut entries = Vec::new();
    let mut current_entry: Option<AddonEntry> = None;
    let mut target = CategoryTextTarget::None;

    while let Some(node) = reader.next_node()? {
        match node {
            XmlNode::StartElem { name, attrs } => {
                if name == "addon" {
                    let mut entry = AddonEntry::new();
                    entry.source_module = Some(ADDONS_MODULE_SHORTCUT.to_owned());
                    entry.flags = addon_flags::ADDON_MANAGEABLE;
                    entry.state = AddonState::NotInstalled;

                    for (attr, value) in attrs {
                        match attr.as_str() {
                            "type" => entry.addon_type = read_type(&value),
                            "id" => {
                                if let Some(uuid) = addons_uuid_read(&value) {
                                    entry.uuid = uuid;
                                }
                            }
                            "downloads" => {
                                let parsed = value.trim().parse::<i64>().unwrap_or(0);
                                entry.downloads = parsed.max(0);
                            }
                            "score" => {
                                let parsed = value.trim().parse::<i32>().unwrap_or(0);
                                entry.score = parsed.clamp(0, ADDON_MAX_SCORE);
                            }
                            "version" => {
                                entry.version = Some(value);
                            }
                            _ => {}
                        }
                    }

                    current_entry = Some(entry);
                    target = CategoryTextTarget::None;
                } else if current_entry.is_some() {
                    target = match name.as_str() {
                        "name" => CategoryTextTarget::Name,
                        "archive" => CategoryTextTarget::Archive,
                        "summary" => CategoryTextTarget::Summary,
                        "description" => CategoryTextTarget::Description,
                        "image" => CategoryTextTarget::Image,
                        "creator" => CategoryTextTarget::Creator,
                        "sourceurl" => CategoryTextTarget::SourceUrl,
                        _ => CategoryTextTarget::None,
                    };
                }
            }
            XmlNode::Text(text) => {
                let Some(entry) = current_entry.as_mut() else {
                    continue;
                };
                let slot = match target {
                    CategoryTextTarget::None => continue,
                    CategoryTextTarget::Name => &mut entry.name,
                    CategoryTextTarget::Archive => &mut entry.archive_uri,
                    CategoryTextTarget::Summary => &mut entry.summary,
                    CategoryTextTarget::Description => &mut entry.description,
                    CategoryTextTarget::Image => &mut entry.image_data,
                    CategoryTextTarget::Creator => &mut entry.author,
                    CategoryTextTarget::SourceUrl => &mut entry.source_uri,
                };
                match slot {
                    Some(existing) => existing.push_str(&text),
                    None => *slot = Some(text),
                }
            }
            XmlNode::EndElem { name } => {
                if current_entry.is_none() {
                    continue;
                }
                if name == "addon" {
                    if let Some(entry) = current_entry.take() {
                        entries.push(entry);
                    }
                }
                target = CategoryTextTarget::None;
            }
        }
    }

    Ok(entries)
}

fn validate_videolan_root(reader: &mut XmlReader<'_>) -> VlcResult<()> {
    match reader.next_node()? {
        Some(XmlNode::StartElem { name, .. }) => {
            if name != "videolan" {
                return Err(VlcError::Unsupported(format!(
                    "unsupported XML data format: expected <videolan>, got <{name}>"
                )));
            }
            Ok(())
        }
        _ => Err(VlcError::InvalidArg("invalid xml file".to_owned())),
    }
}

fn create_unique_temp_file(prefix: &str, data: &[u8]) -> VlcResult<PathBuf> {
    let dir = std::env::temp_dir();
    let pid = std::process::id();

    for _ in 0..64 {
        let seq = TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let candidate = dir.join(format!("{prefix}_{pid}_{seq}.vlp"));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(mut file) => {
                if let Err(err) = file.write_all(data) {
                    let _ = fs::remove_file(&candidate);
                    return Err(VlcError::Io(format!(
                        "failed to write to addon temp file: {err}"
                    )));
                }
                return Ok(candidate);
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => {
                return Err(VlcError::Io(format!(
                    "failed to open addon temp storage file: {err}"
                )));
            }
        }
    }

    Err(VlcError::Io(
        "exhausted attempts creating unique addon temp file".to_owned(),
    ))
}

/// Converts a filesystem path to a `file://` URI (`vlc_path2uri`).
pub fn path_to_file_uri(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let mut encoded = String::with_capacity(raw.len() + 8);
    encoded.push_str("file://");
    if !raw.starts_with('/') {
        encoded.push('/');
    }
    for byte in raw.as_bytes() {
        let is_unreserved = byte.is_ascii_alphanumeric()
            || matches!(byte, b'-' | b'.' | b'_' | b'~' | b'/' | b':');
        if is_unreserved {
            encoded.push(*byte as char);
        } else {
            use std::fmt::Write as _;
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

#[derive(Debug, Clone, Eq, PartialEq)]
enum XmlNode {
    StartElem {
        name: String,
        attrs: Vec<(String, String)>,
    },
    Text(String),
    EndElem {
        name: String,
    },
}

struct XmlReader<'a> {
    input: &'a str,
    pos: usize,
    pending_end: Option<String>,
}

impl<'a> XmlReader<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            input,
            pos: 0,
            pending_end: None,
        }
    }

    fn remaining(&self) -> &'a str {
        &self.input[self.pos..]
    }

    fn next_node(&mut self) -> VlcResult<Option<XmlNode>> {
        if let Some(tag) = self.pending_end.take() {
            return Ok(Some(XmlNode::EndElem { name: tag }));
        }

        loop {
            let rem = self.remaining();
            if rem.is_empty() {
                return Ok(None);
            }

            if rem.starts_with("<!--") {
                if let Some(end_idx) = rem[4..].find("-->") {
                    self.pos += 4 + end_idx + 3;
                    continue;
                }
                return Err(VlcError::InvalidArg("unterminated XML comment".to_owned()));
            }

            if rem.starts_with("<?") {
                if let Some(end_idx) = rem[2..].find("?>") {
                    self.pos += 2 + end_idx + 2;
                    continue;
                }
                return Err(VlcError::InvalidArg(
                    "unterminated XML processing instruction".to_owned(),
                ));
            }

            if rem.starts_with("<![CDATA[") {
                if let Some(end_idx) = rem[9..].find("]]>") {
                    let body = rem[9..9 + end_idx].to_owned();
                    self.pos += 9 + end_idx + 3;
                    return Ok(Some(XmlNode::Text(body)));
                }
                return Err(VlcError::InvalidArg("unterminated CDATA section".to_owned()));
            }

            if rem.starts_with("<!") {
                if let Some(end_idx) = rem[2..].find('>') {
                    self.pos += 2 + end_idx + 1;
                    continue;
                }
                return Err(VlcError::InvalidArg(
                    "unterminated XML declaration".to_owned(),
                ));
            }

            if rem.starts_with("</") {
                let after = &rem[2..];
                let Some(gt) = after.find('>') else {
                    return Err(VlcError::InvalidArg("unterminated XML end tag".to_owned()));
                };
                let name = after[..gt].trim().to_owned();
                self.pos += 2 + gt + 1;
                if name.is_empty() {
                    return Err(VlcError::InvalidArg("empty XML end tag".to_owned()));
                }
                return Ok(Some(XmlNode::EndElem { name }));
            }

            if rem.starts_with('<') {
                return self.parse_start_elem();
            }

            let text_end = rem.find('<').unwrap_or(rem.len());
            let raw_text = &rem[..text_end];
            self.pos += text_end;
            if raw_text.trim().is_empty() {
                continue;
            }
            return Ok(Some(XmlNode::Text(unescape_xml(raw_text))));
        }
    }

    fn parse_start_elem(&mut self) -> VlcResult<Option<XmlNode>> {
        let rem = self.remaining();
        debug_assert!(rem.starts_with('<'));
        let bytes = rem.as_bytes();
        let mut i = 1usize;

        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let name_start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && bytes[i] != b'>'
            && bytes[i] != b'/'
        {
            i += 1;
        }
        if name_start == i {
            return Err(VlcError::InvalidArg("empty XML start tag".to_owned()));
        }
        let name = rem[name_start..i].to_owned();
        let mut attrs = Vec::new();
        let mut self_closing = false;

        loop {
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i >= bytes.len() {
                return Err(VlcError::InvalidArg("unterminated XML start tag".to_owned()));
            }
            if bytes[i] == b'/' {
                i += 1;
                if i < bytes.len() && bytes[i] == b'>' {
                    i += 1;
                    self_closing = true;
                    break;
                }
                return Err(VlcError::InvalidArg(
                    "malformed self-closing XML tag".to_owned(),
                ));
            }
            if bytes[i] == b'>' {
                i += 1;
                break;
            }

            let attr_start = i;
            while i < bytes.len()
                && !bytes[i].is_ascii_whitespace()
                && bytes[i] != b'='
                && bytes[i] != b'>'
                && bytes[i] != b'/'
            {
                i += 1;
            }
            if attr_start == i {
                return Err(VlcError::InvalidArg("malformed XML attribute".to_owned()));
            }
            let attr_name = rem[attr_start..i].to_owned();

            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i >= bytes.len() || bytes[i] != b'=' {
                return Err(VlcError::InvalidArg(format!(
                    "missing '=' for XML attribute {attr_name}"
                )));
            }
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i >= bytes.len() || (bytes[i] != b'"' && bytes[i] != b'\'') {
                return Err(VlcError::InvalidArg(format!(
                    "unquoted XML attribute value for {attr_name}"
                )));
            }
            let quote = bytes[i];
            i += 1;
            let val_start = i;
            while i < bytes.len() && bytes[i] != quote {
                i += 1;
            }
            if i >= bytes.len() {
                return Err(VlcError::InvalidArg(format!(
                    "unterminated XML attribute value for {attr_name}"
                )));
            }
            let attr_val = unescape_xml(&rem[val_start..i]);
            i += 1;
            attrs.push((attr_name, attr_val));
        }

        self.pos += i;
        if self_closing {
            self.pending_end = Some(name.clone());
        }
        Ok(Some(XmlNode::StartElem { name, attrs }))
    }
}

fn unescape_xml(input: &str) -> String {
    if !input.contains('&') {
        return input.to_owned();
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
                _ if entity.starts_with('#') => {
                    entity[1..].parse::<u32>().ok().and_then(char::from_u32)
                }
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct MockStreamProvider {
        urls: HashMap<String, Vec<u8>>,
        mrls: HashMap<String, Vec<u8>>,
        last_mrl_prefix: Option<Vec<u8>>,
    }

    impl MockStreamProvider {
        fn new() -> Self {
            Self {
                urls: HashMap::new(),
                mrls: HashMap::new(),
                last_mrl_prefix: None,
            }
        }
    }

    impl StreamProvider for MockStreamProvider {
        fn fetch_url(&mut self, uri: &str) -> VlcResult<Vec<u8>> {
            self.urls
                .get(uri)
                .cloned()
                .ok_or_else(|| VlcError::NotFound(uri.to_owned()))
        }

        fn open_mrl(&mut self, mrl: &str) -> VlcResult<Vec<u8>> {
            if let Some(data) = self.mrls.get(mrl) {
                return Ok(data.clone());
            }
            if mrl.ends_with("#!/manifest.xml") {
                if let Some(data) = &self.last_mrl_prefix {
                    return Ok(data.clone());
                }
            }
            Err(VlcError::NotFound(mrl.to_owned()))
        }
    }

    #[test]
    fn test_read_type_and_uuid_roundtrip() {
        assert_eq!(read_type("playlist"), AddonType::PlaylistParser);
        assert_eq!(read_type("skin"), AddonType::Skin2);
        assert_eq!(read_type("discovery"), AddonType::ServiceDiscovery);
        assert_eq!(read_type("extension"), AddonType::Extension);
        assert_eq!(read_type("interface"), AddonType::Interface);
        assert_eq!(read_type("meta"), AddonType::Meta);
        assert_eq!(read_type("other"), AddonType::Unknown);

        assert_eq!(type_to_str(AddonType::PlaylistParser), "playlist");
        assert_eq!(type_to_str(AddonType::Unknown), "unknown");

        let uuid_str = "550e8400-e29b-41d4-a716-446655440000";
        let uuid = addons_uuid_read(uuid_str).expect("valid UUID");
        assert_eq!(addons_uuid_to_string(&uuid), uuid_str);
        assert_eq!(addons_uuid_read("too-short"), None);
    }

    #[test]
    fn test_parse_categories_info_and_clamping() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<videolan>
  <addon type="extension" id="550e8400-e29b-41d4-a716-446655440000" downloads="-5" score="999" version="1.2.3">
    <name>Sample &amp; Test</name>
    <archive>/addons/sample.vlp</archive>
    <summary>Short summary</summary>
    <description>Longer description</description>
    <creator>VideoLAN</creator>
    <sourceurl>https://example.org/src</sourceurl>
  </addon>
  <addon type="skin" id="00112233-4455-6677-8899-aabbccddeeff" downloads="42" score="450" version="2.0">
    <name>Dark Skin</name>
  </addon>
</videolan>"#;

        let entries = parse_categories_info(xml).expect("categories XML should parse");
        assert_eq!(entries.len(), 2);

        let first = &entries[0];
        assert_eq!(first.addon_type, AddonType::Extension);
        assert_eq!(first.flags, addon_flags::ADDON_MANAGEABLE);
        assert_eq!(first.state, AddonState::NotInstalled);
        assert_eq!(first.source_module.as_deref(), Some(ADDONS_MODULE_SHORTCUT));
        assert_eq!(first.downloads, 0);
        assert_eq!(first.score, ADDON_MAX_SCORE);
        assert_eq!(first.version.as_deref(), Some("1.2.3"));
        assert_eq!(first.name.as_deref(), Some("Sample & Test"));
        assert_eq!(first.archive_uri.as_deref(), Some("/addons/sample.vlp"));
        assert_eq!(first.author.as_deref(), Some("VideoLAN"));
        assert_eq!(
            first.source_uri.as_deref(),
            Some("https://example.org/src")
        );

        let second = &entries[1];
        assert_eq!(second.addon_type, AddonType::Skin2);
        assert_eq!(second.downloads, 42);
        assert_eq!(second.score, 450);
    }

    #[test]
    fn test_parse_manifest_preserves_repo_fields() {
        let mut entry = AddonEntry::new();
        entry.downloads = 123;
        entry.score = 400;

        let manifest = r#"<videolan>
  <addon type="playlist">
    <resource type="playlist">lua/playlist/example.lua</resource>
    <resource type="meta">lua/meta/helper.lua</resource>
  </addon>
</videolan>"#;

        let created = parse_manifest(manifest, "file:///tmp/test.vlp", &mut entry)
            .expect("manifest should parse");
        assert_eq!(created, 2);
        assert_eq!(entry.addon_type, AddonType::PlaylistParser);
        assert_eq!(entry.downloads, 123);
        assert_eq!(entry.score, 400);
        assert_eq!(entry.files.len(), 2);
        assert_eq!(entry.files[0].filetype, AddonType::PlaylistParser);
        assert_eq!(entry.files[0].filename, "lua/playlist/example.lua");
        assert_eq!(
            entry.files[0].download_uri,
            "file:///tmp/test.vlp#!/lua/playlist/example.lua"
        );
    }

    #[test]
    fn test_open_validation_and_find_retrieve_flow() {
        assert!(VoRepositoryFinder::open(None).is_ok());
        assert!(VoRepositoryFinder::open(Some("repo://")).is_ok());
        assert!(VoRepositoryFinder::open(Some("repo://addons.vo")).is_ok());
        assert!(VoRepositoryFinder::open(Some("https://example.org")).is_err());

        assert!(VoRepositoryFinder::open_designated(Some("file:///a/b.vlp")).is_ok());
        assert!(VoRepositoryFinder::open_designated(Some("file:///a/b.zip")).is_err());
        assert!(VoRepositoryFinder::open_designated(None).is_err());

        let mut provider = MockStreamProvider::new();
        provider.urls.insert(
            format!("{ADDONS_REPO_SCHEMEHOST}{ADDONS_REPO_XML_PATH}"),
            br#"<videolan><addon type="extension" id="550e8400-e29b-41d4-a716-446655440000"><name>Demo</name><archive>/files/demo.vlp</archive></addon></videolan>"#.to_vec(),
        );
        provider.urls.insert(
            format!("{ADDONS_REPO_SCHEMEHOST}/files/demo.vlp"),
            b"PK\x03\x04dummy-vlp-bytes".to_vec(),
        );
        provider.last_mrl_prefix = Some(
            br#"<videolan><addon type="extension"><resource type="extension">lua/extensions/demo.lua</resource></addon></videolan>"#.to_vec(),
        );

        let temp_path_copy: PathBuf;
        {
            let mut finder = VoRepositoryFinder::open(Some("repo://addons.vo")).unwrap();
            let found = finder.find(&mut provider).unwrap();
            assert_eq!(found, 1);
            let mut entry = finder.entries[0].clone();
            let files_found = finder.retrieve(&mut entry, &mut provider).unwrap();
            assert_eq!(files_found, 1);
            assert_eq!(entry.files[0].filename, "lua/extensions/demo.lua");
            temp_path_copy = finder.tempfile_path().unwrap().to_path_buf();
            assert!(temp_path_copy.exists());
        }
        // Drop / Close cleans up the temp file.
        assert!(!temp_path_copy.exists());
    }

    #[test]
    fn test_designated_finder_archive_uri_fixup() {
        let mut provider = MockStreamProvider::new();
        provider.mrls.insert(
            "file:///opt/addons/pack.vlp#!/manifest.xml".to_owned(),
            br#"<videolan><addon type="interface"><name>Local Pack</name></addon></videolan>"#
                .to_vec(),
        );

        let mut finder =
            VoRepositoryFinder::open_designated(Some("file:///opt/addons/pack.vlp")).unwrap();
        let count = finder.find(&mut provider).unwrap();
        assert_eq!(count, 1);
        assert_eq!(
            finder.entries[0].archive_uri.as_deref(),
            Some("file:///opt/addons/pack.vlp")
        );
    }
}
