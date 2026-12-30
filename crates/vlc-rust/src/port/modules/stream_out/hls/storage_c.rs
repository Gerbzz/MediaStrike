//! Pure-Rust port of `videolan/vlc` `modules/stream_out/hls/storage.c`
//! (and accompanying declarations from `modules/stream_out/hls/storage.h` and `hls.h`).
//!
//! Upstream provenance:
//! - Source: `modules/stream_out/hls/storage.c`
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides a unified HLS segment/manifest storage abstraction supporting both
//! in-memory (`Vec<VlcFrame>`) and filesystem-backed (`std::fs::File`) storage.

use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

use crate::prelude::*;

/// Storage-specific configuration (`struct hls_storage_config`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HlsStorageConfig {
    /// Segment or playlist file name (used as the relative filename for filesystem storage).
    pub name: String,
    /// MIME type associated with the stored resource.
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

/// Global HLS stream-output configuration (`struct hls_config` from `hls.h`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HlsConfig {
    pub base_url: Option<String>,
    /// Output directory for filesystem-backed storage; `None` enables in-memory storage.
    pub outdir: Option<PathBuf>,
    pub max_segments: u32,
    pub pace: bool,
    pub segment_length: VlcTick,
    pub max_segment_length: VlcTick,
    pub max_memory: usize,
    pub legacy_codecs: bool,
}

impl HlsConfig {
    /// Returns `true` when in-memory HLS storage is enabled (`outdir.is_none()`).
    pub fn is_mem_storage_enabled(&self) -> bool {
        hls_config_is_mem_storage_enabled(self)
    }
}

/// Mirrors `hls_config_IsMemStorageEnabled`: returns `true` when `outdir` is `None`.
pub fn hls_config_is_mem_storage_enabled(config: &HlsConfig) -> bool {
    config.outdir.is_none()
}

#[derive(Debug, Clone, PartialEq)]
enum StorageBackend {
    Mem { content: Vec<VlcFrame> },
    Fs { path: PathBuf },
}

/// Opaque HLS storage handle (`hls_storage_t` / `struct storage_priv`).
#[derive(Debug, Clone, PartialEq)]
pub struct HlsStorage {
    /// MIME type of the stored resource (`hls_storage_t.mime`).
    pub mime: String,
    size: usize,
    backend: StorageBackend,
}

impl HlsStorage {
    /// Creates an [`HlsStorage`] from a chain of [`VlcFrame`] blocks (`hls_storage_FromBlocks`).
    pub fn from_blocks(
        content: Vec<VlcFrame>,
        config: &HlsStorageConfig,
        hls_config: &HlsConfig,
    ) -> VlcResult<Self> {
        hls_storage_from_blocks(content, config, hls_config)
    }

    /// Creates an [`HlsStorage`] from a raw byte buffer (`hls_storage_FromBytes`).
    pub fn from_bytes(
        data: Vec<u8>,
        config: &HlsStorageConfig,
        hls_config: &HlsConfig,
    ) -> VlcResult<Self> {
        hls_storage_from_bytes(data, config, hls_config)
    }

    /// Returns a fresh copy of the full storage contents (`hls_storage_t.get_content`).
    pub fn get_content(&self) -> VlcResult<Vec<u8>> {
        match &self.backend {
            StorageBackend::Mem { content } => Ok(mem_storage_get_content(content, self.size)),
            StorageBackend::Fs { path } => fs_storage_get_content(path, self.size),
        }
    }

    /// Returns the total byte size of the stored resource (`hls_storage_GetSize`).
    pub fn get_size(&self) -> usize {
        self.size
    }

    /// Returns the MIME type of the stored resource.
    pub fn mime(&self) -> &str {
        &self.mime
    }

    /// Returns `true` if the storage is backed by in-memory blocks.
    pub fn is_in_memory(&self) -> bool {
        matches!(self.backend, StorageBackend::Mem { .. })
    }

    /// Returns the backing filesystem path when using filesystem storage.
    pub fn fs_path(&self) -> Option<&Path> {
        match &self.backend {
            StorageBackend::Fs { path } => Some(path.as_path()),
            StorageBackend::Mem { .. } => None,
        }
    }

    /// Consumes and releases the storage handle (`hls_storage_Destroy`).
    pub fn destroy(self) {
        drop(self);
    }
}

fn mem_storage_get_content(content: &[VlcFrame], size: usize) -> Vec<u8> {
    let mut dest = Vec::with_capacity(size);
    for frame in content {
        dest.extend_from_slice(&frame.data);
    }
    dest
}

fn mem_storage_from_block(content: Vec<VlcFrame>, mime: String) -> VlcResult<HlsStorage> {
    let mut size = 0usize;
    for frame in &content {
        size = size.checked_add(frame.data.len()).ok_or(VlcError::NoMem)?;
    }

    Ok(HlsStorage {
        mime,
        size,
        backend: StorageBackend::Mem { content },
    })
}

fn mem_storage_from_bytes(bytes: Vec<u8>, mime: String) -> VlcResult<HlsStorage> {
    let size = bytes.len();
    let content = vec![VlcFrame::new(bytes)];
    Ok(HlsStorage {
        mime,
        size,
        backend: StorageBackend::Mem { content },
    })
}

fn fs_storage_read(file: &mut File, len: usize) -> VlcResult<Vec<u8>> {
    let mut buf = vec![0u8; len];
    let mut total = 0usize;
    while total < len {
        match file.read(&mut buf[total..]) {
            Ok(0) => break,
            Ok(n) => total += n,
            Err(err) if err.kind() == ErrorKind::Interrupted => continue,
            Err(err) => return Err(VlcError::Io(err.to_string())),
        }
    }
    buf.truncate(total);
    Ok(buf)
}

fn fs_storage_get_content(path: &Path, size: usize) -> VlcResult<Vec<u8>> {
    let mut file = File::open(path).map_err(|err| VlcError::Io(err.to_string()))?;
    fs_storage_read(&mut file, size)
}

fn fs_storage_write(file: &mut File, data: &[u8]) -> VlcResult<()> {
    let mut written = 0usize;
    while written < data.len() {
        match file.write(&data[written..]) {
            Ok(0) => {
                return Err(VlcError::Io(
                    "short write: wrote 0 bytes before completing buffer".to_owned(),
                ));
            }
            Ok(n) => written += n,
            Err(err) if err.kind() == ErrorKind::Interrupted => continue,
            Err(err) => return Err(VlcError::Io(err.to_string())),
        }
    }
    Ok(())
}

fn fs_storage_create_path(outdir: &Path, storage_name: &str) -> PathBuf {
    outdir.join(storage_name)
}

fn fs_storage_open_write(path: &Path) -> VlcResult<File> {
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)
        .map_err(|err| VlcError::Io(err.to_string()))
}

fn fs_storage_from_block(
    content: Vec<VlcFrame>,
    config: &HlsStorageConfig,
    hls_config: &HlsConfig,
) -> VlcResult<HlsStorage> {
    let outdir = hls_config
        .outdir
        .as_deref()
        .ok_or_else(|| VlcError::InvalidArg("filesystem storage requires outdir".to_owned()))?;
    let path = fs_storage_create_path(outdir, &config.name);
    let mut file = fs_storage_open_write(&path)?;

    let mut size = 0usize;
    for frame in &content {
        fs_storage_write(&mut file, &frame.data)?;
        size = size.checked_add(frame.data.len()).ok_or(VlcError::NoMem)?;
    }

    Ok(HlsStorage {
        mime: config.mime.clone(),
        size,
        backend: StorageBackend::Fs { path },
    })
}

fn fs_storage_from_bytes(
    bytes: Vec<u8>,
    config: &HlsStorageConfig,
    hls_config: &HlsConfig,
) -> VlcResult<HlsStorage> {
    let outdir = hls_config
        .outdir
        .as_deref()
        .ok_or_else(|| VlcError::InvalidArg("filesystem storage requires outdir".to_owned()))?;
    let path = fs_storage_create_path(outdir, &config.name);
    let mut file = fs_storage_open_write(&path)?;

    let size = bytes.len();
    fs_storage_write(&mut file, &bytes)?;

    Ok(HlsStorage {
        mime: config.mime.clone(),
        size,
        backend: StorageBackend::Fs { path },
    })
}

/// Create an HLS opaque storage from a chain of blocks (`hls_storage_FromBlocks`).
pub fn hls_storage_from_blocks(
    content: Vec<VlcFrame>,
    config: &HlsStorageConfig,
    hls_config: &HlsConfig,
) -> VlcResult<HlsStorage> {
    if hls_config_is_mem_storage_enabled(hls_config) {
        mem_storage_from_block(content, config.mime.clone())
    } else {
        fs_storage_from_block(content, config, hls_config)
    }
}

/// Create an HLS opaque storage from a byte buffer (`hls_storage_FromBytes`).
pub fn hls_storage_from_bytes(
    data: Vec<u8>,
    config: &HlsStorageConfig,
    hls_config: &HlsConfig,
) -> VlcResult<HlsStorage> {
    if hls_config_is_mem_storage_enabled(hls_config) {
        mem_storage_from_bytes(data, config.mime.clone())
    } else {
        fs_storage_from_bytes(data, config, hls_config)
    }
}

/// Retrieve a copy of the storage content (`hls_storage_t.get_content`).
pub fn hls_storage_get_content(storage: &HlsStorage) -> VlcResult<Vec<u8>> {
    storage.get_content()
}

/// Return the stored byte count (`hls_storage_GetSize`).
pub fn hls_storage_get_size(storage: &HlsStorage) -> usize {
    storage.get_size()
}

/// Destroy and release an HLS storage instance (`hls_storage_Destroy`).
pub fn hls_storage_destroy(storage: HlsStorage) {
    storage.destroy();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct TempDirGuard(PathBuf);

    impl TempDirGuard {
        fn new(label: &str) -> Self {
            static COUNTER: AtomicU64 = AtomicU64::new(0);
            let id = COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "vlc_rust_hls_storage_{label}_{}_{id}",
                std::process::id()
            ));
            std::fs::create_dir_all(&dir).expect("create temp test directory");
            Self(dir)
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn mem_storage_from_blocks_and_get_content() {
        let hls_cfg = HlsConfig::default();
        assert!(hls_config_is_mem_storage_enabled(&hls_cfg));

        let storage_cfg = HlsStorageConfig::new("seg0.ts", "video/mp2t");
        let blocks = vec![
            VlcFrame::new(b"hello ".to_vec()),
            VlcFrame::new(Vec::new()),
            VlcFrame::new(b"hls!".to_vec()),
        ];

        let storage = hls_storage_from_blocks(blocks, &storage_cfg, &hls_cfg)
            .expect("mem storage from blocks should succeed");
        assert!(storage.is_in_memory());
        assert!(storage.fs_path().is_none());
        assert_eq!(storage.mime(), "video/mp2t");
        assert_eq!(hls_storage_get_size(&storage), 10);
        assert_eq!(
            hls_storage_get_content(&storage).expect("read mem content"),
            b"hello hls!"
        );
        hls_storage_destroy(storage);
    }

    #[test]
    fn mem_storage_from_bytes_empty_and_nonempty() {
        let hls_cfg = HlsConfig::default();
        let storage_cfg = HlsStorageConfig::new("playlist.m3u8", "application/vnd.apple.mpegurl");

        let empty = hls_storage_from_bytes(Vec::new(), &storage_cfg, &hls_cfg)
            .expect("empty byte buffer should succeed");
        assert_eq!(empty.get_size(), 0);
        assert_eq!(empty.get_content().expect("read empty"), b"");

        let payload = b"#EXTM3U\n#EXT-X-VERSION:7\n".to_vec();
        let playlist = hls_storage_from_bytes(payload.clone(), &storage_cfg, &hls_cfg)
            .expect("non-empty byte buffer should succeed");
        assert_eq!(playlist.get_size(), payload.len());
        assert_eq!(playlist.get_content().expect("read playlist"), payload);
    }

    #[test]
    fn fs_storage_from_blocks_and_bytes_roundtrip() {
        let guard = TempDirGuard::new("roundtrip");
        let hls_cfg = HlsConfig {
            outdir: Some(guard.0.clone()),
            ..HlsConfig::default()
        };
        assert!(!hls_config_is_mem_storage_enabled(&hls_cfg));

        let block_cfg = HlsStorageConfig::new("seg1.m4s", "video/mp4");
        let blocks = vec![
            VlcFrame::new(b"part1-".to_vec()),
            VlcFrame::new(b"part2".to_vec()),
        ];
        let s_blocks = hls_storage_from_blocks(blocks, &block_cfg, &hls_cfg)
            .expect("fs storage from blocks should succeed");
        assert!(!s_blocks.is_in_memory());
        let expected_block_path = guard.0.join("seg1.m4s");
        assert_eq!(s_blocks.fs_path(), Some(expected_block_path.as_path()));
        assert_eq!(s_blocks.get_size(), 11);
        assert_eq!(s_blocks.get_content().expect("read block file"), b"part1-part2");
        hls_storage_destroy(s_blocks);
        // C fs_storage_Destroy frees metadata only and leaves the persisted file intact.
        assert!(expected_block_path.exists());

        let bytes_cfg = HlsStorageConfig::new("index.m3u8", "application/vnd.apple.mpegurl");
        let manifest = b"#EXTM3U\n#EXT-X-ENDLIST\n".to_vec();
        let s_bytes = hls_storage_from_bytes(manifest.clone(), &bytes_cfg, &hls_cfg)
            .expect("fs storage from bytes should succeed");
        assert_eq!(s_bytes.mime, "application/vnd.apple.mpegurl");
        assert_eq!(s_bytes.get_size(), manifest.len());
        assert_eq!(s_bytes.get_content().expect("read manifest file"), manifest);
    }

    #[test]
    fn fs_storage_returns_io_error_for_missing_outdir() {
        let guard = TempDirGuard::new("missing");
        let missing_dir = guard.0.join("does_not_exist");
        let hls_cfg = HlsConfig {
            outdir: Some(missing_dir),
            ..HlsConfig::default()
        };
        let storage_cfg = HlsStorageConfig::new("seg0.ts", "video/mp2t");

        let err = hls_storage_from_bytes(b"abc".to_vec(), &storage_cfg, &hls_cfg)
            .expect_err("missing output directory should fail");
        assert!(matches!(err, VlcError::Io(_)));
    }
}
