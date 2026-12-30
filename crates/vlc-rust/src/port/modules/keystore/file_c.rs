//! Pure-Rust port of `videolan/vlc` `modules/keystore/file.c` (and its
//! companion types from `modules/keystore/file_crypt.h`,
//! `modules/keystore/list_util.h`, and `include/vlc_keystore.h`).
//!
//! Copyright © 2015-2016 VLC authors, VideoLAN and VideoLabs
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or (at
//! your option) any later version.
//!
//! This program is distributed in the hope that it will be useful, but WITHOUT
//! ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or
//! FITNESS FOR A PARTICULAR PURPOSE. See the GNU Lesser General Public License
//! for more details.

use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::prelude::*;

/// Plaintext file keystore module metadata (`vlc_module_begin()`).
pub const MODULE_PLAIN_SHORTNAME: &str = "File keystore (plaintext)";
pub const MODULE_PLAIN_DESCRIPTION: &str =
    "Secrets are stored on a file without any encryption";
pub const MODULE_PLAIN_CAPABILITY: &str = "keystore";
pub const MODULE_PLAIN_SCORE: i32 = 0;
pub const MODULE_PLAIN_SHORTCUT: &str = "file_plaintext";
pub const OPT_KEYSTORE_FILE: &str = "keystore-file";

/// Encrypted file keystore submodule metadata (`CRYPTFILE`).
pub const MODULE_CRYPT_SHORTNAME: &str = "Crypt keystore";
pub const MODULE_CRYPT_DESCRIPTION: &str =
    "Secrets are stored encrypted on a file";
pub const MODULE_CRYPT_CAPABILITY: &str = "keystore";
pub const MODULE_CRYPT_SCORE: i32 = 1;
pub const MODULE_CRYPT_SHORTCUT: &str = "file_crypt";

/// Number of keystore lookup keys (`KEY_MAX` in `vlc_keystore.h`).
pub const KEY_MAX: usize = 8;

/// Ordered key names matching `ppsz_keys` in `modules/keystore/file.c`.
pub const KEY_NAMES: [&str; KEY_MAX] = [
    "protocol",
    "user",
    "server",
    "path",
    "port",
    "realm",
    "authtype",
    "scope",
];

/// Keystore attribute keys (`enum vlc_keystore_key`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum KeystoreKey {
    Protocol = 0,
    User = 1,
    Server = 2,
    Path = 3,
    Port = 4,
    Realm = 5,
    Authtype = 6,
    Scope = 7,
}

impl KeystoreKey {
    /// Converts a zero-based index (`0..KEY_MAX`) into a [`KeystoreKey`].
    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::Protocol),
            1 => Some(Self::User),
            2 => Some(Self::Server),
            3 => Some(Self::Path),
            4 => Some(Self::Port),
            5 => Some(Self::Realm),
            6 => Some(Self::Authtype),
            7 => Some(Self::Scope),
            _ => None,
        }
    }

    /// Returns the canonical string name for this key.
    pub const fn as_str(self) -> &'static str {
        KEY_NAMES[self as usize]
    }
}

/// Maps a key name string to a [`KeystoreKey`] (`str2key` in `file.c`).
pub fn str2key(key: &str) -> Option<KeystoreKey> {
    for (idx, &candidate) in KEY_NAMES.iter().enumerate() {
        if candidate == key {
            return KeystoreKey::from_index(idx);
        }
    }
    None
}

/// Maps a [`KeystoreKey`] to its canonical string name.
pub const fn key2str(key: KeystoreKey) -> &'static str {
    key.as_str()
}

/// Fixed-size array of optional keystore values (`const char *ppsz_values[KEY_MAX]`).
pub type KeystoreValues = [Option<String>; KEY_MAX];

/// Keystore entry (`struct vlc_keystore_entry`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeystoreEntry {
    pub values: KeystoreValues,
    pub secret: Option<Vec<u8>>,
}

impl KeystoreEntry {
    /// Creates an empty keystore entry with all values and secret unset.
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces the stored secret (`vlc_keystore_entry_set_secret`).
    pub fn set_secret(&mut self, secret: &[u8]) {
        self.secret = Some(secret.to_vec());
    }

    /// Clears all key values and releases the secret (`vlc_keystore_release_entry`).
    pub fn release(&mut self) {
        for slot in &mut self.values {
            *slot = None;
        }
        self.secret = None;
    }
}

/// Copies all non-`None` values from `src` into `dst` (`ks_values_copy`).
pub fn ks_values_copy(dst: &mut KeystoreValues, src: &[Option<&str>; KEY_MAX]) {
    for i in 0..KEY_MAX {
        if let Some(val) = src[i] {
            dst[i] = Some(val.to_owned());
        }
    }
}

/// Dynamic list of keystore entries (`struct ks_list` in `list_util.h`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KsList {
    pub entries: Vec<KeystoreEntry>,
}

impl KsList {
    /// Creates an empty entry list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a fresh empty entry and returns a mutable reference to it
    /// (`ks_list_new_entry`).
    pub fn new_entry(&mut self) -> &mut KeystoreEntry {
        self.entries.push(KeystoreEntry::new());
        let last = self.entries.len() - 1;
        &mut self.entries[last]
    }

    /// Releases all entries in the list (`ks_list_free`).
    pub fn free(&mut self) {
        self.entries.clear();
    }

    /// Finds the index of the next active entry matching `values` starting at
    /// `start_index` (`ks_list_find_entry`).
    ///
    /// A `None` element in `values` acts as a wildcard; released entries
    /// (`secret.is_none()`) are skipped. If `start_index` is provided, it is
    /// updated to `matched_index + 1` on a match.
    pub fn find_entry_index(
        &self,
        values: &[Option<&str>; KEY_MAX],
        mut start_index: Option<&mut usize>,
    ) -> Option<usize> {
        let start = start_index.as_deref().copied().unwrap_or(0);
        for i in start..self.entries.len() {
            let entry = &self.entries[i];
            if entry.secret.is_none() {
                continue;
            }

            let mut is_match = true;
            for j in 0..KEY_MAX {
                let Some(wanted) = values[j] else {
                    continue;
                };
                match entry.values[j].as_deref() {
                    Some(actual) if actual == wanted => {}
                    _ => {
                        is_match = false;
                        break;
                    }
                }
            }

            if is_match {
                if let Some(ref mut idx) = start_index {
                    **idx = i + 1;
                }
                return Some(i);
            }
        }
        None
    }

    /// Mutable variant of [`KsList::find_entry_index`].
    pub fn find_entry_mut(
        &mut self,
        values: &[Option<&str>; KEY_MAX],
        start_index: Option<&mut usize>,
    ) -> Option<&mut KeystoreEntry> {
        let idx = self.find_entry_index(values, start_index)?;
        Some(&mut self.entries[idx])
    }
}

/// Cryptographic backend abstraction (`struct crypt` in `file_crypt.h`).
pub trait CryptBackend: Send {
    /// Encrypts `plaintext` into ciphertext bytes (`pf_encrypt`).
    fn encrypt(&mut self, plaintext: &[u8]) -> VlcResult<Vec<u8>>;

    /// Decrypts `ciphertext` into plaintext bytes (`pf_decrypt`).
    fn decrypt(&mut self, ciphertext: &[u8]) -> VlcResult<Vec<u8>>;

    /// Cleans up backend state on keystore close (`pf_clean`).
    fn clean(&mut self) {}
}

const B64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Encodes binary bytes into standard RFC 4648 Base64 (`vlc_b64_encode_binary`).
pub fn vlc_b64_encode_binary(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(B64_ALPHABET[((triple >> 18) & 0x3f) as usize] as char);
        out.push(B64_ALPHABET[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64_ALPHABET[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(B64_ALPHABET[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Encodes a UTF-8 string into standard Base64 (`vlc_b64_encode`).
pub fn vlc_b64_encode(input: &str) -> String {
    vlc_b64_encode_binary(input.as_bytes())
}

const fn b64_val(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

/// Decodes a standard Base64 string into binary bytes (`vlc_b64_decode_binary`).
pub fn vlc_b64_decode_binary(input: &str) -> VlcResult<Vec<u8>> {
    let trimmed = input.trim_end_matches(['\r', '\n']);
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let bytes = trimmed.as_bytes();
    if bytes.len() % 4 != 0 {
        return Err(VlcError::InvalidArg("invalid base64 length".to_owned()));
    }

    let num_chunks = bytes.len() / 4;
    let mut out = Vec::with_capacity(num_chunks * 3);

    for (chunk_idx, chunk) in bytes.chunks_exact(4).enumerate() {
        let v0 = b64_val(chunk[0])
            .ok_or_else(|| VlcError::InvalidArg("invalid base64 character".to_owned()))?;
        let v1 = b64_val(chunk[1])
            .ok_or_else(|| VlcError::InvalidArg("invalid base64 character".to_owned()))?;
        out.push((v0 << 2) | (v1 >> 4));

        if chunk[2] == b'=' {
            if chunk[3] != b'=' || chunk_idx + 1 != num_chunks {
                return Err(VlcError::InvalidArg("invalid base64 padding".to_owned()));
            }
            break;
        }
        let v2 = b64_val(chunk[2])
            .ok_or_else(|| VlcError::InvalidArg("invalid base64 character".to_owned()))?;
        out.push((v1 << 4) | (v2 >> 2));

        if chunk[3] == b'=' {
            if chunk_idx + 1 != num_chunks {
                return Err(VlcError::InvalidArg("invalid base64 padding".to_owned()));
            }
            break;
        }
        let v3 = b64_val(chunk[3])
            .ok_or_else(|| VlcError::InvalidArg("invalid base64 character".to_owned()))?;
        out.push((v2 << 6) | v3);
    }

    Ok(out)
}

/// Decodes a Base64 string into a UTF-8 `String` (`vlc_b64_decode`).
pub fn vlc_b64_decode(input: &str) -> VlcResult<String> {
    let bytes = vlc_b64_decode_binary(input)?;
    String::from_utf8(bytes)
        .map_err(|_| VlcError::InvalidArg("decoded base64 is not valid UTF-8".to_owned()))
}

/// Serializes keystore key/value pairs as `key1:VAL1_B64,key2:VAL2_B64`
/// (`values_write` in `file.c`).
pub fn format_values(values: &[Option<&str>; KEY_MAX]) -> String {
    let mut out = String::new();
    let mut first = true;
    for (i, &val_opt) in values.iter().enumerate() {
        let Some(val) = val_opt else {
            continue;
        };
        if !first {
            out.push(',');
        }
        first = false;
        out.push_str(KEY_NAMES[i]);
        out.push(':');
        out.push_str(&vlc_b64_encode(val));
    }
    out
}

/// Formats a single keystore entry line (`{key1:VALUE1_B64,...}:PASSWORD_B64`),
/// returning `None` if the entry has no secret.
pub fn format_entry_line(entry: &KeystoreEntry) -> Option<String> {
    let secret = entry.secret.as_ref()?;
    let mut refs: [Option<&str>; KEY_MAX] = [None; KEY_MAX];
    for i in 0..KEY_MAX {
        refs[i] = entry.values[i].as_deref();
    }
    let vals = format_values(&refs);
    let secret_b64 = vlc_b64_encode_binary(secret);
    Some(format!("{{{vals}}}:{secret_b64}"))
}

/// Parses a single keystore line `{key1:VALUE1_B64,...}:PASSWORD_B64`
/// (matching the line parser inside `file_read` in `file.c`).
pub fn parse_entry_line(line: &str) -> VlcResult<KeystoreEntry> {
    let line = line.trim_end_matches(['\r', '\n']);
    let mut rest = line
        .strip_prefix('{')
        .ok_or_else(|| VlcError::InvalidArg("missing opening '{'".to_owned()))?;

    let mut entry = KeystoreEntry::new();
    let mut found_end = false;

    while !rest.is_empty() && !found_end {
        let colon_pos = rest
            .find(':')
            .filter(|&pos| pos > 0)
            .ok_or_else(|| VlcError::InvalidArg("missing or empty key".to_owned()))?;

        let key_str = &rest[..colon_pos];
        let key = str2key(key_str)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown keystore key: {key_str}")))?;
        rest = &rest[colon_pos + 1..];

        let sep_pos = rest
            .find([',', '}'])
            .filter(|&pos| pos > 0)
            .ok_or_else(|| VlcError::InvalidArg("missing or empty value".to_owned()))?;

        let sep = rest.as_bytes()[sep_pos];
        if sep == b'}' {
            found_end = true;
        }

        let val_b64 = &rest[..sep_pos];
        let decoded_val = vlc_b64_decode(val_b64)?;
        entry.values[key as usize] = Some(decoded_val);
        rest = &rest[sep_pos + 1..];
    }

    if !found_end {
        return Err(VlcError::InvalidArg("unterminated keystore header".to_owned()));
    }

    let secret_b64 = rest
        .strip_prefix(':')
        .ok_or_else(|| VlcError::InvalidArg("missing ':' before secret".to_owned()))?;

    let secret = vlc_b64_decode_binary(secret_b64)?;
    entry.secret = Some(secret);
    Ok(entry)
}

fn truncate_or_unlink(file: &mut File, path: &Path) {
    if file.seek(SeekFrom::Start(0)).is_err() || file.set_len(0).is_err() {
        let _ = fs::remove_file(path);
    }
}

fn file_read(file: &mut File, path: &Path, list: &mut KsList) -> VlcResult<()> {
    file.seek(SeekFrom::Start(0))
        .map_err(|e| VlcError::Io(e.to_string()))?;

    let mut reader = BufReader::new(&*file);
    let mut line = String::new();
    let mut valid = true;

    loop {
        line.clear();
        let read = reader
            .read_line(&mut line)
            .map_err(|e| VlcError::Io(e.to_string()))?;
        if read == 0 {
            break;
        }
        match parse_entry_line(&line) {
            Ok(entry) => list.entries.push(entry),
            Err(_) => {
                valid = false;
                break;
            }
        }
    }

    drop(reader);
    if !valid {
        truncate_or_unlink(file, path);
    }
    Ok(())
}

fn file_save(file: &mut File, path: &Path, list: &KsList) -> VlcResult<()> {
    if file.seek(SeekFrom::Start(0)).is_err() || file.set_len(0).is_err() {
        let _ = fs::remove_file(path);
        return Err(VlcError::Io("failed to rewind/truncate keystore file".to_owned()));
    }

    let write_res: std::io::Result<()> = (|| {
        for entry in &list.entries {
            if let Some(line) = format_entry_line(entry) {
                writeln!(file, "{line}")?;
            }
        }
        file.flush()
    })();

    if let Err(err) = write_res {
        truncate_or_unlink(file, path);
        return Err(VlcError::Io(err.to_string()));
    }
    Ok(())
}

/// File-backed (plaintext or encrypted) VLC keystore (`vlc_keystore` +
/// `vlc_keystore_sys`).
pub struct FileKeystore {
    file_path: PathBuf,
    crypt: Option<Box<dyn CryptBackend>>,
}

impl FileKeystore {
    /// Opens or creates a plaintext file keystore (`Open` in `file.c`).
    pub fn open(file_path: impl AsRef<Path>) -> VlcResult<Self> {
        let path = file_path.as_ref().to_path_buf();
        if fs::metadata(&path).is_err() {
            OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .map_err(|e| VlcError::Io(e.to_string()))?;
        }
        Ok(Self {
            file_path: path,
            crypt: None,
        })
    }

    /// Opens or creates an encrypted file keystore (`OpenCrypt` in `file.c`).
    pub fn open_crypt(
        file_path: impl AsRef<Path>,
        crypt: Box<dyn CryptBackend>,
    ) -> VlcResult<Self> {
        let mut ks = Self::open(file_path)?;
        ks.crypt = Some(crypt);
        Ok(ks)
    }

    /// Returns the path of the backing keystore file.
    pub fn file_path(&self) -> &Path {
        &self.file_path
    }

    /// Returns `true` if secrets are encrypted via a [`CryptBackend`].
    pub fn is_crypted(&self) -> bool {
        self.crypt.is_some()
    }

    /// Stores or replaces a secret associated with `values` (`Store` in `file.c`).
    pub fn store(
        &mut self,
        values: &[Option<&str>; KEY_MAX],
        secret: &[u8],
        _label: Option<&str>,
    ) -> VlcResult<()> {
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&self.file_path)
            .map_err(|e| VlcError::Io(e.to_string()))?;

        let mut list = KsList::new();
        file_read(&mut file, &self.file_path, &mut list)?;

        let idx = match list.find_entry_index(values, None) {
            Some(existing) => {
                list.entries[existing].release();
                existing
            }
            None => {
                list.new_entry();
                list.entries.len() - 1
            }
        };

        ks_values_copy(&mut list.entries[idx].values, values);

        if let Some(ref mut crypt) = self.crypt {
            let encrypted = crypt.encrypt(secret)?;
            if encrypted.is_empty() {
                return Err(VlcError::Generic(
                    "crypt backend produced empty ciphertext".to_owned(),
                ));
            }
            list.entries[idx].set_secret(&encrypted);
        } else {
            list.entries[idx].set_secret(secret);
        }

        file_save(&mut file, &self.file_path, &list)
    }

    /// Finds all entries matching `values` (`Find` in `file.c`).
    pub fn find(&mut self, values: &[Option<&str>; KEY_MAX]) -> VlcResult<Vec<KeystoreEntry>> {
        let mut file = OpenOptions::new()
            .read(true)
            .open(&self.file_path)
            .map_err(|e| VlcError::Io(e.to_string()))?;

        let mut list = KsList::new();
        file_read(&mut file, &self.file_path, &mut list)?;

        let mut out = Vec::new();
        let mut index = 0usize;
        while let Some(found_idx) = list.find_entry_index(values, Some(&mut index)) {
            let mut out_entry = KeystoreEntry::new();
            let src_refs: [Option<&str>; KEY_MAX] = [
                list.entries[found_idx].values[0].as_deref(),
                list.entries[found_idx].values[1].as_deref(),
                list.entries[found_idx].values[2].as_deref(),
                list.entries[found_idx].values[3].as_deref(),
                list.entries[found_idx].values[4].as_deref(),
                list.entries[found_idx].values[5].as_deref(),
                list.entries[found_idx].values[6].as_deref(),
                list.entries[found_idx].values[7].as_deref(),
            ];
            ks_values_copy(&mut out_entry.values, &src_refs);

            let raw_secret = list.entries[found_idx]
                .secret
                .as_deref()
                .ok_or_else(|| VlcError::Generic("entry missing secret".to_owned()))?;

            if let Some(ref mut crypt) = self.crypt {
                let decrypted = crypt.decrypt(raw_secret)?;
                if decrypted.is_empty() {
                    return Err(VlcError::Generic(
                        "crypt backend produced empty plaintext".to_owned(),
                    ));
                }
                out_entry.set_secret(&decrypted);
            } else {
                out_entry.set_secret(raw_secret);
            }

            out.push(out_entry);
        }

        Ok(out)
    }

    /// Removes all entries matching `values` and returns the count removed
    /// (`Remove` in `file.c`).
    pub fn remove(&mut self, values: &[Option<&str>; KEY_MAX]) -> VlcResult<usize> {
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&self.file_path)
            .map_err(|e| VlcError::Io(e.to_string()))?;

        let mut list = KsList::new();
        file_read(&mut file, &self.file_path, &mut list)?;

        let mut count = 0usize;
        let mut index = 0usize;
        while let Some(found_idx) = list.find_entry_index(values, Some(&mut index)) {
            list.entries[found_idx].release();
            count += 1;
        }

        if count > 0 {
            file_save(&mut file, &self.file_path, &list)?;
        }

        Ok(count)
    }
}

impl Drop for FileKeystore {
    fn drop(&mut self) {
        if let Some(ref mut crypt) = self.crypt {
            crypt.clean();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_keystore_path(tag: &str) -> PathBuf {
        let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "vlc_rust_keystore_{tag}_{}_{id}.dat",
            std::process::id()
        ))
    }

    struct XorCrypt {
        key: u8,
        cleaned: Arc<AtomicBool>,
    }

    impl CryptBackend for XorCrypt {
        fn encrypt(&mut self, plaintext: &[u8]) -> VlcResult<Vec<u8>> {
            Ok(plaintext.iter().map(|&b| b ^ self.key).collect())
        }

        fn decrypt(&mut self, ciphertext: &[u8]) -> VlcResult<Vec<u8>> {
            Ok(ciphertext.iter().map(|&b| b ^ self.key).collect())
        }

        fn clean(&mut self) {
            self.cleaned.store(true, Ordering::SeqCst);
        }
    }

    #[test]
    fn test_key_mapping_and_constants() {
        assert_eq!(KEY_MAX, 8);
        assert_eq!(KEY_NAMES.len(), KEY_MAX);
        for (i, &name) in KEY_NAMES.iter().enumerate() {
            let key = str2key(name).expect("known key");
            assert_eq!(key as usize, i);
            assert_eq!(key2str(key), name);
        }
        assert_eq!(str2key("unknown"), None);
        assert_eq!(KeystoreKey::from_index(KEY_MAX), None);
    }

    #[test]
    fn test_base64_roundtrip_and_errors() {
        assert_eq!(vlc_b64_encode(""), "");
        assert_eq!(vlc_b64_decode("").unwrap(), "");
        assert_eq!(vlc_b64_encode("http"), "aHR0cA==");
        assert_eq!(vlc_b64_decode("aHR0cA==").unwrap(), "http");
        assert_eq!(vlc_b64_encode("alice"), "YWxpY2U=");
        assert_eq!(vlc_b64_decode("YWxpY2U=").unwrap(), "alice");

        let raw = [0x00u8, 0x7f, 0x80, 0xff, 0x13, 0x37];
        let enc = vlc_b64_encode_binary(&raw);
        assert_eq!(vlc_b64_decode_binary(&enc).unwrap(), raw);
        assert_eq!(
            vlc_b64_decode_binary(&format!("{enc}\r\n")).unwrap(),
            raw
        );

        assert!(vlc_b64_decode_binary("abc").is_err());
        assert!(vlc_b64_decode_binary("ab=d").is_err());
        assert!(vlc_b64_decode_binary("!!!!").is_err());
    }

    #[test]
    fn test_format_and_parse_entry_line() {
        let mut entry = KeystoreEntry::new();
        entry.values[KeystoreKey::Protocol as usize] = Some("https".to_owned());
        entry.values[KeystoreKey::User as usize] = Some("bob".to_owned());
        entry.values[KeystoreKey::Server as usize] = Some("vlc.org".to_owned());
        entry.set_secret(b"hunter2");

        let line = format_entry_line(&entry).expect("has secret");
        assert_eq!(
            line,
            "{protocol:aHR0cHM=,user:Ym9i,server:dmxjLm9yZw==}:aHVudGVyMg=="
        );

        let parsed = parse_entry_line(&format!("{line}\r\n")).expect("valid line");
        assert_eq!(parsed, entry);

        assert!(parse_entry_line("protocol:aHR0cA==}:YQ==").is_err());
        assert!(parse_entry_line("{badkey:aHR0cA==}:YQ==").is_err());
        assert!(parse_entry_line("{protocol:}:YQ==").is_err());
        assert!(parse_entry_line("{protocol:aHR0cA==}YQ==").is_err());
    }

    #[test]
    fn test_plaintext_store_find_replace_and_remove() {
        let path = temp_keystore_path("plain");
        let _ = fs::remove_file(&path);

        let mut ks = FileKeystore::open(&path).expect("open keystore");
        assert!(!ks.is_crypted());

        let mut q1: [Option<&str>; KEY_MAX] = [None; KEY_MAX];
        q1[KeystoreKey::Protocol as usize] = Some("http");
        q1[KeystoreKey::User as usize] = Some("alice");
        q1[KeystoreKey::Server as usize] = Some("example.com");
        ks.store(&q1, b"pass1", Some("label")).expect("store 1");

        let mut q2: [Option<&str>; KEY_MAX] = [None; KEY_MAX];
        q2[KeystoreKey::Protocol as usize] = Some("ftp");
        q2[KeystoreKey::User as usize] = Some("bob");
        q2[KeystoreKey::Server as usize] = Some("example.com");
        ks.store(&q2, b"pass2", None).expect("store 2");

        // Overwrite q1 with new secret
        ks.store(&q1, b"pass1_new", None).expect("overwrite 1");

        // Wildcard search on server == "example.com"
        let mut wildcard: [Option<&str>; KEY_MAX] = [None; KEY_MAX];
        wildcard[KeystoreKey::Server as usize] = Some("example.com");
        let found = ks.find(&wildcard).expect("find wildcard");
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].secret.as_deref(), Some(b"pass1_new".as_slice()));
        assert_eq!(found[1].secret.as_deref(), Some(b"pass2".as_slice()));

        // Remove only ftp entry and verify persistence across reopen
        assert_eq!(ks.remove(&q2).expect("remove 2"), 1);
        drop(ks);

        let mut ks_reopened = FileKeystore::open(&path).expect("reopen");
        let remaining = ks_reopened.find(&wildcard).expect("find remaining");
        assert_eq!(remaining.len(), 1);
        assert_eq!(
            remaining[0].secret.as_deref(),
            Some(b"pass1_new".as_slice())
        );

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_crypt_keystore_and_corrupt_file_recovery() {
        let path = temp_keystore_path("crypt");
        let _ = fs::remove_file(&path);

        let cleaned = Arc::new(AtomicBool::new(false));
        {
            let mut ks = FileKeystore::open_crypt(
                &path,
                Box::new(XorCrypt {
                    key: 0x5A,
                    cleaned: Arc::clone(&cleaned),
                }),
            )
            .expect("open crypt");
            assert!(ks.is_crypted());

            let mut vals: [Option<&str>; KEY_MAX] = [None; KEY_MAX];
            vals[KeystoreKey::Protocol as usize] = Some("smb");
            vals[KeystoreKey::Server as usize] = Some("nas.local");
            ks.store(&vals, b"topsecret", None).expect("store crypt");

            // Confirm on-disk secret is encrypted, not plaintext b64
            let disk = fs::read_to_string(&path).expect("read disk");
            assert!(!disk.contains(&vlc_b64_encode("topsecret")));

            let found = ks.find(&vals).expect("find crypt");
            assert_eq!(found.len(), 1);
            assert_eq!(found[0].secret.as_deref(), Some(b"topsecret".as_slice()));
        }
        assert!(cleaned.load(Ordering::SeqCst));

        // Corrupt the file and verify read recovers by removing/truncating it
        fs::write(&path, "not_a_valid_keystore_line\n").expect("write corrupt");
        let mut ks_plain = FileKeystore::open(&path).expect("open corrupt");
        let all_none: [Option<&str>; KEY_MAX] = [None; KEY_MAX];
        let entries = ks_plain.find(&all_none).expect("find on corrupt");
        assert!(entries.is_empty());

        let _ = fs::remove_file(&path);
    }
}
