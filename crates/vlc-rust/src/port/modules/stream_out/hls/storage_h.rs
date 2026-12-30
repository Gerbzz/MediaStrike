//! Pure-Rust port of `videolan/vlc` `modules/stream_out/hls/storage.h`.
//!
//! Original C header copyright (C) 2023 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later)
//! as published by the Free Software Foundation; either version 2.1 of the
//! License, or (at your option) any later version.
//!
//! Handy simple storage abstraction to allow seamless support of in-memory or
//! filesystem HLS segment/manifest storage.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::prelude::*;

/// Storage-specific configuration (`struct hls_storage_config`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct HlsStorageConfig {
    /// Segment or manifest file name (used as path component for filesystem storage).
    pub name: String,
    /// MIME type associated with the stored resource (e.g., `"video/mp2t"`, `"application/vnd.apple.mpegurl"`).
    pub mime: String,
}

impl HlsStorageConfig {
    /// Creates a new [`HlsStorageConfig`] with the given resource name and MIME type.
    pub fn new(name: impl Into<String>, mime: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            mime: mime.into(),
        }
    }
}

/// Global HLS output configuration subset needed by storage constructors
/// (`struct hls_config` from `modules/stream_out/hls/hls.h`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct HlsConfig {
    /// Output directory for filesystem-backed storage, or `None` for in-memory storage.
    pub outdir: Option<PathBuf>,
}

impl HlsConfig {
    /// Creates a configuration using in-memory storage (`outdir = None`).
    pub fn in_memory() -> Self {
        Self { outdir: None }
    }

    /// Creates a configuration using filesystem storage under `outdir`.
    pub fn filesystem(outdir: impl Into<PathBuf>) -> Self {
        Self {
            outdir: Some(outdir.into()),
        }
    }

    /// Returns `true` when in-memory storage is enabled (`hls_config_IsMemStorageEnabled`).
    pub fn is_mem_storage_enabled(&self) -> bool {
        self.outdir.is_none()
    }
}

/// Trait mirroring the `hls_storage_t` interface (`mime` + `get_content` + size).
pub trait HlsStorageOps {
    /// Returns the MIME type of the stored resource.
    fn mime(&self) -> &str;

    /// Gets a freshly allocated copy of the whole storage content.
    fn get_content(&self) -> VlcResult<Vec<u8>>;

    /// Returns the total byte size of the stored resource.
    fn get_size(&self) -> usize;
}

#[derive(Debug, Clone, PartialEq)]
enum StorageBackend {
    Memory { blocks: Vec<VlcFrame> },
    Filesystem { path: PathBuf },
}

/// Opaque HLS segment/manifest storage (`hls_storage_t`).
///
/// Supports seamless in-memory (`Vec<VlcFrame>`) and filesystem-backed storage
/// depending on whether [`HlsConfig::outdir`] is configured.
#[derive(Debug, Clone, PartialEq)]
pub struct HlsStorage {
    /// MIME type of the stored HLS segment or manifest (`hls_storage.mime`).
    pub mime: String,
    size: usize,
    backend: StorageBackend,
}

/// Type alias matching the C typedef `hls_storage_t`.
pub type HlsStorageT = HlsStorage;

impl HlsStorage {
    /// Creates an HLS storage from a chain of frames/blocks (`hls_storage_FromBlocks`).
    pub fn from_blocks(
        content: Vec<VlcFrame>,
        config: &HlsStorageConfig,
        hls_config: &HlsConfig,
    ) -> VlcResult<Self> {
        let mut total_size: usize = 0;
        for frame in &content {
            total_size = total_size
                .checked_add(frame.data.len())
                .ok_or(VlcError::NoMem)?;
        }

        if hls_config.is_mem_storage_enabled() {
            Ok(Self {
                mime: config.mime.clone(),
                size: total_size,
                backend: StorageBackend::Memory { blocks: content },
            })
        } else {
            let outdir = hls_config
                .outdir
                .as_deref()
                .ok_or_else(|| VlcError::InvalidArg("missing output directory".into()))?;
            let path = create_storage_path(outdir, &config.name)?;
            let mut file = File::create(&path)
                .map_err(|e| VlcError::Io(format!("failed to create {}: {e}", path.display())))?;
            for frame in &content {
                file.write_all(&frame.data)
                    .map_err(|e| VlcError::Io(format!("failed to write {}: {e}", path.display())))?;
            }
            Ok(Self {
                mime: config.mime.clone(),
                size: total_size,
                backend: StorageBackend::Filesystem { path },
            })
        }
    }

    /// Creates an HLS storage from a contiguous byte buffer (`hls_storage_FromBytes`).
    pub fn from_bytes(
        data: Vec<u8>,
        config: &HlsStorageConfig,
        hls_config: &HlsConfig,
    ) -> VlcResult<Self> {
        let size = data.len();
        if hls_config.is_mem_storage_enabled() {
            Ok(Self {
                mime: config.mime.clone(),
                size,
                backend: StorageBackend::Memory {
                    blocks: if data.is_empty() {
                        Vec::new()
                    } else {
                        vec![VlcFrame::new(data)]
                    },
                },
            })
        } else {
            let outdir = hls_config
                .outdir
                .as_deref()
                .ok_or_else(|| VlcError::InvalidArg("missing output directory".into()))?;
            let path = create_storage_path(outdir, &config.name)?;
            let mut file = File::create(&path)
                .map_err(|e| VlcError::Io(format!("failed to create {}: {e}", path.display())))?;
            file.write_all(&data)
                .map_err(|e| VlcError::Io(format!("failed to write {}: {e}", path.display())))?;
            Ok(Self {
                mime: config.mime.clone(),
                size,
                backend: StorageBackend::Filesystem { path },
            })
        }
    }

    /// Returns the MIME type of the stored resource.
    pub fn mime(&self) -> &str {
        &self.mime
    }

    /// Returns a freshly allocated copy of the entire stored content
    /// (`hls_storage.get_content`).
    pub fn get_content(&self) -> VlcResult<Vec<u8>> {
        match &self.backend {
            StorageBackend::Memory { blocks } => {
                let mut out = Vec::with_capacity(self.size);
                for frame in blocks {
                    out.extend_from_slice(&frame.data);
                }
                Ok(out)
            }
            StorageBackend::Filesystem { path } => {
                let file = File::open(path)
                    .map_err(|e| VlcError::Io(format!("failed to open {}: {e}", path.display())))?;
                let mut out = Vec::with_capacity(self.size);
                file.take(self.size as u64)
                    .read_to_end(&mut out)
                    .map_err(|e| VlcError::Io(format!("failed to read {}: {e}", path.display())))?;
                Ok(out)
            }
        }
    }

    /// Returns the byte size of the storage (`hls_storage_GetSize`).
    pub fn get_size(&self) -> usize {
        self.size
    }

    /// Returns the backing file path if this storage is filesystem-backed, or `None` if in-memory.
    pub fn path(&self) -> Option<&Path> {
        match &self.backend {
            StorageBackend::Memory { .. } => None,
            StorageBackend::Filesystem { path } => Some(path.as_path()),
        }
    }

    /// Returns `true` if this storage is backed by memory rather than the filesystem.
    pub fn is_memory(&self) -> bool {
        matches!(self.backend, StorageBackend::Memory { .. })
    }

    /// Explicitly destroys the storage handle (`hls_storage_Destroy`).
    pub fn destroy(self) {
        drop(self);
    }

    /// Removes the backing file from disk if this storage is filesystem-backed.
    pub fn remove_file(&self) -> VlcResult<()> {
        if let StorageBackend::Filesystem { path } = &self.backend {
            fs::remove_file(path)
                .map_err(|e| VlcError::Io(format!("failed to remove {}: {e}", path.display())))?;
        }
        Ok(())
    }
}

impl HlsStorageOps for HlsStorage {
    fn mime(&self) -> &str {
        self.mime()
    }

    fn get_content(&self) -> VlcResult<Vec<u8>> {
        self.get_content()
    }

    fn get_size(&self) -> usize {
        self.get_size()
    }
}

fn create_storage_path(outdir: &Path, name: &str) -> VlcResult<PathBuf> {
    if name.is_empty() {
        return Err(VlcError::InvalidArg(
            "HLS storage name must not be empty for filesystem storage".into(),
        ));
    }
    Ok(outdir.join(name))
}

/// Creates an HLS opaque storage from a chain of frames/blocks (`hls_storage_FromBlocks`).
pub fn hls_storage_from_blocks(
    content: Vec<VlcFrame>,
    config: &HlsStorageConfig,
    hls_config: &HlsConfig,
) -> VlcResult<HlsStorage> {
    HlsStorage::from_blocks(content, config, hls_config)
}

/// Creates an HLS opaque storage from a byte buffer (`hls_storage_FromBytes`).
pub fn hls_storage_from_bytes(
    data: Vec<u8>,
    config: &HlsStorageConfig,
    hls_config: &HlsConfig,
) -> VlcResult<HlsStorage> {
    HlsStorage::from_bytes(data, config, hls_config)
}

/// Returns the byte size of an HLS storage (`hls_storage_GetSize`).
pub fn hls_storage_get_size(storage: &HlsStorage) -> usize {
    storage.get_size()
}

/// Destroys an HLS storage (`hls_storage_Destroy`).
pub fn hls_storage_destroy(storage: HlsStorage) {
    storage.destroy();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_storage_from_blocks_concatenates_frames() {
        let cfg = HlsStorageConfig::new("seg0.ts", "video/mp2t");
        let hls_cfg = HlsConfig::in_memory();
        let frames = vec![
            VlcFrame::new(b"hello ".to_vec()),
            VlcFrame::new(Vec::new()),
            VlcFrame::new(b"hls".to_vec()),
        ];

        let storage = hls_storage_from_blocks(frames, &cfg, &hls_cfg).unwrap();
        assert!(storage.is_memory());
        assert!(storage.path().is_none());
        assert_eq!(storage.mime(), "video/mp2t");
        assert_eq!(hls_storage_get_size(&storage), 9);
        assert_eq!(storage.get_content().unwrap(), b"hello hls");
        hls_storage_destroy(storage);
    }

    #[test]
    fn memory_storage_from_bytes_handles_empty_and_non_empty() {
        let cfg = HlsStorageConfig::new("index.m3u8", "application/vnd.apple.mpegurl");
        let hls_cfg = HlsConfig::in_memory();

        let empty = hls_storage_from_bytes(Vec::new(), &cfg, &hls_cfg).unwrap();
        assert_eq!(empty.get_size(), 0);
        assert_eq!(empty.get_content().unwrap(), Vec::<u8>::new());

        let payload = b"#EXTM3U\n#EXT-X-VERSION:7\n".to_vec();
        let manifest = hls_storage_from_bytes(payload.clone(), &cfg, &hls_cfg).unwrap();
        assert_eq!(manifest.get_size(), payload.len());
        assert_eq!(manifest.get_content().unwrap(), payload);
        assert_eq!(manifest.mime(), "application/vnd.apple.mpegurl");
    }

    #[test]
    fn filesystem_storage_roundtrip_and_cleanup() {
        let dir = std::env::temp_dir().join(format!("vlc_rust_hls_storage_{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();

        let cfg = HlsStorageConfig::new("seg1.m4s", "video/iso.segment");
        let hls_cfg = HlsConfig::filesystem(&dir);
        let frames = vec![
            VlcFrame::new(b"\x00\x00\x00\x18ftyp".to_vec()),
            VlcFrame::new(b"iso6".to_vec()),
        ];

        let storage = hls_storage_from_blocks(frames, &cfg, &hls_cfg).unwrap();
        assert!(!storage.is_memory());
        assert_eq!(storage.path(), Some(dir.join("seg1.m4s").as_path()));
        assert_eq!(storage.get_size(), 12);
        assert_eq!(storage.get_content().unwrap(), b"\x00\x00\x00\x18ftypiso6");

        storage.remove_file().unwrap();
        let _ = fs::remove_dir(&dir);
    }

    #[test]
    fn filesystem_storage_rejects_empty_name() {
        let dir = std::env::temp_dir();
        let cfg = HlsStorageConfig::new("", "video/mp2t");
        let hls_cfg = HlsConfig::filesystem(dir);

        let err = hls_storage_from_bytes(b"abc".to_vec(), &cfg, &hls_cfg).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
