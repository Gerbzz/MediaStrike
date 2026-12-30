//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/theme_loader.cpp`
//! (and its interface contract in `modules/gui/skins2/src/theme_loader.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing)

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::prelude::*;

/// Default skin XML filename inside extracted themes (`DEFAULT_XML_FILE`).
pub const DEFAULT_XML_FILE: &str = "theme.xml";

/// Fallback XML filename for Winamp2 skins (`WINAMP2_XML_FILE`).
pub const WINAMP2_XML_FILE: &str = "winamp2.xml";

/// Marker bitmap identifying a Winamp2 skin archive (`"main.bmp"`).
pub const WINAMP2_BMP_FILE: &str = "main.bmp";

/// VLC configuration key storing the path of the last loaded skin.
pub const SKINS2_LAST_CONFIG_KEY: &str = "skins2-last";

/// Dummy MRL passed to `input_item_New` when enumerating archive directories.
pub const ARCHIVE_ITEM_MRL: &str = "vlc://dummy";

/// Trusted input item options used when reading flattened archive directories.
pub const ARCHIVE_TRUSTED_OPTIONS: [&str; 2] = ["ignore-filetypes=\"\"", "extractor-flatten"];

/// Chunk size (`char buf[1024]`) used when streaming extracted archive entries to disk.
pub const ARCHIVE_READ_CHUNK_SIZE: usize = 1024;

static TMP_DIR_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Log severity emitted by [`ThemeLoader`] (`msg_Err`, `msg_Dbg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ThemeLogLevel {
    Error,
    Debug,
}

/// Recorded log message from [`ThemeLoader`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ThemeLogMessage {
    pub level: ThemeLogLevel,
    pub message: String,
}

/// A child entry returned by `vlc_stream_ReadDir` over an attached archive stream.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ArchiveEntry {
    pub name: String,
    pub uri: String,
}

/// Result of attempting `vlc_stream_directory_Attach` on an opened stream.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum StreamDirectoryAttach {
    /// Stream was an archive directory; contains its flattened entries.
    Attached(Vec<ArchiveEntry>),
    /// Stream could not be attached as a directory (treat as plain XML).
    NotADirectory,
}

/// Parsed intermediate representation produced by `SkinParser`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ParsedSkinData {
    pub xml_file: String,
    pub base_path: String,
    pub summary: String,
}

/// Built skin theme stored on `intf->p_sys->p_theme`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LoadedTheme {
    pub data: ParsedSkinData,
    pub base_path: String,
    pub config_loaded: bool,
}

/// Runtime host abstraction supplying OS, stream-extractor, parser, builder,
/// and config services required by `ThemeLoader`.
pub trait ThemeHost {
    /// Logs a diagnostic message (`msg_Err` / `msg_Dbg`).
    fn log(&mut self, level: ThemeLogLevel, message: String);

    /// Platform directory separator (`OSFactory::getDirSeparator`).
    fn dir_separator(&self) -> &str;

    /// Resource search paths (`OSFactory::getResourcePath`).
    fn resource_paths(&self) -> Vec<String>;

    /// Checks whether a file or path exists (`vlc_stat`).
    fn path_exists(&self, path: &str) -> bool;

    /// Checks whether `path` is a directory (`vlc_stat` + `S_ISDIR`).
    fn is_dir(&self, path: &str) -> bool;

    /// Lists entry names inside `dir_path` (`vlc_opendir` / `vlc_readdir`).
    fn read_dir(&mut self, dir_path: &str) -> VlcResult<Vec<String>>;

    /// Recursively creates `dir_path` (`vlc_mkdir_parent`).
    fn make_dir(&mut self, dir_path: &str) -> VlcResult<()>;

    /// Recursively deletes temporary directory `path` (`OSFactory::rmDir`).
    fn rm_dir(&mut self, path: &str);

    /// Allocates and returns a unique temporary directory path (`ThemeLoader::getTmpDir`).
    fn get_tmp_dir(&mut self) -> String;

    /// Writes extracted bytes to `path`.
    fn write_file(&mut self, path: &str, contents: &[u8]) -> VlcResult<()>;

    /// Opens a URL stream (`vlc_stream_NewURL`) and returns an opaque handle ID.
    fn open_stream_url(&mut self, uri: &str) -> VlcResult<u64>;

    /// Attempts `vlc_stream_directory_Attach` + `vlc_stream_ReadDir` on `stream_id`.
    fn attach_and_read_dir(
        &mut self,
        stream_id: u64,
        item_mrl: &str,
        trusted_options: &[&str],
    ) -> VlcResult<StreamDirectoryAttach>;

    /// Opens a child MRL stream (`vlc_stream_NewMRL`) for an archive member.
    fn open_stream_mrl(&mut self, mrl: &str) -> VlcResult<u64>;

    /// Reads up to `max_bytes` from `stream_id` (`vlc_stream_Read`), returning `0` on EOF.
    fn read_stream(&mut self, stream_id: u64, buf: &mut [u8]) -> VlcResult<usize>;

    /// Closes an opened stream handle (`vlc_stream_Delete`).
    fn close_stream(&mut self, stream_id: u64);

    /// Parses the skin XML file (`SkinParser::parse` + `getData`).
    fn parse_skin(&mut self, xml_file: &str, path: &str) -> Option<ParsedSkinData>;

    /// Builds and stores the theme on `p_sys->p_theme` (`Builder::build`).
    fn build_and_store_theme(&mut self, data: ParsedSkinData, path: &str) -> bool;

    /// Returns true when `p_sys->p_theme` is currently populated.
    fn has_theme(&self) -> bool;

    /// Calls `p_theme->loadConfig()`.
    fn load_theme_config(&mut self);

    /// Stores a string configuration option (`config_PutPsz`).
    fn config_put_psz(&mut self, key: &str, value: &str);

    /// Whether backslashes in archive member names must be rejected (Win32/OS2 behavior).
    fn reject_backslash_in_archive_names(&self) -> bool {
        cfg!(any(windows, target_os = "os2"))
    }
}

/// Real local-filesystem helper utilities matching `theme_loader.cpp`.
pub fn makedir(newdir: &str) -> VlcResult<()> {
    if newdir.is_empty() {
        return Err(VlcError::InvalidArg("directory path is empty".to_string()));
    }
    fs::create_dir_all(Path::new(newdir))
        .map_err(|e| VlcError::Io(format!("couldn't create directory {newdir}: {e}")))
}

/// Creates a unique temporary directory prefixed with `"vlt"` in `std::env::temp_dir()`.
pub fn create_tmp_dir() -> String {
    let base = std::env::temp_dir();
    let pid = std::process::id();
    for _ in 0..1024 {
        let seq = TMP_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let candidate = base.join(format!("vlt{pid}_{seq}"));
        match fs::create_dir(&candidate) {
            Ok(()) => return candidate.to_string_lossy().into_owned(),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return String::new(),
        }
    }
    String::new()
}

/// Extracts the base directory path from `full_path` using separator `sep`,
/// matching `ThemeLoader::getFilePath`.
pub fn get_file_path_with_sep(full_path: &str, sep: &str) -> String {
    if sep.is_empty() {
        return String::new();
    }
    match full_path.rfind(sep) {
        Some(pos) => {
            if pos + sep.len() < full_path.len() {
                full_path[..pos].to_string()
            } else {
                full_path.to_string()
            }
        }
        None => String::new(),
    }
}

/// Percent-encodes a single path component according to RFC 3986 (`vlc_uri_encode`).
///
/// Unreserved characters (`ALPHA / DIGIT / "-" / "." / "_" / "~"`) are preserved;
/// all other bytes (including URI metacharacters `'/'`, `'?'`, `'#'`, `'%'`) are encoded.
pub fn uri_encode_component(component: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(component.len());
    for &byte in component.as_bytes() {
        let is_unreserved = byte.is_ascii_alphanumeric()
            || matches!(byte, b'-' | b'.' | b'_' | b'~');
        if is_unreserved {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 0x0F) as usize] as char);
        }
    }
    out
}

/// Encodes an archive member path segment-by-segment around `'/'`, preserving `'/'`
/// separators while neutralizing URI metacharacters inside each component.
pub fn encode_archive_member_ref(member_name: &str) -> String {
    member_name
        .split('/')
        .map(uri_encode_component)
        .collect::<Vec<_>>()
        .join("/")
}

/// Converts a local filesystem path into a `file://` URI (`vlc_path2uri(path, "file")`).
pub fn path_to_file_uri(path: &str) -> VlcResult<String> {
    if path.is_empty() {
        return Err(VlcError::InvalidArg("empty path".to_string()));
    }

    let bytes = path.as_bytes();

    // UNC path: `\\server\share\...` -> `file://server/share/...`
    if path.starts_with("\\\\") {
        let rest = path[2..].replace('\\', "/");
        if rest.is_empty() || rest.starts_with('/') {
            return Err(VlcError::InvalidArg(format!("invalid UNC path: {path}")));
        }
        let encoded = encode_archive_member_ref(&rest);
        return Ok(format!("file://{encoded}"));
    }

    // Windows drive path: `C:\foo` or `C:/foo` -> `file:///C:/foo`
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let normalized = path.replace('\\', "/");
        let mut parts = normalized.split('/');
        let drive = parts.next().unwrap_or("");
        let rest: Vec<String> = parts.map(uri_encode_component).collect();
        if rest.is_empty() {
            return Ok(format!("file:///{drive}/"));
        }
        return Ok(format!("file:///{drive}/{}", rest.join("/")));
    }

    // POSIX absolute path: `/tmp/vlt` -> `file:///tmp/vlt`
    if path.starts_with('/') {
        let encoded = encode_archive_member_ref(&path[1..]);
        return Ok(format!("file:///{encoded}"));
    }

    Err(VlcError::InvalidArg(format!(
        "path must be absolute to form a file URI: {path}"
    )))
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedUri<'a> {
    scheme: Option<&'a str>,
    authority: Option<&'a str>,
    path: &'a str,
    query: Option<&'a str>,
    fragment: Option<&'a str>,
}

fn is_valid_scheme(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

fn parse_uri(uri: &str) -> ParsedUri<'_> {
    let (before_frag, fragment) = match uri.find('#') {
        Some(idx) => (&uri[..idx], Some(&uri[idx + 1..])),
        None => (uri, None),
    };

    let (scheme, after_scheme) = match before_frag.find(':') {
        Some(colon)
            if !before_frag[..colon].contains(['/', '?'])
                && is_valid_scheme(&before_frag[..colon]) =>
        {
            (Some(&before_frag[..colon]), &before_frag[colon + 1..])
        }
        _ => (None, before_frag),
    };

    let (hier, query) = match after_scheme.find('?') {
        Some(q) => (&after_scheme[..q], Some(&after_scheme[q + 1..])),
        None => (after_scheme, None),
    };

    let (authority, path) = if let Some(rest) = hier.strip_prefix("//") {
        match rest.find('/') {
            Some(slash) => (Some(&rest[..slash]), &rest[slash..]),
            None => (Some(rest), ""),
        }
    } else {
        (None, hier)
    };

    ParsedUri {
        scheme,
        authority,
        path,
        query,
        fragment,
    }
}

/// RFC 3986 Section 5.2.4 `remove_dot_segments`.
fn remove_dot_segments(input_path: &str) -> String {
    let mut input = input_path.to_string();
    let mut output = String::new();

    while !input.is_empty() {
        if let Some(rest) = input.strip_prefix("../") {
            input = rest.to_string();
        } else if let Some(rest) = input.strip_prefix("./") {
            input = rest.to_string();
        } else if let Some(rest) = input.strip_prefix("/./") {
            input = format!("/{rest}");
        } else if input == "/." {
            input = "/".to_string();
        } else if let Some(rest) = input.strip_prefix("/../") {
            input = format!("/{rest}");
            pop_last_segment(&mut output);
        } else if input == "/.." {
            input = "/".to_string();
            pop_last_segment(&mut output);
        } else if input == "." || input == ".." {
            input.clear();
        } else {
            let split_at = if input.starts_with('/') {
                input[1..].find('/').map(|i| i + 1).unwrap_or(input.len())
            } else {
                input.find('/').unwrap_or(input.len())
            };
            output.push_str(&input[..split_at]);
            input.drain(..split_at);
        }
    }

    output
}

fn pop_last_segment(output: &mut String) {
    match output.rfind('/') {
        Some(idx) => output.truncate(idx),
        None => output.clear(),
    }
}

fn merge_paths(base_has_authority: bool, base_path: &str, ref_path: &str) -> String {
    if base_has_authority && base_path.is_empty() {
        format!("/{ref_path}")
    } else if let Some(last_slash) = base_path.rfind('/') {
        format!("{}{}", &base_path[..=last_slash], ref_path)
    } else {
        ref_path.to_string()
    }
}

/// Resolves a URI reference against a base URI per RFC 3986 (`vlc_uri_resolve`).
pub fn uri_resolve(base_uri: &str, reference: &str) -> VlcResult<String> {
    let base = parse_uri(base_uri);
    let r = parse_uri(reference);

    let (t_scheme, t_authority, t_path, t_query) = if r.scheme.is_some() {
        (
            r.scheme,
            r.authority,
            remove_dot_segments(r.path),
            r.query,
        )
    } else if r.authority.is_some() {
        (
            base.scheme,
            r.authority,
            remove_dot_segments(r.path),
            r.query,
        )
    } else if r.path.is_empty() {
        (
            base.scheme,
            base.authority,
            base.path.to_string(),
            r.query.or(base.query),
        )
    } else {
        let path = if r.path.starts_with('/') {
            remove_dot_segments(r.path)
        } else {
            let merged = merge_paths(base.authority.is_some(), base.path, r.path);
            remove_dot_segments(&merged)
        };
        (base.scheme, base.authority, path, r.query)
    };

    let mut result = String::new();
    if let Some(scheme) = t_scheme {
        result.push_str(scheme);
        result.push(':');
    }
    if let Some(authority) = t_authority {
        result.push_str("//");
        result.push_str(authority);
    }
    result.push_str(&t_path);
    if let Some(query) = t_query {
        result.push('?');
        result.push_str(query);
    }
    if let Some(fragment) = r.fragment {
        result.push('#');
        result.push_str(fragment);
    }
    Ok(result)
}

/// Validates an archive member name against `base_uri` to prevent path traversal / Zip-Slip,
/// returning the resolved `file://` URI on success.
pub fn validate_archive_member_path(
    member_name: &str,
    base_uri: &str,
    reject_backslash: bool,
) -> VlcResult<String> {
    if reject_backslash && member_name.contains('\\') {
        return Err(VlcError::InvalidArg(format!(
            "backslash not permitted in archive member name: {member_name}"
        )));
    }

    let normalized_base = if base_uri.ends_with('/') {
        base_uri.to_string()
    } else {
        format!("{base_uri}/")
    };

    let ref_uri = encode_archive_member_ref(member_name);
    let resolved = uri_resolve(&normalized_base, &ref_uri)?;
    if !resolved.starts_with(&normalized_base) {
        return Err(VlcError::InvalidArg(format!(
            "Invalid resolved path from archive: {resolved}"
        )));
    }

    Ok(resolved)
}

/// Rust port of `ThemeLoader` (`modules/gui/skins2/src/theme_loader.hpp` / `.cpp`).
pub struct ThemeLoader<H: ThemeHost> {
    host: H,
}

impl<H: ThemeHost> ThemeLoader<H> {
    /// Creates a new `ThemeLoader` backed by `host`.
    pub fn new(host: H) -> Self {
        Self { host }
    }

    /// Returns a shared reference to the underlying host.
    pub fn host(&self) -> &H {
        &self.host
    }

    /// Returns a mutable reference to the underlying host.
    pub fn host_mut(&mut self) -> &mut H {
        &mut self.host
    }

    /// Consumes the loader and returns the underlying host.
    pub fn into_host(self) -> H {
        self.host
    }

    /// Loads a theme from an archive (`.vlt` / `.wsz` / tar.gz / zip) or plain XML file.
    ///
    /// Mirrors `ThemeLoader::load(const std::string &fileName)`.
    pub fn load(&mut self, file_name: &str) -> bool {
        let path = self.get_file_path(file_name);

        // Before all, let's see if the file is present
        if !self.host.path_exists(file_name) {
            return false;
        }

        // First, try to extract the archive; if it fails, hope it is an XML file.
        if !self.extract(file_name) && !self.parse(&path, file_name) {
            return false;
        }

        if !self.host.has_theme() {
            return false;
        }

        // Restore the theme configuration
        self.host.load_theme_config();

        // Retain newly loaded skin in config
        self.host.config_put_psz(SKINS2_LAST_CONFIG_KEY, file_name);

        true
    }

    /// Extracts files from an archive and parses `theme.xml` (or Winamp2 fallback `winamp2.xml`).
    ///
    /// Mirrors `ThemeLoader::extract(const std::string &fileName)`.
    pub fn extract(&mut self, file_name: &str) -> bool {
        let mut result = true;
        let temp_path = self.get_tmp_dir();
        if temp_path.is_empty() {
            return false;
        }

        if !self.unarchive(file_name, &temp_path) {
            self.host.log(
                ThemeLogLevel::Error,
                format!("extraction from {file_name} failed"),
            );
            self.delete_temp_files(&temp_path);
            return false;
        }

        let mut path = String::new();
        let mut xml_file = String::new();

        // Find the XML file in the theme
        if let Some(found) = self.find_file(&temp_path, DEFAULT_XML_FILE) {
            path = self.get_file_path(&found);
            xml_file = found;
        } else if let Some(main_bmp) = self.find_file(&temp_path, WINAMP2_BMP_FILE) {
            // No XML file, check if it is a winamp2 skin
            self.host.log(
                ThemeLogLevel::Debug,
                "trying to load a winamp2 skin".to_string(),
            );
            path = self.get_file_path(&main_bmp);

            // Look for winamp2.xml in the resource path
            for res_dir in self.host.resource_paths() {
                if let Some(found) = self.find_file(&res_dir, WINAMP2_XML_FILE) {
                    xml_file = found;
                    break;
                }
            }
        }

        if !xml_file.is_empty() {
            if !self.parse(&path, &xml_file) {
                self.host.log(
                    ThemeLogLevel::Error,
                    format!("error while parsing {xml_file}"),
                );
                result = false;
            }
        } else {
            self.host.log(
                ThemeLogLevel::Error,
                format!("no XML found in theme {file_name}"),
            );
            result = false;
        }

        // Clean-up
        self.delete_temp_files(&temp_path);
        result
    }

    /// Unarchives `file_name` into `temp_path` using stream directory extraction.
    ///
    /// Mirrors `ThemeLoader::unarchive(const std::string &fileName, const std::string &tempPath)`.
    pub fn unarchive(&mut self, file_name: &str, temp_path: &str) -> bool {
        let uri = match path_to_file_uri(file_name) {
            Ok(u) => u,
            Err(_) => {
                self.host.log(
                    ThemeLogLevel::Error,
                    format!("unable to convert {file_name} to local URI"),
                );
                return false;
            }
        };

        let input_stream = match self.host.open_stream_url(&uri) {
            Ok(id) => id,
            Err(_) => {
                self.host
                    .log(ThemeLogLevel::Error, format!("unable to open {uri}"));
                return false;
            }
        };

        let attach_res = self.host.attach_and_read_dir(
            input_stream,
            ARCHIVE_ITEM_MRL,
            &ARCHIVE_TRUSTED_OPTIONS,
        );

        let entries = match attach_res {
            Ok(StreamDirectoryAttach::NotADirectory) => {
                self.host.log(
                    ThemeLogLevel::Error,
                    "unable to attach stream_directory, treat as XML!".to_string(),
                );
                self.host.close_stream(input_stream);
                return true;
            }
            Ok(StreamDirectoryAttach::Attached(entries)) => entries,
            Err(_) => {
                self.host.log(
                    ThemeLogLevel::Error,
                    format!("unable to read items in {uri}"),
                );
                self.host.close_stream(input_stream);
                return false;
            }
        };

        let extracted = self.extract_archive_entries(entries, temp_path);
        self.host.close_stream(input_stream);
        extracted
    }

    fn extract_archive_entries(&mut self, entries: Vec<ArchiveEntry>, temp_path: &str) -> bool {
        let base_uri = match path_to_file_uri(temp_path) {
            Ok(mut b) => {
                if !b.ends_with('/') {
                    b.push('/');
                }
                b
            }
            Err(_) => return false,
        };

        let reject_backslash = self.host.reject_backslash_in_archive_names();

        for child in entries {
            let child_stream = match self.host.open_stream_mrl(&child.uri) {
                Ok(id) => id,
                Err(_) => {
                    self.host.log(
                        ThemeLogLevel::Error,
                        format!("unable to open {} for reading", child.name),
                    );
                    return false;
                }
            };

            let validated =
                validate_archive_member_path(&child.name, &base_uri, reject_backslash);
            if let Err(err) = validated {
                self.host.close_stream(child_stream);
                self.host.log(ThemeLogLevel::Error, err.to_string());
                return false;
            }

            let out_path = format!("{temp_path}/{}", child.name);
            let out_directory = match out_path.rfind('/') {
                Some(idx) => out_path[..idx].to_string(),
                None => out_path.clone(),
            };

            if self.host.make_dir(&out_directory).is_err() {
                self.host.close_stream(child_stream);
                self.host.log(
                    ThemeLogLevel::Error,
                    format!("failed to create directory tree for {out_path} ({out_directory})"),
                );
                return false;
            }

            let mut contents = Vec::new();
            let mut buf = [0u8; ARCHIVE_READ_CHUNK_SIZE];
            loop {
                match self.host.read_stream(child_stream, &mut buf) {
                    Ok(0) => break,
                    Ok(n) => contents.extend_from_slice(&buf[..n]),
                    Err(_) => {
                        self.host.close_stream(child_stream);
                        self.host.log(
                            ThemeLogLevel::Error,
                            format!("unable to read {} bytes from {}", contents.len(), child.name),
                        );
                        return false;
                    }
                }
            }
            self.host.close_stream(child_stream);

            let byte_len = contents.len();
            match self.host.write_file(&out_path, &contents) {
                Ok(()) => {
                    self.host.log(
                        ThemeLogLevel::Debug,
                        format!("finished writing {byte_len} bytes to {out_path}"),
                    );
                }
                Err(_) => {
                    self.host.log(
                        ThemeLogLevel::Error,
                        format!("unable to write {byte_len} bytes to {out_path}"),
                    );
                    return false;
                }
            }
        }

        true
    }

    /// Removes temporary extracted files (`ThemeLoader::deleteTempFiles`).
    pub fn delete_temp_files(&mut self, path: &str) {
        self.host.rm_dir(path);
    }

    /// Parses `xml_file` and builds the theme (`ThemeLoader::parse`).
    pub fn parse(&mut self, path: &str, xml_file: &str) -> bool {
        self.host
            .log(ThemeLogLevel::Debug, format!("using skin file: {xml_file}"));

        let Some(data) = self.host.parse_skin(xml_file, path) else {
            return false;
        };

        self.host.build_and_store_theme(data, path)
    }

    /// Returns the parent directory of `full_path` (`ThemeLoader::getFilePath`).
    pub fn get_file_path(&self, full_path: &str) -> String {
        get_file_path_with_sep(full_path, self.host.dir_separator())
    }

    /// Recursively searches `root_dir` for `file_name` (`ThemeLoader::findFile`).
    pub fn find_file(&mut self, root_dir: &str, file_name: &str) -> Option<String> {
        let sep = self.host.dir_separator().to_string();
        let entries = match self.host.read_dir(root_dir) {
            Ok(list) => list,
            Err(_) => {
                self.host.log(
                    ThemeLogLevel::Debug,
                    format!("cannot open directory {root_dir}"),
                );
                return None;
            }
        };

        for entry_name in entries {
            if entry_name == "." || entry_name == ".." {
                continue;
            }
            let new_uri = format!("{root_dir}{sep}{entry_name}");
            if self.host.is_dir(&new_uri) {
                if let Some(found) = self.find_file(&new_uri, file_name) {
                    return Some(found);
                }
            } else if entry_name == file_name {
                return Some(new_uri);
            }
        }

        None
    }

    /// Allocates a unique temporary directory (`ThemeLoader::getTmpDir`).
    pub fn get_tmp_dir(&mut self) -> String {
        self.host.get_tmp_dir()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    struct MockStream {
        is_archive: bool,
        entries: Vec<(String, Vec<u8>)>,
        payload: Vec<u8>,
        cursor: usize,
    }

    struct MockThemeHost {
        sep: String,
        resources: Vec<String>,
        files: BTreeMap<String, Vec<u8>>,
        dirs: BTreeSet<String>,
        archives: BTreeMap<String, Vec<(String, Vec<u8>)>>,
        streams: BTreeMap<u64, MockStream>,
        next_stream_id: u64,
        tmp_counter: u64,
        logs: Vec<ThemeLogMessage>,
        theme: Option<LoadedTheme>,
        config: BTreeMap<String, String>,
        reject_backslash: bool,
    }

    impl MockThemeHost {
        fn new(sep: &str) -> Self {
            let mut dirs = BTreeSet::new();
            dirs.insert("/".to_string());
            Self {
                sep: sep.to_string(),
                resources: Vec::new(),
                files: BTreeMap::new(),
                dirs,
                archives: BTreeMap::new(),
                streams: BTreeMap::new(),
                next_stream_id: 1,
                tmp_counter: 1,
                logs: Vec::new(),
                theme: None,
                config: BTreeMap::new(),
                reject_backslash: true,
            }
        }

        fn normalize(&self, path: &str) -> String {
            path.replace('\\', "/")
        }

        fn add_dir(&mut self, dir: &str) {
            let norm = self.normalize(dir);
            let mut cur = String::new();
            for part in norm.split('/') {
                if part.is_empty() {
                    if cur.is_empty() {
                        cur.push('/');
                        self.dirs.insert(cur.clone());
                    }
                    continue;
                }
                if cur == "/" {
                    cur.push_str(part);
                } else if cur.is_empty() {
                    cur.push_str(part);
                } else {
                    cur.push('/');
                    cur.push_str(part);
                }
                self.dirs.insert(cur.clone());
            }
        }

        fn add_file(&mut self, path: &str, data: &[u8]) {
            let norm = self.normalize(path);
            if let Some(pos) = norm.rfind('/') {
                let parent = if pos == 0 { "/" } else { &norm[..pos] };
                self.add_dir(parent);
            }
            self.files.insert(norm, data.to_vec());
        }
    }

    impl ThemeHost for MockThemeHost {
        fn log(&mut self, level: ThemeLogLevel, message: String) {
            self.logs.push(ThemeLogMessage { level, message });
        }

        fn dir_separator(&self) -> &str {
            &self.sep
        }

        fn resource_paths(&self) -> Vec<String> {
            self.resources.clone()
        }

        fn path_exists(&self, path: &str) -> bool {
            let norm = self.normalize(path);
            self.files.contains_key(&norm) || self.dirs.contains(&norm)
        }

        fn is_dir(&self, path: &str) -> bool {
            let norm = self.normalize(path);
            self.dirs.contains(&norm)
        }

        fn read_dir(&mut self, dir_path: &str) -> VlcResult<Vec<String>> {
            let norm = self.normalize(dir_path);
            if !self.dirs.contains(&norm) {
                return Err(VlcError::NotFound(dir_path.to_string()));
            }
            let prefix = if norm == "/" {
                "/".to_string()
            } else {
                format!("{norm}/")
            };
            let mut names = BTreeSet::new();
            for key in self.dirs.iter().chain(self.files.keys()) {
                if let Some(rest) = key.strip_prefix(&prefix) {
                    if let Some(first) = rest.split('/').next()
                        && !first.is_empty()
                    {
                        names.insert(first.to_string());
                    }
                }
            }
            Ok(names.into_iter().collect())
        }

        fn make_dir(&mut self, dir_path: &str) -> VlcResult<()> {
            self.add_dir(dir_path);
            Ok(())
        }

        fn rm_dir(&mut self, path: &str) {
            let norm = self.normalize(path);
            let prefix = format!("{norm}/");
            self.files
                .retain(|k, _| k != &norm && !k.starts_with(&prefix));
            self.dirs
                .retain(|k| k != &norm && !k.starts_with(&prefix));
        }

        fn get_tmp_dir(&mut self) -> String {
            let id = self.tmp_counter;
            self.tmp_counter += 1;
            let dir = format!("/tmp/vlt{id:06}");
            self.add_dir(&dir);
            dir
        }

        fn write_file(&mut self, path: &str, contents: &[u8]) -> VlcResult<()> {
            self.add_file(path, contents);
            Ok(())
        }

        fn open_stream_url(&mut self, uri: &str) -> VlcResult<u64> {
            let id = self.next_stream_id;
            self.next_stream_id += 1;
            if let Some(entries) = self.archives.get(uri).cloned() {
                self.streams.insert(
                    id,
                    MockStream {
                        is_archive: true,
                        entries,
                        payload: Vec::new(),
                        cursor: 0,
                    },
                );
                return Ok(id);
            }
            if let Some(path) = uri.strip_prefix("file://")
                && self.files.contains_key(path)
            {
                self.streams.insert(
                    id,
                    MockStream {
                        is_archive: false,
                        entries: Vec::new(),
                        payload: Vec::new(),
                        cursor: 0,
                    },
                );
                return Ok(id);
            }
            Err(VlcError::NotFound(uri.to_string()))
        }

        fn attach_and_read_dir(
            &mut self,
            stream_id: u64,
            _item_mrl: &str,
            _trusted_options: &[&str],
        ) -> VlcResult<StreamDirectoryAttach> {
            let stream = self
                .streams
                .get(&stream_id)
                .ok_or_else(|| VlcError::NoObj)?;
            if !stream.is_archive {
                return Ok(StreamDirectoryAttach::NotADirectory);
            }
            let entries = stream
                .entries
                .iter()
                .enumerate()
                .map(|(idx, (name, _))| ArchiveEntry {
                    name: name.clone(),
                    uri: format!("mem://entry/{stream_id}/{idx}"),
                })
                .collect();
            Ok(StreamDirectoryAttach::Attached(entries))
        }

        fn open_stream_mrl(&mut self, mrl: &str) -> VlcResult<u64> {
            let rest = mrl
                .strip_prefix("mem://entry/")
                .ok_or_else(|| VlcError::NotFound(mrl.to_string()))?;
            let (sid_str, idx_str) = rest
                .split_once('/')
                .ok_or_else(|| VlcError::InvalidArg(mrl.to_string()))?;
            let sid: u64 = sid_str
                .parse()
                .map_err(|_| VlcError::InvalidArg(mrl.to_string()))?;
            let idx: usize = idx_str
                .parse()
                .map_err(|_| VlcError::InvalidArg(mrl.to_string()))?;
            let payload = self
                .streams
                .get(&sid)
                .and_then(|s| s.entries.get(idx))
                .map(|(_, data)| data.clone())
                .ok_or_else(|| VlcError::NotFound(mrl.to_string()))?;

            let new_id = self.next_stream_id;
            self.next_stream_id += 1;
            self.streams.insert(
                new_id,
                MockStream {
                    is_archive: false,
                    entries: Vec::new(),
                    payload,
                    cursor: 0,
                },
            );
            Ok(new_id)
        }

        fn read_stream(&mut self, stream_id: u64, buf: &mut [u8]) -> VlcResult<usize> {
            let stream = self.streams.get_mut(&stream_id).ok_or(VlcError::NoObj)?;
            if stream.cursor >= stream.payload.len() {
                return Ok(0);
            }
            let n = (stream.payload.len() - stream.cursor).min(buf.len());
            buf[..n].copy_from_slice(&stream.payload[stream.cursor..stream.cursor + n]);
            stream.cursor += n;
            Ok(n)
        }

        fn close_stream(&mut self, stream_id: u64) {
            self.streams.remove(&stream_id);
        }

        fn parse_skin(&mut self, xml_file: &str, path: &str) -> Option<ParsedSkinData> {
            let norm = self.normalize(xml_file);
            let bytes = self.files.get(&norm)?;
            let text = std::str::from_utf8(bytes).ok()?;
            if !text.contains("<Theme") {
                return None;
            }
            Some(ParsedSkinData {
                xml_file: xml_file.to_string(),
                base_path: path.to_string(),
                summary: text.to_string(),
            })
        }

        fn build_and_store_theme(&mut self, data: ParsedSkinData, path: &str) -> bool {
            self.theme = Some(LoadedTheme {
                data,
                base_path: path.to_string(),
                config_loaded: false,
            });
            true
        }

        fn has_theme(&self) -> bool {
            self.theme.is_some()
        }

        fn load_theme_config(&mut self) {
            if let Some(theme) = &mut self.theme {
                theme.config_loaded = true;
            }
        }

        fn config_put_psz(&mut self, key: &str, value: &str) {
            self.config.insert(key.to_string(), value.to_string());
        }

        fn reject_backslash_in_archive_names(&self) -> bool {
            self.reject_backslash
        }
    }

    #[test]
    fn test_file_path_and_uri_security() {
        assert_eq!(get_file_path_with_sep("/skins/dark/theme.xml", "/"), "/skins/dark");
        assert_eq!(get_file_path_with_sep("/skins/dark/", "/"), "/skins/dark/");
        assert_eq!(get_file_path_with_sep("/", "/"), "/");
        assert_eq!(get_file_path_with_sep("theme.xml", "/"), "");
        assert_eq!(
            get_file_path_with_sep("C:\\skins\\dark\\theme.xml", "\\"),
            "C:\\skins\\dark"
        );

        assert_eq!(
            path_to_file_uri("/tmp/vlt001").unwrap(),
            "file:///tmp/vlt001"
        );
        assert_eq!(
            path_to_file_uri("C:\\Skins\\My Skin.vlt").unwrap(),
            "file:///C:/Skins/My%20Skin.vlt"
        );
        assert!(path_to_file_uri("relative/path.vlt").is_err());

        let base = "file:///tmp/vlt001/";
        assert_eq!(
            validate_archive_member_path("sub/theme.xml", base, true).unwrap(),
            "file:///tmp/vlt001/sub/theme.xml"
        );
        assert_eq!(
            validate_archive_member_path("a?b#c/100%.png", base, true).unwrap(),
            "file:///tmp/vlt001/a%3Fb%23c/100%25.png"
        );
        assert!(validate_archive_member_path("../../etc/passwd", base, true).is_err());
        assert!(validate_archive_member_path("/etc/passwd", base, true).is_err());
        assert!(validate_archive_member_path("sub\\evil.xml", base, true).is_err());
    }

    #[test]
    fn test_load_archive_theme_xml_and_cleanup() {
        let mut host = MockThemeHost::new("/");
        let archive_path = "/skins/default.vlt";
        host.add_file(archive_path, b"fake-tar-gz");
        let uri = path_to_file_uri(archive_path).unwrap();
        // Include a >1024-byte payload to exercise chunked reading
        let mut xml_payload = b"<Theme version=\"2.0\">".to_vec();
        xml_payload.extend(std::iter::repeat_n(b' ', 1500));
        xml_payload.extend_from_slice(b"</Theme>");

        host.archives.insert(
            uri,
            vec![
                ("default/theme.xml".to_string(), xml_payload),
                ("default/main.png".to_string(), vec![1, 2, 3, 4]),
            ],
        );

        let mut loader = ThemeLoader::new(host);
        assert!(loader.load(archive_path));

        let host = loader.into_host();
        let theme = host.theme.as_ref().expect("theme must be loaded");
        assert!(theme.config_loaded);
        assert_eq!(theme.base_path, "/tmp/vlt000001/default");
        assert_eq!(
            host.config.get(SKINS2_LAST_CONFIG_KEY).map(String::as_str),
            Some(archive_path)
        );
        // Temporary extraction directory must have been removed
        assert!(!host.path_exists("/tmp/vlt000001"));
    }

    #[test]
    fn test_winamp2_and_plain_xml_fallbacks() {
        // 1. Winamp2 skin archive fallback (no theme.xml, has main.bmp -> uses winamp2.xml)
        let mut host = MockThemeHost::new("/");
        host.resources.push("/usr/share/vlc/skins2".to_string());
        host.add_file("/usr/share/vlc/skins2/winamp2.xml", b"<Theme name=\"wa2\"/>");
        let wsz_path = "/skins/classic.wsz";
        host.add_file(wsz_path, b"zip-bytes");
        let wsz_uri = path_to_file_uri(wsz_path).unwrap();
        host.archives.insert(
            wsz_uri,
            vec![("skin/main.bmp".to_string(), b"BM".to_vec())],
        );

        let mut loader = ThemeLoader::new(host);
        assert!(loader.load(wsz_path));
        let host = loader.into_host();
        let theme = host.theme.as_ref().unwrap();
        assert_eq!(theme.data.xml_file, "/usr/share/vlc/skins2/winamp2.xml");
        assert_eq!(theme.base_path, "/tmp/vlt000001/skin");

        // 2. Direct XML file fallback (stream_directory attach returns NotADirectory)
        let mut host2 = MockThemeHost::new("/");
        let xml_path = "/skins/custom/theme.xml";
        host2.add_file(xml_path, b"<Theme name=\"direct\"/>");
        let mut loader2 = ThemeLoader::new(host2);
        assert!(loader2.load(xml_path));
        let host2 = loader2.into_host();
        let theme2 = host2.theme.as_ref().unwrap();
        assert_eq!(theme2.data.xml_file, xml_path);
        assert_eq!(theme2.base_path, "/skins/custom");
        assert_eq!(
            host2.config.get(SKINS2_LAST_CONFIG_KEY).map(String::as_str),
            Some(xml_path)
        );
    }

    #[test]
    fn test_missing_file_and_zip_slip_rejection() {
        let host = MockThemeHost::new("/");
        let mut loader = ThemeLoader::new(host);
        assert!(!loader.load("/does/not/exist.vlt"));
        assert!(!loader.host().has_theme());

        let mut host2 = MockThemeHost::new("/");
        let bad_vlt = "/skins/evil.vlt";
        host2.add_file(bad_vlt, b"bad-archive");
        let bad_uri = path_to_file_uri(bad_vlt).unwrap();
        host2.archives.insert(
            bad_uri,
            vec![("../../outside.xml".to_string(), b"<Theme/>".to_vec())],
        );

        let mut loader2 = ThemeLoader::new(host2);
        assert!(!loader2.load(bad_vlt));
        let host2 = loader2.into_host();
        assert!(!host2.has_theme());
        assert!(!host2.config.contains_key(SKINS2_LAST_CONFIG_KEY));
        assert!(!host2.path_exists("/tmp/vlt000001"));
    }
}
