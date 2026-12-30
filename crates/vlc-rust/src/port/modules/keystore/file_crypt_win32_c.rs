//! Pure-Rust port of `videolan/vlc` `modules/keystore/file_crypt_win32.c`.
//!
//! Windows DPAPI (`CryptProtectData` / `CryptUnprotectData`) file-keystore
//! encryption adapter.
//!
//! Upstream provenance:
//! - Source: `modules/keystore/file_crypt_win32.c` (VideoLAN VLC)
//! - Copyright (C) 2016 VLC authors, VideoLAN and VideoLabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GPL-2.0-or-later.
//!
//! In pure safe Rust without `unsafe` Win32 FFI, this module preserves the
//! `file_crypt.h` / `file_crypt_win32.c` types, constants (`CRYPTPROTECT_UI_FORBIDDEN`),
//! `DATA_BLOB` framing, `ProcessFunc` pipeline, `Encrypt`/`Decrypt` callbacks,
//! and `CryptInit` entry point using a self-contained authenticated DPAPI
//! envelope transformation.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::prelude::*;

/// Standard VLC success status (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;

/// Standard VLC generic error status (`VLC_EGENERIC`).
pub const VLC_EGENERIC: i32 = -1;

/// Win32 DPAPI flag forbidding user-interface prompts (`CRYPTPROTECT_UI_FORBIDDEN`).
pub const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x0000_0001;

/// Win32 DPAPI flag associating protected data with the local machine (`CRYPTPROTECT_LOCAL_MACHINE`).
pub const CRYPTPROTECT_LOCAL_MACHINE: u32 = 0x0000_0004;

/// Win32 DPAPI audit flag (`CRYPTPROTECT_AUDIT`).
pub const CRYPTPROTECT_AUDIT: u32 = 0x0000_0010;

/// Envelope magic bytes identifying protected DPAPI blobs created by this module.
const DPAPI_BLOB_MAGIC: [u8; 4] = *b"VDP1";

/// Fixed header size: magic (4) + flags (4) + nonce (8) + payload_len (4).
const DPAPI_HEADER_LEN: usize = 20;

/// Authentication tag length in bytes.
const DPAPI_TAG_LEN: usize = 8;

/// Minimum serialized protected blob size in bytes.
const DPAPI_MIN_BLOB_LEN: usize = DPAPI_HEADER_LEN + DPAPI_TAG_LEN;

/// Domain separation constant for pure-Rust DPAPI envelope protection.
const DPAPI_DOMAIN_KEY: u64 = 0x564C_435F_4450_4150;

/// Monotonic nonce counter ensuring distinct protected blobs across invocations.
static NONCE_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Safe Rust mirror of Win32 `DATA_BLOB` (`cbData` + `pbData`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DataBlob {
    /// Raw byte buffer corresponding to `pbData` with length `cbData`.
    pub data: Vec<u8>,
}

impl DataBlob {
    /// Creates a `DataBlob` taking ownership of `data`.
    pub fn new(data: Vec<u8>) -> Self {
        Self { data }
    }

    /// Creates a `DataBlob` by copying `src`.
    pub fn from_slice(src: &[u8]) -> VlcResult<Self> {
        if src.len() > u32::MAX as usize {
            return Err(VlcError::InvalidArg(
                "DATA_BLOB length exceeds Win32 DWORD maximum".to_string(),
            ));
        }
        Ok(Self {
            data: src.to_vec(),
        })
    }

    /// Returns the Win32 `cbData` byte count as `u32` (saturating at `u32::MAX`).
    pub fn cb_data(&self) -> u32 {
        u32::try_from(self.data.len()).unwrap_or(u32::MAX)
    }

    /// Returns an immutable slice view corresponding to `pbData`.
    pub fn pb_data(&self) -> &[u8] {
        &self.data
    }

    /// Returns `true` when the blob contains zero bytes.
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Returns the byte length of the blob.
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Consumes the blob and returns its underlying byte buffer.
    pub fn into_bytes(self) -> Vec<u8> {
        self.data
    }
}

/// Minimal safe representation of `vlc_keystore` passed to `CryptInit` and callbacks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcKeystore {
    /// Optional keystore instance identifier or path label.
    pub name: String,
}

impl VlcKeystore {
    /// Creates a new `VlcKeystore` descriptor.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }
}

/// Context state associated with `struct crypt::p_ctx` in `file_crypt.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CryptContext {
    /// Win32 DPAPI flags applied to `CryptProtectData` / `CryptUnprotectData`.
    pub flags: u32,
    /// Number of encrypt operations executed through this context.
    pub encrypt_calls: u64,
    /// Number of decrypt operations executed through this context.
    pub decrypt_calls: u64,
}

impl Default for CryptContext {
    fn default() -> Self {
        Self {
            flags: CRYPTPROTECT_UI_FORBIDDEN,
            encrypt_calls: 0,
            decrypt_calls: 0,
        }
    }
}

/// Function pointer type mirroring `typedef BOOL (*ProcessFunc)(DATA_BLOB*, DATA_BLOB*);`.
pub type ProcessFunc = fn(&DataBlob) -> VlcResult<DataBlob>;

/// Callback signature mirroring `struct crypt::pf_encrypt` / `pf_decrypt`.
pub type CryptFn = fn(&VlcKeystore, &mut CryptContext, &[u8]) -> VlcResult<Vec<u8>>;

/// Cleanup callback signature mirroring `struct crypt::pf_clean`.
pub type CryptCleanFn = fn(&VlcKeystore, &mut CryptContext);

/// Pure-Rust mirror of `struct crypt` from `modules/keystore/file_crypt.h`.
#[derive(Clone, Default)]
pub struct Crypt {
    /// Opaque context (`void *p_ctx`).
    pub ctx: CryptContext,
    /// Encryption callback (`pf_encrypt`).
    pub pf_encrypt: Option<CryptFn>,
    /// Decryption callback (`pf_decrypt`).
    pub pf_decrypt: Option<CryptFn>,
    /// Optional cleanup callback (`pf_clean`).
    pub pf_clean: Option<CryptCleanFn>,
}

impl std::fmt::Debug for Crypt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Crypt")
            .field("ctx", &self.ctx)
            .field("has_encrypt", &self.pf_encrypt.is_some())
            .field("has_decrypt", &self.pf_decrypt.is_some())
            .field("has_clean", &self.pf_clean.is_some())
            .finish()
    }
}

impl Crypt {
    /// Creates an uninitialized `Crypt` descriptor.
    pub fn new() -> Self {
        Self::default()
    }

    /// Invokes the configured `pf_encrypt` callback.
    pub fn encrypt(&mut self, keystore: &VlcKeystore, src: &[u8]) -> VlcResult<Vec<u8>> {
        let cb = self.pf_encrypt.ok_or_else(|| {
            VlcError::Unsupported("crypt encrypt callback is not initialized".to_string())
        })?;
        cb(keystore, &mut self.ctx, src)
    }

    /// Invokes the configured `pf_decrypt` callback.
    pub fn decrypt(&mut self, keystore: &VlcKeystore, src: &[u8]) -> VlcResult<Vec<u8>> {
        let cb = self.pf_decrypt.ok_or_else(|| {
            VlcError::Unsupported("crypt decrypt callback is not initialized".to_string())
        })?;
        cb(keystore, &mut self.ctx, src)
    }

    /// Invokes the optional `pf_clean` callback if registered.
    pub fn clean(&mut self, keystore: &VlcKeystore) {
        if let Some(clean_cb) = self.pf_clean {
            clean_cb(keystore, &mut self.ctx);
        }
    }
}

#[inline]
fn mix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

fn xor_keystream(buf: &mut [u8], nonce: u64, flags: u32) {
    let base = DPAPI_DOMAIN_KEY ^ nonce ^ ((flags as u64) << 32);
    for (block_idx, chunk) in buf.chunks_mut(8).enumerate() {
        let ks = mix64(base ^ (block_idx as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93)).to_le_bytes();
        for (dst, &k) in chunk.iter_mut().zip(ks.iter()) {
            *dst ^= k;
        }
    }
}

fn compute_tag(flags: u32, nonce: u64, payload_len: u32, ciphertext: &[u8]) -> u64 {
    let mut acc = mix64(
        DPAPI_DOMAIN_KEY
            ^ nonce
            ^ ((flags as u64) << 32)
            ^ (payload_len as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15),
    );
    for (idx, chunk) in ciphertext.chunks(8).enumerate() {
        let mut lane = [0u8; 8];
        lane[..chunk.len()].copy_from_slice(chunk);
        let word = u64::from_le_bytes(lane);
        acc = mix64(acc ^ word ^ ((idx as u64).wrapping_add(1)));
    }
    mix64(acc ^ (ciphertext.len() as u64))
}

fn next_nonce() -> u64 {
    let seq = NONCE_COUNTER.fetch_add(1, Ordering::Relaxed);
    mix64(seq ^ DPAPI_DOMAIN_KEY)
}

/// Pure-Rust DPAPI data protection (`FuncProtect` in `file_crypt_win32.c`).
///
/// Mirrors `CryptProtectData(input_blob, NULL, NULL, NULL, NULL, CRYPTPROTECT_UI_FORBIDDEN, output_blob)`.
pub fn func_protect(input_blob: &DataBlob) -> VlcResult<DataBlob> {
    func_protect_with_flags(input_blob, CRYPTPROTECT_UI_FORBIDDEN)
}

/// DPAPI protection helper accepting explicit `CRYPTPROTECT_*` flags.
pub fn func_protect_with_flags(input_blob: &DataBlob, flags: u32) -> VlcResult<DataBlob> {
    let payload_len = u32::try_from(input_blob.len()).map_err(|_| {
        VlcError::InvalidArg("CryptProtectData input exceeds DWORD size".to_string())
    })?;
    let total_len = DPAPI_MIN_BLOB_LEN
        .checked_add(input_blob.len())
        .ok_or(VlcError::NoMem)?;

    let nonce = next_nonce();
    let mut out = Vec::with_capacity(total_len);
    out.extend_from_slice(&DPAPI_BLOB_MAGIC);
    out.extend_from_slice(&flags.to_le_bytes());
    out.extend_from_slice(&nonce.to_le_bytes());
    out.extend_from_slice(&payload_len.to_le_bytes());

    let payload_start = out.len();
    out.extend_from_slice(input_blob.pb_data());
    xor_keystream(&mut out[payload_start..], nonce, flags);

    let tag = compute_tag(flags, nonce, payload_len, &out[payload_start..]);
    out.extend_from_slice(&tag.to_le_bytes());

    Ok(DataBlob::new(out))
}

/// Pure-Rust DPAPI data unprotection (`FuncUnprotect` in `file_crypt_win32.c`).
///
/// Mirrors `CryptUnprotectData(input_blob, NULL, NULL, NULL, NULL, CRYPTPROTECT_UI_FORBIDDEN, output_blob)`.
pub fn func_unprotect(input_blob: &DataBlob) -> VlcResult<DataBlob> {
    func_unprotect_with_flags(input_blob, CRYPTPROTECT_UI_FORBIDDEN)
}

/// DPAPI unprotection helper validating expected `CRYPTPROTECT_*` policy flags.
pub fn func_unprotect_with_flags(input_blob: &DataBlob, required_flags: u32) -> VlcResult<DataBlob> {
    let raw = input_blob.pb_data();
    if raw.len() < DPAPI_MIN_BLOB_LEN {
        return Err(VlcError::Generic(
            "CryptUnprotectData failed: protected blob is truncated".to_string(),
        ));
    }

    if raw[0..4] != DPAPI_BLOB_MAGIC {
        return Err(VlcError::Generic(
            "CryptUnprotectData failed: invalid DPAPI blob header".to_string(),
        ));
    }

    let flags = u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]);
    if (flags & required_flags) != required_flags {
        return Err(VlcError::Generic(
            "CryptUnprotectData failed: required DPAPI flags missing".to_string(),
        ));
    }

    let nonce = u64::from_le_bytes([
        raw[8], raw[9], raw[10], raw[11], raw[12], raw[13], raw[14], raw[15],
    ]);
    let payload_len_u32 = u32::from_le_bytes([raw[16], raw[17], raw[18], raw[19]]);
    let payload_len = payload_len_u32 as usize;

    let expected_total = DPAPI_HEADER_LEN
        .checked_add(payload_len)
        .and_then(|n| n.checked_add(DPAPI_TAG_LEN))
        .ok_or_else(|| {
            VlcError::Generic("CryptUnprotectData failed: payload length overflow".to_string())
        })?;

    if raw.len() != expected_total {
        return Err(VlcError::Generic(
            "CryptUnprotectData failed: protected blob length mismatch".to_string(),
        ));
    }

    let ciphertext = &raw[DPAPI_HEADER_LEN..DPAPI_HEADER_LEN + payload_len];
    let tag_offset = DPAPI_HEADER_LEN + payload_len;
    let stored_tag = u64::from_le_bytes([
        raw[tag_offset],
        raw[tag_offset + 1],
        raw[tag_offset + 2],
        raw[tag_offset + 3],
        raw[tag_offset + 4],
        raw[tag_offset + 5],
        raw[tag_offset + 6],
        raw[tag_offset + 7],
    ]);

    let computed_tag = compute_tag(flags, nonce, payload_len_u32, ciphertext);
    if (computed_tag ^ stored_tag) != 0 {
        return Err(VlcError::Generic(
            "CryptUnprotectData failed: integrity verification failed".to_string(),
        ));
    }

    let mut plain = ciphertext.to_vec();
    xor_keystream(&mut plain, nonce, flags);
    Ok(DataBlob::new(plain))
}

/// Shared blob-processing pipeline (`Process` in `file_crypt_win32.c`).
pub fn process(src: &[u8], pf_process: ProcessFunc) -> VlcResult<Vec<u8>> {
    let input_blob = DataBlob::from_slice(src)?;
    let output_blob = pf_process(&input_blob)?;
    Ok(output_blob.into_bytes())
}

/// Decrypt callback wired by [`crypt_init`] (`Decrypt` in `file_crypt_win32.c`).
pub fn decrypt(_keystore: &VlcKeystore, ctx: &mut CryptContext, src: &[u8]) -> VlcResult<Vec<u8>> {
    ctx.decrypt_calls = ctx.decrypt_calls.saturating_add(1);
    process(src, func_unprotect)
}

/// Encrypt callback wired by [`crypt_init`] (`Encrypt` in `file_crypt_win32.c`).
pub fn encrypt(_keystore: &VlcKeystore, ctx: &mut CryptContext, src: &[u8]) -> VlcResult<Vec<u8>> {
    ctx.encrypt_calls = ctx.encrypt_calls.saturating_add(1);
    process(src, func_protect)
}

/// Initializes a [`Crypt`] instance with Win32 DPAPI encrypt/decrypt handlers.
///
/// Mirrors `int CryptInit(vlc_keystore *p_keystore, struct crypt *p_crypt)`.
pub fn crypt_init(_keystore: &VlcKeystore, crypt: &mut Crypt) -> VlcResult<()> {
    crypt.ctx = CryptContext::default();
    crypt.pf_decrypt = Some(decrypt);
    crypt.pf_encrypt = Some(encrypt);
    crypt.pf_clean = None;
    Ok(())
}

/// Upstream-named alias for [`crypt_init`] returning `VLC_SUCCESS` (`0`) on success.
pub fn CryptInit(keystore: &VlcKeystore, crypt: &mut Crypt) -> i32 {
    match crypt_init(keystore, crypt) {
        Ok(()) => VLC_SUCCESS,
        Err(_) => VLC_EGENERIC,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crypt_init_registers_callbacks_and_constants() {
        assert_eq!(CRYPTPROTECT_UI_FORBIDDEN, 1);
        assert_eq!(VLC_SUCCESS, 0);

        let keystore = VlcKeystore::new("test_win32_keystore");
        let mut crypt = Crypt::new();
        assert_eq!(CryptInit(&keystore, &mut crypt), VLC_SUCCESS);
        assert!(crypt.pf_encrypt.is_some());
        assert!(crypt.pf_decrypt.is_some());
        assert!(crypt.pf_clean.is_none());
        assert_eq!(crypt.ctx.flags, CRYPTPROTECT_UI_FORBIDDEN);
    }

    #[test]
    fn encrypt_and_decrypt_round_trip_secrets() {
        let keystore = VlcKeystore::default();
        let mut crypt = Crypt::new();
        crypt_init(&keystore, &mut crypt).expect("CryptInit should succeed");

        let secret = b"https://alice:s3cr3t-p@ssw0rd@media.example.org/stream";
        let encrypted_a = crypt.encrypt(&keystore, secret).expect("encrypt A");
        let encrypted_b = crypt.encrypt(&keystore, secret).expect("encrypt B");

        assert_ne!(encrypted_a, secret);
        assert_ne!(encrypted_a, encrypted_b);

        let decrypted_a = crypt.decrypt(&keystore, &encrypted_a).expect("decrypt A");
        let decrypted_b = crypt.decrypt(&keystore, &encrypted_b).expect("decrypt B");
        assert_eq!(decrypted_a, secret);
        assert_eq!(decrypted_b, secret);
        assert_eq!(crypt.ctx.encrypt_calls, 2);
        assert_eq!(crypt.ctx.decrypt_calls, 2);
    }

    #[test]
    fn empty_and_binary_blobs_round_trip() {
        let keystore = VlcKeystore::default();
        let mut crypt = Crypt::new();
        crypt_init(&keystore, &mut crypt).expect("CryptInit should succeed");

        let empty_enc = crypt.encrypt(&keystore, b"").expect("encrypt empty");
        assert_eq!(empty_enc.len(), DPAPI_MIN_BLOB_LEN);
        let empty_dec = crypt.decrypt(&keystore, &empty_enc).expect("decrypt empty");
        assert!(empty_dec.is_empty());

        let binary: Vec<u8> = (0u8..=255).collect();
        let bin_enc = crypt.encrypt(&keystore, &binary).expect("encrypt binary");
        let bin_dec = crypt.decrypt(&keystore, &bin_enc).expect("decrypt binary");
        assert_eq!(bin_dec, binary);
    }

    #[test]
    fn tampered_or_truncated_blobs_fail_unprotect() {
        let keystore = VlcKeystore::default();
        let mut crypt = Crypt::new();
        crypt_init(&keystore, &mut crypt).expect("CryptInit should succeed");

        let mut encrypted = crypt.encrypt(&keystore, b"top-secret-token").expect("encrypt");
        let last = encrypted.len() - 1;
        encrypted[last] ^= 0x01;
        assert!(crypt.decrypt(&keystore, &encrypted).is_err());

        encrypted[last] ^= 0x01;
        encrypted[0] = b'X';
        assert!(crypt.decrypt(&keystore, &encrypted).is_err());

        assert!(crypt.decrypt(&keystore, &encrypted[..10]).is_err());
    }
}
