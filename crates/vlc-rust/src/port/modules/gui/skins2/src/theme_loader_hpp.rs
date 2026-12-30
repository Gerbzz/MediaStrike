//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/theme_loader.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/src/theme_loader.hpp` (VideoLAN `vlc`)
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Provides the `ThemeLoader` skin theme loader interface and orchestration logic
//! for locating, extracting, validating, and parsing VLC skins2 theme packages
//! (`.vlt` tar.gz/zip archives, Winamp2 skins via `winamp2.xml`, or standalone XML).

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::prelude::*;

/// Default skins2 XML descriptor filename inside an extracted theme archive.
pub const DEFAULT_XML_FILE: &str = "theme.xml";

/// Fallback XML descriptor used when loading a Winamp2 skin (`main.bmp`).
pub const WINAMP2_XML_FILE: &str = "winamp2.xml";

/// Marker bitmap filename identifying a Winamp2 classic skin archive.
pub const WINAMP2_MAIN_BMP: &str = "main.bmp";

/// VLC configuration key storing the path of the most recently loaded skin.
pub const SKINS2_LAST_CONFIG_KEY: &str = "skins2-last";

static TMP_DIR_SEQ: AtomicU64 = AtomicU64::new(1);

/// Kind of skin XML descriptor discovered during loading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeKind {
    /// Standard VLC skins2 XML (`theme.xml` or standalone `.xml`).
    Skins2Xml,
    /// Classic Winamp2 skin (`main.bmp` paired with `winamp2.xml`).
    Winamp2,
}

/// Phase of the `ThemeLoader` state machine.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ThemeLoadState {
    #[default]
    Idle,
    CheckingSource,
    ExtractingArchive,
    SearchingDescriptor,
    ParsingXml,
    Loaded,
    Failed(String),
}

/// Safe Rust equivalent of `SkinObject`'s `intf_thread_t *` interface context
/// needed by `ThemeLoader`.
#[derive(Debug, Clone, Default)]
pub struct SkinIntfContext {
    /// Directory separator used for legacy path splitting (`'/'` or `'\\'`).
    pub dir_separator: char,
    /// Search paths where shared skins2 resources such as `winamp2.xml` live.
    pub resource_paths: Vec<PathBuf>,
    /// Last loaded skin path persisted under `skins2-last`.
    pub last_skin: Option<String>,
    /// Whether `Theme::loadConfig()` has been invoked for the active theme.
    pub theme_config_loaded: bool,
    /// Key/value metadata associated with the interface configuration.
    pub config: VlcMeta,
}

impl SkinIntfContext {
    /// Creates a new `SkinIntfContext` with platform-appropriate defaults.
    pub fn new() -> Self {
        Self {
            dir_separator: std::path::MAIN_SEPARATOR,
            resource_paths: Vec::new(),
            last_skin: None,
            theme_config_loaded: false,
            config: VlcMeta::new(),
        }
    }

    /// Creates a `SkinIntfContext` with an explicit directory separator and resource paths.
    pub fn with_resources(dir_separator: char, resource_paths: Vec<PathBuf>) -> Self {
        Self {
            dir_separator,
            resource_paths,
            last_skin: None,
            theme_config_loaded: false,
            config: VlcMeta::new(),
        }
    }
}

/// Base trait mirroring `SkinObject` from `modules/gui/skins2/src/skin_common.hpp`.
pub trait SkinObject {
    /// Returns a shared reference to the owning interface context (`getIntf()`).
    fn get_intf(&self) -> &SkinIntfContext;

    /// Returns a mutable reference to the owning interface context.
    fn get_intf_mut(&mut self) -> &mut SkinIntfContext;
}

/// Abstraction for archive extraction and XML skin parsing used by `ThemeLoader`.
///
/// Upstream `ThemeLoader` delegates archive reading to `vlc_stream_directory_Attach`
/// and XML building to `SkinParser` + `Builder`. Implementations of this trait
/// provide those two operations without coupling `theme_loader_hpp` to sibling
/// modules.
pub trait ThemeBackend {
    /// Extracts entries from `archive_path` into `temp_dir`.
    fn unarchive(&mut self, archive_path: &Path, temp_dir: &Path) -> VlcResult<()>;

    /// Parses `xml_file` using `base_path` as the asset root directory.
    fn parse_theme(&mut self, base_path: &Path, xml_file: &Path) -> VlcResult<()>;

    /// Hook invoked after a theme has been parsed, corresponding to `p_theme->loadConfig()`.
    fn on_theme_loaded(&mut self, intf: &mut SkinIntfContext) -> VlcResult<()> {
        intf.theme_config_loaded = true;
        Ok(())
    }
}

/// Default pure-Rust `ThemeBackend` that validates standalone XML files without
/// requiring external archive codecs.
#[derive(Debug, Default)]
pub struct DefaultXmlBackend;

impl ThemeBackend for DefaultXmlBackend {
    fn unarchive(&mut self, archive_path: &Path, _temp_dir: &Path) -> VlcResult<()> {
        Err(VlcError::Unsupported(format!(
            "no archive extractor registered for {}",
            archive_path.display()
        )))
    }

    fn parse_theme(&mut self, _base_path: &Path, xml_file: &Path) -> VlcResult<()> {
        let contents = fs::read_to_string(xml_file)
            .map_err(|err| VlcError::Io(format!("{}: {err}", xml_file.display())))?;
        let trimmed = contents.trim_start();
        if trimmed.is_empty() || !trimmed.starts_with('<') {
            return Err(VlcError::InvalidArg(format!(
                "{} does not appear to be a valid XML skin file",
                xml_file.display()
            )));
        }
        Ok(())
    }
}

/// Summary of a successfully loaded skin theme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedThemeInfo {
    /// Original UTF-8 filename passed to `ThemeLoader::load`.
    pub source_file: String,
    /// Asset base directory passed to `parse`.
    pub base_path: PathBuf,
    /// XML descriptor path that was parsed.
    pub xml_file: PathBuf,
    /// Whether the theme came from an extracted archive or a direct XML file.
    pub extracted_from_archive: bool,
    /// Detected theme descriptor kind.
    pub kind: ThemeKind,
}

/// Pure-Rust port of `class ThemeLoader : public SkinObject`
/// (`modules/gui/skins2/src/theme_loader.hpp`).
pub struct ThemeLoader<B: ThemeBackend = DefaultXmlBackend> {
    intf: SkinIntfContext,
    backend: B,
    state: ThemeLoadState,
    last_loaded: Option<LoadedThemeInfo>,
}

impl ThemeLoader<DefaultXmlBackend> {
    /// Constructs a `ThemeLoader` with `DefaultXmlBackend`, mirroring
    /// `ThemeLoader( intf_thread_t *pIntf )`.
    pub fn new(intf: SkinIntfContext) -> Self {
        Self::with_backend(intf, DefaultXmlBackend)
    }
}

impl<B: ThemeBackend> ThemeLoader<B> {
    /// Constructs a `ThemeLoader` with an explicit `ThemeBackend`.
    pub fn with_backend(intf: SkinIntfContext, backend: B) -> Self {
        Self {
            intf,
            backend,
            state: ThemeLoadState::Idle,
            last_loaded: None,
        }
    }

    /// Returns the current state of the loader state machine.
    pub fn state(&self) -> &ThemeLoadState {
        &self.state
    }

    /// Returns details about the most recently loaded theme, if any.
    pub fn last_loaded(&self) -> Option<&LoadedThemeInfo> {
        self.last_loaded.as_ref()
    }

    /// Returns a reference to the underlying backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Returns a mutable reference to the underlying backend.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Loads a skin from a UTF-8 file path (`bool load( const std::string &fileName )`).
    ///
    /// Mirrors upstream behavior:
    /// 1. Verifies the file exists.
    /// 2. Attempts archive extraction (`extract`); if that fails, falls back to
    ///    parsing `file_name` directly as an XML skin file.
    /// 3. Invokes `on_theme_loaded` (`p_theme->loadConfig()`) and persists
    ///    `skins2-last` in the interface configuration.
    pub fn load(&mut self, file_name: &str) -> bool {
        self.load_result(file_name).is_ok()
    }

    /// Result-returning counterpart of [`Self::load`] with structured diagnostics.
    pub fn load_result(&mut self, file_name: &str) -> VlcResult<LoadedThemeInfo> {
        if file_name.is_empty() {
            let err = VlcError::InvalidArg("theme file name cannot be empty".to_string());
            self.state = ThemeLoadState::Failed(err.to_string());
            return Err(err);
        }

        self.state = ThemeLoadState::CheckingSource;
        let source_path = Path::new(file_name);
        if fs::metadata(source_path).is_err() {
            let err = VlcError::NotFound(file_name.to_string());
            self.state = ThemeLoadState::Failed(err.to_string());
            return Err(err);
        }

        let base_path_str = self.get_file_path(file_name);
        let base_path = if base_path_str.is_empty() {
            PathBuf::from(".")
        } else {
            PathBuf::from(&base_path_str)
        };

        let loaded_info = match self.extract_result(file_name) {
            Ok(info) => info,
            Err(_) => {
                self.parse_result(&base_path, source_path)?;
                LoadedThemeInfo {
                    source_file: file_name.to_string(),
                    base_path,
                    xml_file: source_path.to_path_buf(),
                    extracted_from_archive: false,
                    kind: ThemeKind::Skins2Xml,
                }
            }
        };

        self.backend.on_theme_loaded(&mut self.intf)?;
        self.intf.last_skin = Some(file_name.to_string());
        self.intf.config.set(SKINS2_LAST_CONFIG_KEY, file_name);
        self.state = ThemeLoadState::Loaded;
        self.last_loaded = Some(loaded_info.clone());

        Ok(loaded_info)
    }

    /// Extracts files from an archive (tar.gz / zip) into a unique temporary
    /// directory, locates `theme.xml` (or `main.bmp` + `winamp2.xml`), parses
    /// the theme, and cleans up the temporary directory.
    pub fn extract(&mut self, file_name: &str) -> bool {
        self.extract_result(file_name).is_ok()
    }

    fn extract_result(&mut self, file_name: &str) -> VlcResult<LoadedThemeInfo> {
        self.state = ThemeLoadState::ExtractingArchive;
        let temp_path = self.get_tmp_dir()?;

        if let Err(err) = self.unarchive(file_name, &temp_path) {
            let _ = self.delete_temp_files(&temp_path);
            self.state = ThemeLoadState::Failed(err.to_string());
            return Err(err);
        }

        self.state = ThemeLoadState::SearchingDescriptor;
        let outcome = self.find_and_parse_extracted(file_name, &temp_path);

        // Always clean up temporary files, matching upstream `deleteTempFiles( tempPath )`.
        let _ = self.delete_temp_files(&temp_path);

        if let Err(ref err) = outcome {
            self.state = ThemeLoadState::Failed(err.to_string());
        }
        outcome
    }

    fn find_and_parse_extracted(
        &mut self,
        source_file: &str,
        temp_path: &Path,
    ) -> VlcResult<LoadedThemeInfo> {
        if let Some(xml_file) = self.find_file(temp_path, DEFAULT_XML_FILE) {
            let xml_str = xml_file.to_string_lossy();
            let base_str = self.get_file_path(&xml_str);
            let base_path = if base_str.is_empty() {
                temp_path.to_path_buf()
            } else {
                PathBuf::from(base_str)
            };
            self.parse_result(&base_path, &xml_file)?;
            return Ok(LoadedThemeInfo {
                source_file: source_file.to_string(),
                base_path,
                xml_file,
                extracted_from_archive: true,
                kind: ThemeKind::Skins2Xml,
            });
        }

        if let Some(main_bmp) = self.find_file(temp_path, WINAMP2_MAIN_BMP) {
            let bmp_str = main_bmp.to_string_lossy();
            let base_str = self.get_file_path(&bmp_str);
            let base_path = if base_str.is_empty() {
                temp_path.to_path_buf()
            } else {
                PathBuf::from(base_str)
            };

            let resource_paths = self.intf.resource_paths.clone();
            for res_dir in &resource_paths {
                if let Some(winamp_xml) = self.find_file(res_dir, WINAMP2_XML_FILE) {
                    self.parse_result(&base_path, &winamp_xml)?;
                    return Ok(LoadedThemeInfo {
                        source_file: source_file.to_string(),
                        base_path,
                        xml_file: winamp_xml,
                        extracted_from_archive: true,
                        kind: ThemeKind::Winamp2,
                    });
                }
            }
        }

        Err(VlcError::NotFound(format!(
            "no XML found in theme {source_file}"
        )))
    }

    /// Unarchives `file_name` into `temp_path` via the configured `ThemeBackend`.
    pub fn unarchive(&mut self, file_name: &str, temp_path: &Path) -> VlcResult<()> {
        self.backend.unarchive(Path::new(file_name), temp_path)
    }

    /// Recursively removes the temporary extraction directory (`deleteTempFiles`).
    pub fn delete_temp_files(&self, path: &Path) -> VlcResult<()> {
        if path.exists() {
            fs::remove_dir_all(path)
                .map_err(|err| VlcError::Io(format!("remove {}: {err}", path.display())))?;
        }
        Ok(())
    }

    /// Creates and returns a unique temporary directory prefixed with `vlt`
    /// (`std::string getTmpDir()`).
    pub fn get_tmp_dir(&self) -> VlcResult<PathBuf> {
        let base = std::env::temp_dir();
        let pid = std::process::id();
        for _ in 0..64 {
            let seq = TMP_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
            let candidate = base.join(format!("vlt_{pid}_{seq}"));
            match fs::create_dir(&candidate) {
                Ok(()) => return Ok(candidate),
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(err) => {
                    return Err(VlcError::Io(format!(
                        "create temp dir {}: {err}",
                        candidate.display()
                    )));
                }
            }
        }
        Err(VlcError::Io(
            "failed to allocate unique temporary directory".to_string(),
        ))
    }

    /// Parses the XML file and builds the skin (`bool parse( const std::string &path, const std::string &xmlFile )`).
    pub fn parse(&mut self, path: &Path, xml_file: &Path) -> bool {
        self.parse_result(path, xml_file).is_ok()
    }

    fn parse_result(&mut self, path: &Path, xml_file: &Path) -> VlcResult<()> {
        self.state = ThemeLoadState::ParsingXml;
        self.backend.parse_theme(path, xml_file)
    }

    /// Recursively searches `root_dir` for the first file matching `file_name`
    /// (`bool findFile( const std::string &rootDir, const std::string &rFileName, std::string &themeFilePath )`).
    pub fn find_file(&self, root_dir: &Path, file_name: &str) -> Option<PathBuf> {
        let entries = fs::read_dir(root_dir).ok()?;
        let mut subdirs = Vec::new();

        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_dir() {
                subdirs.push(path);
            } else if entry.file_name().to_string_lossy() == file_name {
                return Some(path);
            }
        }

        for dir in subdirs {
            if let Some(found) = self.find_file(&dir, file_name) {
                return Some(found);
            }
        }

        None
    }

    /// Returns the base path of a file (`std::string getFilePath( const std::string &rFullPath )`).
    ///
    /// Matches upstream `ThemeLoader::getFilePath` semantics:
    /// - Finds the last occurrence of the configured directory separator.
    /// - If found strictly before the final character, returns the slice before it.
    /// - If found as the final character, returns `full_path` unchanged.
    /// - If no separator is found, returns an empty string.
    pub fn get_file_path(&self, full_path: &str) -> String {
        let sep = self.intf.dir_separator;
        match full_path.rfind(sep) {
            Some(pos) => {
                if pos < full_path.len() - sep.len_utf8() {
                    full_path[..pos].to_string()
                } else {
                    full_path.to_string()
                }
            }
            None => String::new(),
        }
    }
}

impl<B: ThemeBackend> SkinObject for ThemeLoader<B> {
    fn get_intf(&self) -> &SkinIntfContext {
        &self.intf
    }

    fn get_intf_mut(&mut self) -> &mut SkinIntfContext {
        &mut self.intf
    }
}

/// Validates an archive member path against `temp_root` to prevent path-traversal
/// attacks, mirroring the URI resolution check in upstream `ThemeLoader::unarchive`.
pub fn validate_archive_entry_path(temp_root: &Path, entry_name: &str) -> VlcResult<PathBuf> {
    if entry_name.is_empty() {
        return Err(VlcError::InvalidArg("empty archive entry name".to_string()));
    }
    if entry_name.contains('\\') {
        return Err(VlcError::InvalidArg(format!(
            "invalid backslash in archive entry: {entry_name}"
        )));
    }

    let rel = Path::new(entry_name);
    let mut normalized = PathBuf::new();
    for component in rel.components() {
        match component {
            Component::Normal(part) => normalized.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(VlcError::InvalidArg(format!(
                    "invalid resolved path from archive: {entry_name}"
                )));
            }
        }
    }

    if normalized.as_os_str().is_empty() {
        return Err(VlcError::InvalidArg(format!(
            "archive entry resolves to empty path: {entry_name}"
        )));
    }

    Ok(temp_root.join(normalized))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockArchiveBackend {
        create_winamp: bool,
        parsed_files: Vec<(PathBuf, PathBuf)>,
    }

    impl ThemeBackend for MockArchiveBackend {
        fn unarchive(&mut self, _archive_path: &Path, temp_dir: &Path) -> VlcResult<()> {
            let sub = temp_dir.join("nested");
            fs::create_dir_all(&sub).map_err(|e| VlcError::Io(e.to_string()))?;
            if self.create_winamp {
                fs::write(sub.join(WINAMP2_MAIN_BMP), b"BM")
                    .map_err(|e| VlcError::Io(e.to_string()))?;
            } else {
                fs::write(sub.join(DEFAULT_XML_FILE), b"<Theme/>")
                    .map_err(|e| VlcError::Io(e.to_string()))?;
            }
            Ok(())
        }

        fn parse_theme(&mut self, base_path: &Path, xml_file: &Path) -> VlcResult<()> {
            self.parsed_files
                .push((base_path.to_path_buf(), xml_file.to_path_buf()));
            Ok(())
        }
    }

    #[test]
    fn get_file_path_matches_upstream_semantics() {
        let mut ctx = SkinIntfContext::new();
        ctx.dir_separator = '/';
        let loader = ThemeLoader::new(ctx);

        assert_eq!(loader.get_file_path("/a/b/theme.xml"), "/a/b");
        assert_eq!(loader.get_file_path("/a/b/"), "/a/b/");
        assert_eq!(loader.get_file_path("theme.xml"), "");
    }

    #[test]
    fn archive_entry_path_validation_blocks_traversal() {
        let root = Path::new("tmp_vlt");
        assert_eq!(
            validate_archive_entry_path(root, "sub/theme.xml").unwrap(),
            root.join("sub").join("theme.xml")
        );
        assert!(validate_archive_entry_path(root, "../evil.xml").is_err());
        assert!(validate_archive_entry_path(root, "/etc/passwd").is_err());
        assert!(validate_archive_entry_path(root, "dir\\file.png").is_err());
    }

    #[test]
    fn find_file_discovers_nested_descriptor_and_cleans_up() {
        let loader = ThemeLoader::new(SkinIntfContext::new());
        let tmp = loader.get_tmp_dir().expect("create temp dir");
        let nested = tmp.join("skin").join("inner");
        fs::create_dir_all(&nested).unwrap();
        let target = nested.join(DEFAULT_XML_FILE);
        fs::write(&target, b"<Theme/>").unwrap();

        let found = loader.find_file(&tmp, DEFAULT_XML_FILE);
        assert_eq!(found.as_deref(), Some(target.as_path()));

        loader.delete_temp_files(&tmp).expect("cleanup temp dir");
        assert!(!tmp.exists());
    }

    #[test]
    fn load_handles_direct_xml_and_archive_with_config_retention() {
        let helper = ThemeLoader::new(SkinIntfContext::new());
        let work = helper.get_tmp_dir().unwrap();

        // 1. Direct XML fallback when unarchiving fails
        let direct_xml = work.join("custom.xml");
        fs::write(&direct_xml, b"<?xml version=\"1.0\"?><Theme/>").unwrap();
        let mut xml_loader = ThemeLoader::new(SkinIntfContext::new());
        let direct_str = direct_xml.to_string_lossy().into_owned();
        let info = xml_loader.load_result(&direct_str).expect("load direct xml");
        assert!(!info.extracted_from_archive);
        assert_eq!(info.kind, ThemeKind::Skins2Xml);
        assert!(xml_loader.get_intf().theme_config_loaded);
        assert_eq!(
            xml_loader.get_intf().config.get(SKINS2_LAST_CONFIG_KEY),
            Some(direct_str.as_str())
        );

        // 2. Archive extraction path
        let archive = work.join("skin.vlt");
        fs::write(&archive, b"archive-bytes").unwrap();
        let mut archive_loader = ThemeLoader::with_backend(
            SkinIntfContext::new(),
            MockArchiveBackend {
                create_winamp: false,
                parsed_files: Vec::new(),
            },
        );
        let archive_str = archive.to_string_lossy().into_owned();
        let archive_info = archive_loader
            .load_result(&archive_str)
            .expect("load extracted archive");
        assert!(archive_info.extracted_from_archive);
        assert_eq!(archive_loader.backend().parsed_files.len(), 1);
        assert_eq!(*archive_loader.state(), ThemeLoadState::Loaded);

        helper.delete_temp_files(&work).unwrap();
    }
}
