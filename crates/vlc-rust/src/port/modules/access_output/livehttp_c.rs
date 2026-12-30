//! Pure-Rust port of `videolan/vlc` `modules/access_output/livehttp.c` (HTTP Live Streaming output).
//!
//! Upstream provenance:
//! - Source file: `modules/access_output/livehttp.c` (~1050 LOC)
//! - Copyright (C) 2001, 2002, 2013 VLC authors and VideoLAN
//! - Copyright (C) 2009-2010 by Keary Griffin
//! - Authors: Keary Griffin <kearygriffin at gmail.com>,
//!            Ilkka Ollakka <ileoo at videolan dot org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Playlist end tag (`STR_ENDLIST`).
pub const STR_ENDLIST: &str = "#EXT-X-ENDLIST\n";

/// Maximum rename retries (`MAX_RENAME_RETRIES`).
pub const MAX_RENAME_RETRIES: usize = 10;

/// Configuration option prefix (`SOUT_CFG_PREFIX`).
pub const SOUT_CFG_PREFIX: &str = "sout-livehttp-";

/// Segment number placeholder character (`SEG_NUMBER_PLACEHOLDER`).
pub const SEG_NUMBER_PLACEHOLDER: char = '#';

/// AES-128 block and key size in bytes.
pub const AES_BLOCK_SIZE: usize = 16;

/// VLC frame/block header flag (`BLOCK_FLAG_HEADER` from `include/vlc_frame.h`).
pub const BLOCK_FLAG_HEADER: u32 = 0x0020;

/// Module capability and descriptor metadata.
pub const MODULE_CAPABILITY: &str = "sout access";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SHORTNAME: &str = "LiveHTTP";
pub const MODULE_DESCRIPTION: &str = "HTTP Live streaming output";
pub const MODULE_SHORTCUTS: &[&str] = &["livehttp"];

/// Supported `sout-livehttp-*` option names (`ppsz_sout_options`).
pub const SOUT_OPTIONS: &[&str] = &[
    "seglen",
    "splitanywhere",
    "numsegs",
    "delsegs",
    "index",
    "index-url",
    "ratecontrol",
    "caching",
    "key-uri",
    "key-file",
    "key-loadfile",
    "generate-iv",
    "initial-segment-number",
];

/// Option descriptor texts matching `livehttp.c`.
pub const SEGLEN_TEXT: &str = "Segment length";
pub const SEGLEN_LONGTEXT: &str = "Length of TS stream segments";
pub const SPLITANYWHERE_TEXT: &str = "Split segments anywhere";
pub const SPLITANYWHERE_LONGTEXT: &str =
    "Don't require a keyframe before splitting a segment. Needed for audio only.";
pub const NUMSEGS_TEXT: &str = "Number of segments";
pub const NUMSEGS_LONGTEXT: &str = "Number of segments to include in index";
pub const NOCACHE_TEXT: &str = "Allow cache";
pub const NOCACHE_LONGTEXT: &str =
    "Add EXT-X-ALLOW-CACHE:NO directive in playlist-file if this is disabled";
pub const INDEX_TEXT: &str = "Index file";
pub const INDEX_LONGTEXT: &str = "Path to the index file to create";
pub const INDEXURL_TEXT: &str = "Full URL to put in index file";
pub const INDEXURL_LONGTEXT: &str =
    "Full URL to put in index file. Use #'s to represent segment number";
pub const DELSEGS_TEXT: &str = "Delete segments";
pub const DELSEGS_LONGTEXT: &str = "Delete segments when they are no longer needed";
pub const RATECONTROL_TEXT: &str = "Use muxers rate control mechanism";
pub const KEYURI_TEXT: &str = "AES key URI to place in playlist";
pub const KEYFILE_TEXT: &str = "AES key file";
pub const KEYFILE_LONGTEXT: &str = "File containing the 16 bytes encryption key";
pub const KEYLOADFILE_TEXT: &str = "File where vlc reads key-uri and keyfile-location";
pub const KEYLOADFILE_LONGTEXT: &str =
    "File is read when segment starts and is assumed to be in format: key-uri\\nkey-file. \
     File is read on the segment opening and values are used on that segment.";
pub const RANDOMIV_TEXT: &str = "Use randomized IV for encryption";
pub const RANDOMIV_LONGTEXT: &str = "Generate IV instead using segment-number as IV";
pub const INITIAL_SEG_TEXT: &str = "Number of first segment";
pub const INITIAL_SEG_LONGTEXT: &str = "The number of the first segment generated";

/// Descriptor metadata mirroring the `vlc_module_begin()` block in `livehttp.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveHttpModuleDescriptor {
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub shortname: &'static str,
    pub shortcuts: &'static [&'static str],
    pub options: &'static [&'static str],
}

/// Returns the static module descriptor for `access_output/livehttp`.
pub const fn module_descriptor() -> LiveHttpModuleDescriptor {
    LiveHttpModuleDescriptor {
        description: MODULE_DESCRIPTION,
        capability: MODULE_CAPABILITY,
        score: MODULE_SCORE,
        shortname: MODULE_SHORTNAME,
        shortcuts: MODULE_SHORTCUTS,
        options: SOUT_OPTIONS,
    }
}

/// Stream output access control queries (`sout_access_out_query_e`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessOutControlQuery {
    /// `ACCESS_OUT_CONTROLS_PACE`
    ControlsPace,
    /// Unknown/unsupported query code.
    Other(i32),
}

/// Control query response values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessOutControlReply {
    ControlsPace(bool),
}

/// Configuration parameters parsed from `sout-livehttp-*` options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveHttpConfig {
    /// `sout-livehttp-seglen` (default: 10 seconds).
    pub seglen: u64,
    /// `sout-livehttp-numsegs` (default: 0 = unlimited/VOD+EVENT).
    pub numsegs: u32,
    /// `sout-livehttp-initial-segment-number` (default: 1).
    pub initial_segment_number: u32,
    /// `sout-livehttp-splitanywhere` (default: false).
    pub splitanywhere: bool,
    /// `sout-livehttp-delsegs` (default: true).
    pub delsegs: bool,
    /// `sout-livehttp-ratecontrol` (default: false).
    pub ratecontrol: bool,
    /// `sout-livehttp-caching` (default: false).
    pub caching: bool,
    /// `sout-livehttp-generate-iv` (default: false).
    pub generate_iv: bool,
    /// `sout-livehttp-index`.
    pub index: Option<String>,
    /// `sout-livehttp-index-url`.
    pub index_url: Option<String>,
    /// `sout-livehttp-key-uri`.
    pub key_uri: Option<String>,
    /// `sout-livehttp-key-file`.
    pub key_file: Option<String>,
    /// `sout-livehttp-key-loadfile`.
    pub key_loadfile: Option<String>,
}

impl Default for LiveHttpConfig {
    fn default() -> Self {
        Self {
            seglen: 10,
            numsegs: 0,
            initial_segment_number: 1,
            splitanywhere: false,
            delsegs: true,
            ratecontrol: false,
            caching: false,
            generate_iv: false,
            index: None,
            index_url: None,
            key_uri: None,
            key_file: None,
            key_loadfile: None,
        }
    }
}

impl LiveHttpConfig {
    /// Parses configuration values from a VLC option map.
    /// Keys may be either bare option names (e.g. `"seglen"`) or prefixed (`"sout-livehttp-seglen"`).
    pub fn from_options(options: &HashMap<String, VlcValue>) -> Self {
        let mut cfg = Self::default();

        if let Some(v) = get_opt(options, "seglen").and_then(as_u64) {
            cfg.seglen = v;
        }
        if let Some(v) = get_opt(options, "numsegs").and_then(as_u32) {
            cfg.numsegs = v;
        }
        if let Some(v) = get_opt(options, "initial-segment-number").and_then(as_u32) {
            cfg.initial_segment_number = v;
        }
        if let Some(v) = get_opt(options, "splitanywhere").and_then(as_bool) {
            cfg.splitanywhere = v;
        }
        if let Some(v) = get_opt(options, "delsegs").and_then(as_bool) {
            cfg.delsegs = v;
        }
        if let Some(v) = get_opt(options, "ratecontrol").and_then(as_bool) {
            cfg.ratecontrol = v;
        }
        if let Some(v) = get_opt(options, "caching").and_then(as_bool) {
            cfg.caching = v;
        }
        if let Some(v) = get_opt(options, "generate-iv").and_then(as_bool) {
            cfg.generate_iv = v;
        }
        cfg.index = get_opt(options, "index").and_then(as_non_empty_string);
        cfg.index_url = get_opt(options, "index-url").and_then(as_non_empty_string);
        cfg.key_uri = get_opt(options, "key-uri").and_then(as_non_empty_string);
        cfg.key_file = get_opt(options, "key-file").and_then(as_non_empty_string);
        cfg.key_loadfile = get_opt(options, "key-loadfile").and_then(as_non_empty_string);

        cfg
    }
}

fn get_opt<'a>(options: &'a HashMap<String, VlcValue>, name: &str) -> Option<&'a VlcValue> {
    let prefixed = format!("{SOUT_CFG_PREFIX}{name}");
    options.get(&prefixed).or_else(|| options.get(name))
}

fn as_bool(v: &VlcValue) -> Option<bool> {
    match v {
        VlcValue::Bool(b) => Some(*b),
        VlcValue::Int(i) => Some(*i != 0),
        _ => None,
    }
}

fn as_u64(v: &VlcValue) -> Option<u64> {
    match v {
        VlcValue::Int(i) if *i >= 0 => Some(*i as u64),
        _ => None,
    }
}

fn as_u32(v: &VlcValue) -> Option<u32> {
    match v {
        VlcValue::Int(i) if *i >= 0 => u32::try_from(*i).ok(),
        _ => None,
    }
}

fn as_non_empty_string(v: &VlcValue) -> Option<String> {
    match v {
        VlcValue::String(s) if !s.is_empty() => Some(s.clone()),
        _ => None,
    }
}

/// Metadata for a single HLS output segment (`output_segment_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputSegment {
    pub filename: String,
    pub uri: String,
    pub key_uri: Option<String>,
    pub duration: Option<String>,
    pub segment_length: VlcTick,
    pub segment_number: u32,
    pub aes_ivs: [u8; AES_BLOCK_SIZE],
}

/// Floating-point seconds conversion matching VLC `secf_from_vlc_tick`.
pub fn secf_from_vlc_tick(tick: VlcTick) -> f64 {
    tick as f64 / CLOCK_FREQ as f64
}

/// Pure-Rust AES-128-CBC cipher replacing `gcry_cipher_hd_t` (`GCRY_CIPHER_AES`, `GCRY_CIPHER_MODE_CBC`).
#[derive(Debug, Clone)]
pub struct Aes128Cbc {
    round_keys: [[u8; 16]; 11],
    iv: [u8; 16],
}

const AES_SBOX: [u8; 256] = [
    0x63, 0x7c, 0x77, 0x7b, 0xf2, 0x6b, 0x6f, 0xc5, 0x30, 0x01, 0x67, 0x2b, 0xfe, 0xd7, 0xab, 0x76,
    0xca, 0x82, 0xc9, 0x7d, 0xfa, 0x59, 0x47, 0xf0, 0xad, 0xd4, 0xa2, 0xaf, 0x9c, 0xa4, 0x72, 0xc0,
    0xb7, 0xfd, 0x93, 0x26, 0x36, 0x3f, 0xf7, 0xcc, 0x34, 0xa5, 0xe5, 0xf1, 0x71, 0xd8, 0x31, 0x15,
    0x04, 0xc7, 0x23, 0xc3, 0x18, 0x96, 0x05, 0x9a, 0x07, 0x12, 0x80, 0xe2, 0xeb, 0x27, 0xb2, 0x75,
    0x09, 0x83, 0x2c, 0x1a, 0x1b, 0x6e, 0x5a, 0xa0, 0x52, 0x3b, 0xd6, 0xb3, 0x29, 0xe3, 0x2f, 0x84,
    0x53, 0xd1, 0x00, 0xed, 0x20, 0xfc, 0xb1, 0x5b, 0x6a, 0xcb, 0xbe, 0x39, 0x4a, 0x4c, 0x58, 0xcf,
    0xd0, 0xef, 0xaa, 0xfb, 0x43, 0x4d, 0x33, 0x85, 0x45, 0xf9, 0x02, 0x7f, 0x50, 0x3c, 0x9f, 0xa8,
    0x51, 0xa3, 0x40, 0x8f, 0x92, 0x9d, 0x38, 0xf5, 0xbc, 0xb6, 0xda, 0x21, 0x10, 0xff, 0xf3, 0xd2,
    0xcd, 0x0c, 0x13, 0xec, 0x5f, 0x97, 0x44, 0x17, 0xc4, 0xa7, 0x7e, 0x3d, 0x64, 0x5d, 0x19, 0x73,
    0x60, 0x81, 0x4f, 0xdc, 0x22, 0x2a, 0x90, 0x88, 0x46, 0xee, 0xb8, 0x14, 0xde, 0x5e, 0x0b, 0xdb,
    0xe0, 0x32, 0x3a, 0x0a, 0x49, 0x06, 0x24, 0x5c, 0xc2, 0xd3, 0xac, 0x62, 0x91, 0x95, 0xe4, 0x79,
    0xe7, 0xc8, 0x37, 0x6d, 0x8d, 0xd5, 0x4e, 0xa9, 0x6c, 0x56, 0xf4, 0xea, 0x65, 0x7a, 0xae, 0x08,
    0xba, 0x78, 0x25, 0x2e, 0x1c, 0xa6, 0xb4, 0xc6, 0xe8, 0xdd, 0x74, 0x1f, 0x4b, 0xbd, 0x8b, 0x8a,
    0x70, 0x3e, 0xb5, 0x66, 0x48, 0x03, 0xf6, 0x0e, 0x61, 0x35, 0x57, 0xb9, 0x86, 0xc1, 0x1d, 0x9e,
    0xe1, 0xf8, 0x98, 0x11, 0x69, 0xd9, 0x8e, 0x94, 0x9b, 0x1e, 0x87, 0xe9, 0xce, 0x55, 0x28, 0xdf,
    0x8c, 0xa1, 0x89, 0x0d, 0xbf, 0xe6, 0x42, 0x68, 0x41, 0x99, 0x2d, 0x0f, 0xb0, 0x54, 0xbb, 0x16,
];

const AES_RCON: [u8; 10] = [0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x1b, 0x36];

#[inline]
fn xtime(x: u8) -> u8 {
    (x << 1) ^ (((x >> 7) & 1) * 0x1b)
}

impl Aes128Cbc {
    /// Expands a 16-byte AES-128 key and initializes the IV to zero.
    pub fn new(key: &[u8; 16]) -> Self {
        let mut round_keys = [[0u8; 16]; 11];
        round_keys[0].copy_from_slice(key);

        for round in 1..=10 {
            let prev = round_keys[round - 1];
            let mut next = [0u8; 16];
            // RotWord + SubWord + Rcon on the last 4 bytes of previous round key.
            next[0] = prev[0] ^ AES_SBOX[prev[13] as usize] ^ AES_RCON[round - 1];
            next[1] = prev[1] ^ AES_SBOX[prev[14] as usize];
            next[2] = prev[2] ^ AES_SBOX[prev[15] as usize];
            next[3] = prev[3] ^ AES_SBOX[prev[12] as usize];

            for i in 4..16 {
                next[i] = prev[i] ^ next[i - 4];
            }
            round_keys[round] = next;
        }

        Self {
            round_keys,
            iv: [0u8; 16],
        }
    }

    /// Sets the 16-byte CBC initialization vector (`gcry_cipher_setiv`).
    pub fn set_iv(&mut self, iv: [u8; 16]) {
        self.iv = iv;
    }

    /// Returns the current CBC IV / chaining state.
    pub fn iv(&self) -> [u8; 16] {
        self.iv
    }

    /// Encrypts a single 16-byte block using AES-128 ECB (FIPS-197).
    pub fn encrypt_block(&self, block: &[u8; 16]) -> [u8; 16] {
        let mut state = *block;

        for i in 0..16 {
            state[i] ^= self.round_keys[0][i];
        }

        for round in 1..=10 {
            // SubBytes
            for b in &mut state {
                *b = AES_SBOX[*b as usize];
            }

            // ShiftRows (column-major layout)
            let t1 = state[1];
            state[1] = state[5];
            state[5] = state[9];
            state[9] = state[13];
            state[13] = t1;

            state.swap(2, 10);
            state.swap(6, 14);

            let t3 = state[15];
            state[15] = state[11];
            state[11] = state[7];
            state[7] = state[3];
            state[3] = t3;

            // MixColumns (omitted on final round 10)
            if round < 10 {
                for col in 0..4 {
                    let i = col * 4;
                    let a0 = state[i];
                    let a1 = state[i + 1];
                    let a2 = state[i + 2];
                    let a3 = state[i + 3];
                    let t = a0 ^ a1 ^ a2 ^ a3;
                    state[i] ^= t ^ xtime(a0 ^ a1);
                    state[i + 1] ^= t ^ xtime(a1 ^ a2);
                    state[i + 2] ^= t ^ xtime(a2 ^ a3);
                    state[i + 3] ^= t ^ xtime(a3 ^ a0);
                }
            }

            // AddRoundKey
            for i in 0..16 {
                state[i] ^= self.round_keys[round][i];
            }
        }

        state
    }

    /// Encrypts `data` in-place using CBC mode (`gcry_cipher_encrypt`).
    /// `data.len()` must be a multiple of 16 bytes.
    pub fn encrypt_cbc_in_place(&mut self, data: &mut [u8]) -> VlcResult<()> {
        if data.len() % AES_BLOCK_SIZE != 0 {
            return Err(VlcError::InvalidArg(
                "AES-CBC buffer length must be a multiple of 16 bytes".into(),
            ));
        }

        for chunk in data.chunks_exact_mut(AES_BLOCK_SIZE) {
            let mut block = [0u8; AES_BLOCK_SIZE];
            for i in 0..AES_BLOCK_SIZE {
                block[i] = chunk[i] ^ self.iv[i];
            }
            let encrypted = self.encrypt_block(&block);
            chunk.copy_from_slice(&encrypted);
            self.iv = encrypted;
        }
        Ok(())
    }
}

/// Abstract storage backend for segments, playlists, and key files.
pub trait LiveHttpStorage {
    /// Opens/creates a writable segment file handle.
    fn create_segment(&mut self, path: &str) -> VlcResult<()>;
    /// Appends bytes to an open segment file.
    fn write_segment(&mut self, path: &str, data: &[u8]) -> VlcResult<usize>;
    /// Flushes and closes an open segment file.
    fn close_segment(&mut self, path: &str) -> VlcResult<()>;
    /// Writes a text file atomically (via `<path>.tmp` + rename).
    fn write_atomic_text(&mut self, path: &str, content: &str) -> VlcResult<()>;
    /// Deletes a file (`vlc_unlink`). Missing files are ignored if `ignore_missing` is true.
    fn remove_file(&mut self, path: &str) -> VlcResult<()>;
    /// Reads raw bytes from a file (used for AES key files).
    fn read_bytes(&self, path: &str) -> VlcResult<Vec<u8>>;
    /// Reads UTF-8 text from a file (used for `key-loadfile`).
    fn read_text(&self, path: &str) -> VlcResult<String>;
}

/// Standard OS filesystem backend using `std::fs`.
#[derive(Debug, Default)]
pub struct StdFsStorage {
    open_files: HashMap<String, File>,
}

impl StdFsStorage {
    pub fn new() -> Self {
        Self::default()
    }
}

impl LiveHttpStorage for StdFsStorage {
    fn create_segment(&mut self, path: &str) -> VlcResult<()> {
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(path)
            .map_err(|e| VlcError::Io(format!("cannot open `{path}` ({e})")))?;
        self.open_files.insert(path.to_string(), file);
        Ok(())
    }

    fn write_segment(&mut self, path: &str, data: &[u8]) -> VlcResult<usize> {
        let file = self
            .open_files
            .get_mut(path)
            .ok_or_else(|| VlcError::Io(format!("segment `{path}` is not open")))?;
        file.write_all(data)
            .map_err(|e| VlcError::Io(format!("write failed on `{path}`: {e}")))?;
        Ok(data.len())
    }

    fn close_segment(&mut self, path: &str) -> VlcResult<()> {
        if let Some(mut file) = self.open_files.remove(path) {
            file.flush()
                .map_err(|e| VlcError::Io(format!("flush failed on `{path}`: {e}")))?;
        }
        Ok(())
    }

    fn write_atomic_text(&mut self, path: &str, content: &str) -> VlcResult<()> {
        let tmp_path = format!("{path}.tmp");
        {
            let mut file = File::create(&tmp_path)
                .map_err(|e| VlcError::Io(format!("cannot open index file `{tmp_path}`: {e}")))?;
            if let Err(e) = file.write_all(content.as_bytes()) {
                let _ = fs::remove_file(&tmp_path);
                return Err(VlcError::Io(format!("write failed on `{tmp_path}`: {e}")));
            }
        }
        for attempt in 0..MAX_RENAME_RETRIES {
            match fs::rename(&tmp_path, path) {
                Ok(()) => return Ok(()),
                Err(_) if attempt + 1 < MAX_RENAME_RETRIES => {
                    let _ = fs::remove_file(path);
                }
                Err(e) => {
                    let _ = fs::remove_file(&tmp_path);
                    return Err(VlcError::Io(format!(
                        "Error moving LiveHttp index file `{tmp_path}` to `{path}`: {e}"
                    )));
                }
            }
        }
        Ok(())
    }

    fn remove_file(&mut self, path: &str) -> VlcResult<()> {
        if Path::new(path).exists() {
            fs::remove_file(path)
                .map_err(|e| VlcError::Io(format!("unlink failed on `{path}`: {e}")))?;
        }
        Ok(())
    }

    fn read_bytes(&self, path: &str) -> VlcResult<Vec<u8>> {
        let mut f = File::open(path)
            .map_err(|e| VlcError::Io(format!("Unable to open keyfile {path}: {e}")))?;
        let mut buf = Vec::new();
        f.read_to_end(&mut buf)
            .map_err(|e| VlcError::Io(format!("Unable to read keyfile {path}: {e}")))?;
        Ok(buf)
    }

    fn read_text(&self, path: &str) -> VlcResult<String> {
        fs::read_to_string(path)
            .map_err(|e| VlcError::Io(format!("Unable to open keyloadfile {path}: {e}")))
    }
}

/// Deterministic in-memory storage backend for unit tests and virtual sinks.
#[derive(Debug, Default, Clone)]
pub struct MemoryStorage {
    pub files: BTreeMap<String, Vec<u8>>,
    pub open_segments: BTreeMap<String, Vec<u8>>,
}

impl MemoryStorage {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert_file(&mut self, path: impl Into<String>, data: impl Into<Vec<u8>>) {
        self.files.insert(path.into(), data.into());
    }

    pub fn get_text(&self, path: &str) -> Option<String> {
        self.files
            .get(path)
            .and_then(|b| String::from_utf8(b.clone()).ok())
    }
}

impl LiveHttpStorage for MemoryStorage {
    fn create_segment(&mut self, path: &str) -> VlcResult<()> {
        self.open_segments.insert(path.to_string(), Vec::new());
        Ok(())
    }

    fn write_segment(&mut self, path: &str, data: &[u8]) -> VlcResult<usize> {
        let buf = self
            .open_segments
            .get_mut(path)
            .ok_or_else(|| VlcError::Io(format!("segment `{path}` is not open")))?;
        buf.extend_from_slice(data);
        Ok(data.len())
    }

    fn close_segment(&mut self, path: &str) -> VlcResult<()> {
        if let Some(buf) = self.open_segments.remove(path) {
            self.files.insert(path.to_string(), buf);
        }
        Ok(())
    }

    fn write_atomic_text(&mut self, path: &str, content: &str) -> VlcResult<()> {
        self.files
            .insert(path.to_string(), content.as_bytes().to_vec());
        Ok(())
    }

    fn remove_file(&mut self, path: &str) -> VlcResult<()> {
        self.open_segments.remove(path);
        self.files.remove(path);
        Ok(())
    }

    fn read_bytes(&self, path: &str) -> VlcResult<Vec<u8>> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| VlcError::Io(format!("Unable to open keyfile {path}")))
    }

    fn read_text(&self, path: &str) -> VlcResult<String> {
        let bytes = self
            .files
            .get(path)
            .ok_or_else(|| VlcError::Io(format!("Unable to open keyloadfile {path}")))?;
        String::from_utf8(bytes.clone())
            .map_err(|e| VlcError::Io(format!("Cannot read {path}: {e}")))
    }
}

/// UTC calendar breakdown used for `vlc_strftime` expansion without `libc`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CalendarTime {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub unix_secs: i64,
}

impl CalendarTime {
    /// Derives a UTC `CalendarTime` from a Unix timestamp in seconds.
    pub fn from_unix_secs(unix_secs: i64) -> Self {
        let days = unix_secs.div_euclid(86_400);
        let sod = unix_secs.rem_euclid(86_400);
        let hour = (sod / 3600) as u8;
        let minute = ((sod % 3600) / 60) as u8;
        let second = (sod % 60) as u8;

        // Howard Hinnant's civil-from-days algorithm.
        let z = days + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = (z - era * 146_097) as u64;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = (yoe as i64) + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
        let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u8;
        let year = (y + if m <= 2 { 1 } else { 0 }) as i32;

        Self {
            year,
            month: m,
            day: d,
            hour,
            minute,
            second,
            unix_secs,
        }
    }

    /// Returns the current system UTC time.
    pub fn now_utc() -> Self {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        Self::from_unix_secs(secs)
    }
}

/// Minimal pure-Rust `vlc_strftime` expansion supporting common date/time format specifiers.
pub fn vlc_strftime(pattern: &str, time: CalendarTime) -> String {
    let mut out = String::with_capacity(pattern.len());
    let mut chars = pattern.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('%') => out.push('%'),
            Some('Y') => out.push_str(&format!("{:04}", time.year)),
            Some('y') => out.push_str(&format!("{:02}", time.year.rem_euclid(100))),
            Some('m') => out.push_str(&format!("{:02}", time.month)),
            Some('d') => out.push_str(&format!("{:02}", time.day)),
            Some('H') => out.push_str(&format!("{:02}", time.hour)),
            Some('M') => out.push_str(&format!("{:02}", time.minute)),
            Some('S') => out.push_str(&format!("{:02}", time.second)),
            Some('s') => out.push_str(&format!("{}", time.unix_secs)),
            Some('F') => out.push_str(&format!("{:04}-{:02}-{:02}", time.year, time.month, time.day)),
            Some('T') => out.push_str(&format!(
                "{:02}:{:02}:{:02}",
                time.hour, time.minute, time.second
            )),
            Some(other) => {
                out.push('%');
                out.push(other);
            }
            None => out.push('%'),
        }
    }
    out
}

/// Creates a segment path name based on segment number (`formatSegmentPath`).
///
/// Expands `vlc_strftime` placeholders and replaces the first contiguous run of `'#'`
/// with a zero-padded decimal segment number of the same width (`%0*d`).
pub fn format_segment_path(path: &str, seg: u32, time: Option<CalendarTime>) -> String {
    let expanded = vlc_strftime(path, time.unwrap_or_else(CalendarTime::now_utc));
    if let Some(start) = expanded.find(SEG_NUMBER_PLACEHOLDER) {
        let rest = &expanded[start..];
        let count = rest
            .chars()
            .take_while(|&ch| ch == SEG_NUMBER_PLACEHOLDER)
            .count();
        let prefix = &expanded[..start];
        let suffix = &rest[count..];
        format!("{prefix}{seg:0width$}{suffix}", width = count)
    } else {
        expanded
    }
}

/// Generates 16 pseudo-random bytes (`vlc_rand_bytes` fallback without unsafe/external crates).
fn generate_random_iv(seed_hint: u64) -> [u8; AES_BLOCK_SIZE] {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9e37_79b9_7f4a_7c15);
    let mut s0 = nanos ^ seed_hint ^ 0xa076_1d64_78bd_642f;
    let mut s1 = nanos.rotate_left(29) ^ 0xe703_7ed1_a0b4_28db;
    if s0 == 0 && s1 == 0 {
        s0 = 0x1234_5678_9abc_def0;
    }

    let mut out = [0u8; AES_BLOCK_SIZE];
    for chunk in out.chunks_exact_mut(8) {
        // splitmix64 step
        s0 = s0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = s0 ^ s1;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        s1 = s1.wrapping_add(0x517c_c1b7_2722_0a95);
        chunk.copy_from_slice(&z.to_be_bytes());
    }
    out
}

/// Formats a 16-byte IV as `0X` followed by 32 lowercase hex digits, matching `livehttp.c` line 633:
/// `"IV=0X%16.16llx%16.16llx"`.
pub fn format_iv_hex(iv: &[u8; AES_BLOCK_SIZE]) -> String {
    let mut hi = iv[0] as u64;
    let mut lo = iv[8] as u64;
    for j in 1..8 {
        hi = (hi << 8) | (iv[j] as u64);
        lo = (lo << 8) | (iv[8 + j] as u64);
    }
    format!("0X{hi:016x}{lo:016x}")
}

/// Live HTTP Streaming access output state machine (`sout_access_out_sys_t`).
#[derive(Debug)]
pub struct LiveHttpAccessOut<S: LiveHttpStorage = StdFsStorage> {
    path: String,
    storage: S,
    curseg_path: Option<String>,
    index_path: Option<String>,
    index_url: Option<String>,
    keyfile: Option<String>,
    segment_max_length: VlcTick,
    current_segment_length: VlcTick,
    i_segment: u32,
    full_segments: VecDeque<VlcFrame>,
    ongoing_segment: VecDeque<VlcFrame>,
    file_open: bool,
    i_numsegs: u32,
    i_initial_segment: u32,
    b_delsegs: bool,
    b_ratecontrol: bool,
    b_splitanywhere: bool,
    b_caching: bool,
    b_generate_iv: bool,
    b_segment_has_data: bool,
    aes_ivs: [u8; AES_BLOCK_SIZE],
    aes_ctx: Option<Aes128Cbc>,
    key_uri: Option<String>,
    stuffing_bytes: [u8; AES_BLOCK_SIZE],
    stuffing_size: usize,
    segments: Vec<OutputSegment>,
    fixed_time: Option<CalendarTime>,
    fixed_random_iv: Option<[u8; AES_BLOCK_SIZE]>,
    closed: bool,
}

impl LiveHttpAccessOut<StdFsStorage> {
    /// Opens a `livehttp` access output backed by the standard OS filesystem (`Open`).
    pub fn open(path: &str, config: LiveHttpConfig) -> VlcResult<Self> {
        Self::open_with_storage(path, config, StdFsStorage::new())
    }
}

impl<S: LiveHttpStorage> LiveHttpAccessOut<S> {
    /// Opens a `livehttp` access output with a custom storage backend (`Open`).
    pub fn open_with_storage(
        path: &str,
        config: LiveHttpConfig,
        storage: S,
    ) -> VlcResult<Self> {
        if path.is_empty() {
            return Err(VlcError::Generic("no file name specified".into()));
        }

        let index_path = config
            .index
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|idx| vlc_strftime(idx, CalendarTime::now_utc()));

        let mut instance = Self {
            path: path.to_string(),
            storage,
            curseg_path: None,
            index_path,
            index_url: config.index_url.filter(|s| !s.is_empty()),
            keyfile: config.key_loadfile.filter(|s| !s.is_empty()),
            segment_max_length: vlc_tick_from_sec(config.seglen as i64),
            current_segment_length: 0,
            i_segment: config.initial_segment_number.wrapping_sub(1),
            full_segments: VecDeque::new(),
            ongoing_segment: VecDeque::new(),
            file_open: false,
            i_numsegs: config.numsegs,
            i_initial_segment: config.initial_segment_number,
            b_delsegs: config.delsegs,
            b_ratecontrol: config.ratecontrol,
            b_splitanywhere: config.splitanywhere,
            b_caching: config.caching,
            b_generate_iv: config.generate_iv,
            b_segment_has_data: false,
            aes_ivs: [0u8; AES_BLOCK_SIZE],
            aes_ctx: None,
            key_uri: config.key_uri.filter(|s| !s.is_empty()),
            stuffing_bytes: [0u8; AES_BLOCK_SIZE],
            stuffing_size: 0,
            segments: Vec::new(),
            fixed_time: None,
            fixed_random_iv: None,
            closed: false,
        };

        if let Some(ref idx_path) = instance.index_path
            && instance.i_initial_segment != 1
        {
            let _ = instance.storage.remove_file(idx_path);
        }

        let key_file_opt = config.key_file.filter(|s| !s.is_empty());
        if instance.keyfile.is_some() {
            instance
                .load_crypt_file()
                .map_err(|_| VlcError::Generic("Encryption init failed".into()))?;
        } else {
            instance
                .crypt_setup(key_file_opt.as_deref())
                .map_err(|_| VlcError::Generic("Encryption init failed".into()))?;
        }

        Ok(instance)
    }

    /// Sets a deterministic calendar timestamp for segment path formatting (useful in tests).
    pub fn set_fixed_time(&mut self, time: Option<CalendarTime>) {
        self.fixed_time = time;
    }

    /// Sets a deterministic random IV for `generate-iv` mode (useful in tests).
    pub fn set_fixed_random_iv(&mut self, iv: Option<[u8; AES_BLOCK_SIZE]>) {
        self.fixed_random_iv = iv;
        if let Some(fixed) = iv
            && self.b_generate_iv
        {
            self.aes_ivs = fixed;
        }
    }

    /// Returns a read-only reference to the storage backend.
    pub fn storage(&self) -> &S {
        &self.storage
    }

    /// Returns the list of segments currently tracked in the playlist window.
    pub fn segments(&self) -> &[OutputSegment] {
        &self.segments
    }

    /// Returns the current segment number.
    pub fn current_segment_number(&self) -> u32 {
        self.i_segment
    }

    /// Returns whether a segment file is currently open.
    pub fn is_file_open(&self) -> bool {
        self.file_open
    }

    /// Returns the configured index file path, if any.
    pub fn index_path(&self) -> Option<&str> {
        self.index_path.as_deref()
    }

    /// Handles `Control` queries (`ACCESS_OUT_CONTROLS_PACE`).
    pub fn control(&self, query: AccessOutControlQuery) -> VlcResult<AccessOutControlReply> {
        match query {
            AccessOutControlQuery::ControlsPace => {
                Ok(AccessOutControlReply::ControlsPace(!self.b_ratecontrol))
            }
            AccessOutControlQuery::Other(code) => Err(VlcError::Generic(format!(
                "unsupported sout_access_out control query: {code}"
            ))),
        }
    }

    /// Initializes AES-128-CBC encryption (`CryptSetup`).
    fn crypt_setup(&mut self, key_file_override: Option<&str>) -> VlcResult<()> {
        if self.key_uri.is_none() {
            return Ok(());
        }

        let keyfile = key_file_override.ok_or_else(|| {
            VlcError::Generic("No key-file, no encryption".into())
        })?;

        let raw_key = self.storage.read_bytes(keyfile)?;
        if raw_key.len() < AES_BLOCK_SIZE {
            return Err(VlcError::Generic(format!(
                "No key at least 16 octets (you provided {}), no encryption",
                raw_key.len()
            )));
        }

        let mut key = [0u8; AES_BLOCK_SIZE];
        key.copy_from_slice(&raw_key[..AES_BLOCK_SIZE]);
        self.aes_ctx = Some(Aes128Cbc::new(&key));

        if self.b_generate_iv {
            self.aes_ivs = self
                .fixed_random_iv
                .unwrap_or_else(|| generate_random_iv(self.i_segment as u64));
        }

        Ok(())
    }

    /// Loads `key-uri\nkey-file` from `key-loadfile` (`LoadCryptFile`).
    fn load_crypt_file(&mut self) -> VlcResult<()> {
        let Some(ref loadfile_path) = self.keyfile else {
            return Ok(());
        };
        let contents = self.storage.read_text(loadfile_path)?;
        let mut lines = contents.lines();
        let new_uri = lines
            .next()
            .ok_or_else(|| VlcError::Generic(format!("Cannot read {loadfile_path}")))?
            .trim_end_matches(['\r', '\n'])
            .to_string();
        let new_keyfile = lines
            .next()
            .ok_or_else(|| VlcError::Generic(format!("Cannot read {loadfile_path}")))?
            .trim_end_matches(['\r', '\n'])
            .to_string();

        if self.key_uri.as_deref() != Some(new_uri.as_str()) {
            self.key_uri = Some(new_uri);
            self.crypt_setup(Some(&new_keyfile))?;
        }
        Ok(())
    }

    /// Sets encryption IV for `segment_num` (`CryptKey`).
    fn crypt_key(&mut self, segment_num: u32) -> VlcResult<()> {
        if !self.b_generate_iv {
            self.aes_ivs = [0u8; AES_BLOCK_SIZE];
            self.aes_ivs[15] = (segment_num & 0xff) as u8;
            self.aes_ivs[14] = ((segment_num >> 8) & 0xff) as u8;
            self.aes_ivs[13] = ((segment_num >> 16) & 0xff) as u8;
            self.aes_ivs[12] = ((segment_num >> 24) & 0xff) as u8;
        }
        let ctx = self.aes_ctx.as_mut().ok_or_else(|| {
            VlcError::Generic("AES cipher context not initialized".into())
        })?;
        ctx.set_iv(self.aes_ivs);
        Ok(())
    }

    /// Checks that the playlist holds at least `3 * segment_max_length` of segments (`segmentAmountNeeded`).
    pub fn segment_amount_needed(&self) -> u32 {
        let mut duration: VlcTick = 0;
        let count = self.segments.len();
        for index in 1..=count {
            let seg = &self.segments[count - index];
            duration = duration.saturating_add(seg.segment_length);
            if duration >= 3 * self.segment_max_length {
                return (index as u32).max(self.i_numsegs);
            }
        }
        count.saturating_sub(1) as u32
    }

    /// Checks Pantos draft 11 section 6.2.2 removal rule (`isFirstItemRemovable`).
    fn is_first_item_removable(&self, firstseg: u32, index_offset: usize) -> bool {
        if self.segments.is_empty() || index_offset == 0 {
            return false;
        }
        let base = self.i_segment.saturating_sub(firstseg) as usize;
        let mut duration: VlcTick = 0;
        for index in 0..index_offset {
            let Some(seg) = self.segments.get(base + index) else {
                return false;
            };
            duration = duration.saturating_add(seg.segment_length);
        }
        let first = &self.segments[0];
        let window = (self.i_numsegs as i64).saturating_mul(self.segment_max_length);
        duration >= first.segment_length.saturating_add(window)
    }

    /// Computes `(firstseg, index_offset)` for the current playlist window.
    fn playlist_window(&self) -> (u32, usize) {
        if self.i_numsegs == 0
            || self.i_segment < self.i_numsegs.saturating_add(self.i_initial_segment)
        {
            (self.i_initial_segment, 0)
        } else {
            let numsegs = self.segment_amount_needed();
            let firstseg = self.i_segment.saturating_sub(numsegs).saturating_add(1);
            let offset = self.segments.len().saturating_sub(numsegs as usize);
            (firstseg, offset)
        }
    }

    /// Renders the M3U8 playlist string for the active window.
    pub fn render_playlist(&self, is_end: bool) -> String {
        let (firstseg, index_offset) = self.playlist_window();
        let target_duration = secf_from_vlc_tick(self.segment_max_length).ceil();
        let allow_cache = if self.b_caching { "YES" } else { "NO" };
        let playlist_type = if self.i_numsegs > 0 {
            ""
        } else if is_end {
            "\n#EXT-X-PLAYLIST-TYPE:VOD"
        } else {
            "\n#EXT-X-PLAYLIST-TYPE:EVENT"
        };
        let discontinuity =
            if self.i_initial_segment > 1 && self.i_initial_segment == firstseg {
                "#EXT-X-DISCONTINUITY\n"
            } else {
                ""
            };

        let mut out = format!(
            "#EXTM3U\n#EXT-X-TARGETDURATION:{target_duration:.0}\n#EXT-X-VERSION:3\n\
             #EXT-X-ALLOW-CACHE:{allow_cache}{playlist_type}\n\
             #EXT-X-MEDIA-SEQUENCE:{firstseg}\n{discontinuity}"
        );

        let mut current_key_uri: Option<&str> = None;
        for seg_num in firstseg..=self.i_segment {
            let index = (seg_num - firstseg) as usize + index_offset;
            let Some(segment) = self.segments.get(index) else {
                break;
            };

            if self.key_uri.is_some()
                && let Some(ref seg_key_uri) = segment.key_uri
                && current_key_uri != Some(seg_key_uri.as_str())
            {
                current_key_uri = Some(seg_key_uri.as_str());
                if self.b_generate_iv {
                    let iv_hex = format_iv_hex(&segment.aes_ivs);
                    out.push_str(&format!(
                        "#EXT-X-KEY:METHOD=AES-128,URI=\"{seg_key_uri}\",IV={iv_hex}\n"
                    ));
                } else {
                    out.push_str(&format!(
                        "#EXT-X-KEY:METHOD=AES-128,URI=\"{seg_key_uri}\"\n"
                    ));
                }
            }

            let dur = segment.duration.as_deref().unwrap_or("0.00");
            out.push_str(&format!("#EXTINF:{dur},\n{}\n", segment.uri));
        }

        if is_end {
            out.push_str(STR_ENDLIST);
        }

        out
    }

    /// Updates the M3U8 index file and deletes expired segments (`updateIndexAndDel`).
    fn update_index_and_del(&mut self, is_end: bool) -> VlcResult<()> {
        let (firstseg, mut index_offset) = self.playlist_window();

        if let Some(ref index_path) = self.index_path {
            let playlist = self.render_playlist(is_end);
            self.storage.write_atomic_text(index_path, &playlist)?;
        }

        while self.b_delsegs
            && self.i_numsegs > 0
            && self.is_first_item_removable(firstseg, index_offset)
        {
            let segment = self.segments.remove(0);
            if !segment.filename.is_empty() {
                let _ = self.storage.remove_file(&segment.filename);
            }
            index_offset = index_offset.saturating_sub(1);
        }

        Ok(())
    }

    /// Closes the current segment file, writes PKCS#7 padding if encrypted, and updates the index (`closeCurrentSegment`).
    fn close_current_segment(&mut self, is_end: bool) -> VlcResult<()> {
        if !self.file_open {
            return Ok(());
        }

        let seg_path = self.curseg_path.take();

        if self.key_uri.is_some()
            && let Some(ref path) = seg_path
        {
            let pad = AES_BLOCK_SIZE - self.stuffing_size;
            for b in &mut self.stuffing_bytes[self.stuffing_size..AES_BLOCK_SIZE] {
                *b = pad as u8;
            }
            if let Some(ref mut ctx) = self.aes_ctx {
                ctx.encrypt_cbc_in_place(&mut self.stuffing_bytes)?;
                self.storage.write_segment(path, &self.stuffing_bytes)?;
            }
            self.stuffing_size = 0;
        }

        if let Some(ref path) = seg_path {
            self.storage.close_segment(path)?;
        }
        self.file_open = false;

        if let Some(segment) = self.segments.last_mut() {
            segment.duration = Some(format!(
                "{:.2}",
                secf_from_vlc_tick(self.current_segment_length)
            ));
            segment.segment_length = self.current_segment_length;
            segment.segment_number = self.i_segment;
        }

        if seg_path.is_some() {
            self.update_index_and_del(is_end)?;
        }

        Ok(())
    }

    /// Opens the next segment file (`openNextFile`).
    fn open_next_file(&mut self) -> VlcResult<()> {
        let newseg = self.i_segment.wrapping_add(1);
        let filename = format_segment_path(&self.path, newseg, self.fixed_time);
        let idx_format = self.index_url.as_deref().unwrap_or(&self.path);
        let uri = format_segment_path(idx_format, newseg, self.fixed_time);

        self.storage.create_segment(&filename)?;

        let mut segment = OutputSegment {
            filename: filename.clone(),
            uri,
            key_uri: None,
            duration: None,
            segment_length: 0,
            segment_number: newseg,
            aes_ivs: [0u8; AES_BLOCK_SIZE],
        };

        if self.keyfile.is_some() {
            let _ = self.load_crypt_file();
        }

        if let Some(ref key_uri) = self.key_uri {
            segment.key_uri = Some(key_uri.clone());
            self.crypt_key(newseg)?;
            if self.b_generate_iv {
                segment.aes_ivs = self.aes_ivs;
            }
        }

        self.segments.push(segment);
        self.curseg_path = Some(filename);
        self.file_open = true;
        self.i_segment = newseg;
        self.b_segment_has_data = false;

        Ok(())
    }

    /// Writes all queued `full_segments` to the currently open segment file (`writeSegment`).
    fn write_segment(&mut self) -> VlcResult<usize> {
        let mut output = std::mem::take(&mut self.full_segments);
        let current_length: VlcTick = output.iter().map(|f| f.length).sum();
        self.current_segment_length = current_length;

        let Some(ref path) = self.curseg_path else {
            return Ok(0);
        };

        let mut total_written = 0usize;
        while let Some(frame) = output.pop_front() {
            let mut buf = frame.data;

            if self.key_uri.is_some() {
                if self.stuffing_size > 0 {
                    let mut combined = Vec::with_capacity(self.stuffing_size + buf.len());
                    combined.extend_from_slice(&self.stuffing_bytes[..self.stuffing_size]);
                    combined.extend_from_slice(&buf);
                    buf = combined;
                    self.stuffing_size = 0;
                }

                let original = buf.len();
                let rem = original % AES_BLOCK_SIZE;
                if rem != 0 {
                    let aligned = original - rem;
                    self.stuffing_size = rem;
                    self.stuffing_bytes[..rem].copy_from_slice(&buf[aligned..]);
                    buf.truncate(aligned);
                }

                if !buf.is_empty()
                    && let Some(ref mut ctx) = self.aes_ctx
                {
                    ctx.encrypt_cbc_in_place(&mut buf)?;
                }
            }

            if !buf.is_empty() {
                total_written += self.storage.write_segment(path, &buf)?;
            }
        }

        Ok(total_written)
    }

    /// Checks whether the current segment should be finalized and/or a new segment opened (`CheckSegmentChange`).
    fn check_segment_change(&mut self, incoming: &VlcFrame) -> VlcResult<usize> {
        let current_length: VlcTick = self.full_segments.iter().map(|f| f.length).sum();
        let ongoing_length: VlcTick = self.ongoing_segment.iter().map(|f| f.length).sum();

        if self.file_open
            && incoming
                .length
                .saturating_add(current_length)
                .saturating_add(ongoing_length)
                >= self.segment_max_length
        {
            let written = self.write_segment()?;
            self.close_current_segment(false)?;
            return Ok(written);
        }

        if !self.file_open {
            self.open_next_file()?;
        }

        Ok(0)
    }

    /// Writes one or more frames into the LiveHTTP segmenter (`Write`).
    pub fn write<I>(&mut self, frames: I) -> VlcResult<usize>
    where
        I: IntoIterator<Item = VlcFrame>,
    {
        if self.closed {
            return Err(VlcError::Generic("livehttp output already closed".into()));
        }

        let mut total_written = 0usize;
        for frame in frames {
            if !self.ongoing_segment.is_empty()
                && (self.b_splitanywhere || (frame.flags & BLOCK_FLAG_HEADER) != 0)
            {
                self.full_segments.append(&mut self.ongoing_segment);
                self.b_segment_has_data = true;
            }

            total_written += self.check_segment_change(&frame)?;
            self.ongoing_segment.push_back(frame);
        }

        Ok(total_written)
    }

    /// Convenience helper for writing a single frame (`Write`).
    pub fn write_frame(&mut self, frame: VlcFrame) -> VlcResult<usize> {
        self.write(std::iter::once(frame))
    }

    /// Flushes remaining buffered frames, closes the final segment with `#EXT-X-ENDLIST`, and cleans up (`Close`).
    pub fn close(&mut self) -> VlcResult<()> {
        if self.closed {
            return Ok(());
        }

        self.full_segments.append(&mut self.ongoing_segment);
        let pending = std::mem::take(&mut self.full_segments);
        for frame in pending {
            self.write_frame(frame)?;
        }

        if !self.ongoing_segment.is_empty() {
            self.full_segments.append(&mut self.ongoing_segment);
        }
        if !self.full_segments.is_empty() && !self.file_open {
            self.open_next_file()?;
        }

        if let Err(e) = self.write_segment() {
            self.full_segments.clear();
            self.ongoing_segment.clear();
            self.close_current_segment(true)?;
            self.closed = true;
            return Err(e);
        }

        self.close_current_segment(true)?;

        if self.b_delsegs && self.i_numsegs > 0 {
            for seg in self.segments.drain(..) {
                if !seg.filename.is_empty() {
                    let _ = self.storage.remove_file(&seg.filename);
                }
            }
        } else {
            self.segments.clear();
        }

        self.closed = true;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_module_descriptor_and_segment_path_formatting() {
        let desc = module_descriptor();
        assert_eq!(desc.capability, "sout access");
        assert_eq!(desc.shortname, "LiveHTTP");
        assert_eq!(desc.shortcuts, &["livehttp"]);
        assert!(desc.options.contains(&"initial-segment-number"));

        let fixed = CalendarTime::from_unix_secs(1_700_000_000); // 2023-11-14 22:13:20 UTC
        assert_eq!(
            format_segment_path("/var/hls/%Y%m%d-seg-####.ts", 7, Some(fixed)),
            "/var/hls/20231114-seg-0007.ts"
        );
        assert_eq!(
            format_segment_path("/var/hls/seg-#.ts", 42, Some(fixed)),
            "/var/hls/seg-42.ts"
        );
        assert_eq!(
            format_segment_path("/var/hls/plain.ts", 5, Some(fixed)),
            "/var/hls/plain.ts"
        );
    }

    #[test]
    fn test_aes128_cbc_nist_vector_and_iv_hex() {
        // FIPS-197 Appendix B test vector
        let key: [u8; 16] = [
            0x2b, 0x7e, 0x15, 0x16, 0x28, 0xae, 0xd2, 0xa6, 0xab, 0xf7, 0x15, 0x88, 0x09, 0xcf,
            0x4f, 0x3c,
        ];
        let pt: [u8; 16] = [
            0x32, 0x43, 0xf6, 0xa8, 0x88, 0x5a, 0x30, 0x8d, 0x31, 0x31, 0x98, 0xa2, 0xe0, 0x37,
            0x07, 0x34,
        ];
        let expected_ct: [u8; 16] = [
            0x39, 0x25, 0x84, 0x1d, 0x02, 0xdc, 0x09, 0xfb, 0xdc, 0x11, 0x85, 0x97, 0x19, 0x6a,
            0x0b, 0x32,
        ];

        let mut cipher = Aes128Cbc::new(&key);
        cipher.set_iv([0u8; 16]);
        let mut buf = pt;
        cipher.encrypt_cbc_in_place(&mut buf).unwrap();
        assert_eq!(buf, expected_ct);

        let iv = [
            0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d,
            0x0e, 0x0f,
        ];
        assert_eq!(format_iv_hex(&iv), "0X000102030405060708090a0b0c0d0e0f");
    }

    #[test]
    fn test_segmentation_and_vod_playlist_generation() {
        let cfg = LiveHttpConfig {
            seglen: 3,
            numsegs: 0,
            splitanywhere: true,
            caching: false,
            delsegs: false,
            ratecontrol: true,
            index: Some("/hls/stream.m3u8".into()),
            index_url: Some("https://cdn.example.com/seg-###.ts".into()),
            ..LiveHttpConfig::default()
        };

        let mut out =
            LiveHttpAccessOut::open_with_storage("/hls/seg-###.ts", cfg, MemoryStorage::new())
                .unwrap();

        assert_eq!(
            out.control(AccessOutControlQuery::ControlsPace).unwrap(),
            AccessOutControlReply::ControlsPace(false)
        );

        let mut f1 = VlcFrame::new(vec![0x47; 188]);
        f1.length = vlc_tick_from_sec(1);
        let mut f2 = VlcFrame::new(vec![0x48; 188]);
        f2.length = vlc_tick_from_sec(1);
        let mut f3 = VlcFrame::new(vec![0x49; 188]);
        f3.length = vlc_tick_from_sec(1);

        out.write([f1, f2, f3]).unwrap();
        out.close().unwrap();

        let m3u8 = out.storage().get_text("/hls/stream.m3u8").unwrap();
        assert!(m3u8.contains("#EXTM3U\n"));
        assert!(m3u8.contains("#EXT-X-TARGETDURATION:3\n"));
        assert!(m3u8.contains("#EXT-X-ALLOW-CACHE:NO\n"));
        assert!(m3u8.contains("#EXT-X-PLAYLIST-TYPE:VOD\n"));
        assert!(m3u8.contains("#EXT-X-MEDIA-SEQUENCE:1\n"));
        assert!(m3u8.contains("#EXTINF:2.00,\nhttps://cdn.example.com/seg-001.ts\n"));
        assert!(m3u8.contains("#EXTINF:1.00,\nhttps://cdn.example.com/seg-002.ts\n"));
        assert!(m3u8.ends_with(STR_ENDLIST));
        assert_eq!(out.storage().files.get("/hls/seg-001.ts").unwrap().len(), 376);
        assert_eq!(out.storage().files.get("/hls/seg-002.ts").unwrap().len(), 188);
    }

    #[test]
    fn test_encrypted_segment_pkcs7_padding_and_key_loadfile() {
        let mut storage = MemoryStorage::new();
        let key: [u8; 16] = [0x11; 16];
        storage.insert_file("/keys/key1.bin", key.to_vec());
        storage.insert_file("/keys/load.txt", b"https://keys.example.com/k1\n/keys/key1.bin\n".to_vec());

        let cfg = LiveHttpConfig {
            seglen: 2,
            splitanywhere: true,
            generate_iv: true,
            index: Some("/hls/enc.m3u8".into()),
            key_loadfile: Some("/keys/load.txt".into()),
            ..LiveHttpConfig::default()
        };

        let mut out =
            LiveHttpAccessOut::open_with_storage("/hls/enc-##.ts", cfg, storage).unwrap();
        let fixed_iv = [0xaa; 16];
        out.set_fixed_random_iv(Some(fixed_iv));

        let mut frame = VlcFrame::new(vec![0x5a; 20]); // 20 bytes -> 16 encrypted + 4 stuffed -> 32 bytes total after PKCS#7
        frame.length = vlc_tick_from_sec(1);
        out.write_frame(frame).unwrap();
        out.close().unwrap();

        let seg_bytes = out.storage().files.get("/hls/enc-01.ts").unwrap();
        assert_eq!(seg_bytes.len(), 32);
        assert_ne!(&seg_bytes[..20], &[0x5a; 20]);

        let m3u8 = out.storage().get_text("/hls/enc.m3u8").unwrap();
        assert!(m3u8.contains(
            "#EXT-X-KEY:METHOD=AES-128,URI=\"https://keys.example.com/k1\",IV=0Xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n"
        ));
    }

    #[test]
    fn test_sliding_window_and_old_segment_deletion() {
        let cfg = LiveHttpConfig {
            seglen: 2,
            numsegs: 1,
            delsegs: true,
            splitanywhere: true,
            index: Some("/hls/live.m3u8".into()),
            ..LiveHttpConfig::default()
        };

        let mut out =
            LiveHttpAccessOut::open_with_storage("/hls/seg-##.ts", cfg, MemoryStorage::new())
                .unwrap();

        for i in 0..20u8 {
            let mut f = VlcFrame::new(vec![i; 16]);
            f.length = vlc_tick_from_sec(1);
            out.write_frame(f).unwrap();
        }

        // Before close(), early segments outside the 3*seglen + numsegs*seglen window are deleted.
        assert!(!out.storage().files.contains_key("/hls/seg-01.ts"));
        let m3u8 = out.storage().get_text("/hls/live.m3u8").unwrap();
        assert!(m3u8.contains("#EXT-X-MEDIA-SEQUENCE:"));
        assert!(!m3u8.contains("#EXT-X-PLAYLIST-TYPE:"));

        out.close().unwrap();
    }
}
