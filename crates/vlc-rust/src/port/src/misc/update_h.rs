//! Pure-Rust port of `videolan/vlc` `src/misc/update.h`: VLC PGP update private API.
//!
//! Upstream source: `src/misc/update.h`
//! Copyright © 2007-2008 VLC authors and VideoLAN
//! Authors: Rafaël Carré <funman@videolanorg>
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (LGPL-2.1-or-later).

use std::fmt;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

use crate::prelude::*;

/// OpenPGP Signature packet tag (`SIGNATURE_PACKET`).
pub const SIGNATURE_PACKET: u8 = 0x02;
/// OpenPGP Public-Key packet tag (`PUBLIC_KEY_PACKET`).
pub const PUBLIC_KEY_PACKET: u8 = 0x06;
/// OpenPGP User ID packet tag (`USER_ID_PACKET`).
pub const USER_ID_PACKET: u8 = 0x0d;

/// OpenPGP Binary document signature type (`BINARY_SIGNATURE`).
pub const BINARY_SIGNATURE: u8 = 0x00;
/// OpenPGP Canonical text document signature type (`TEXT_SIGNATURE`).
pub const TEXT_SIGNATURE: u8 = 0x01;
/// OpenPGP Generic certification of a User ID and Public-Key packet (`GENERIC_KEY_SIGNATURE`).
pub const GENERIC_KEY_SIGNATURE: u8 = 0x10;
/// OpenPGP Persona certification of a User ID and Public-Key packet (`PERSONA_KEY_SIGNATURE`).
pub const PERSONA_KEY_SIGNATURE: u8 = 0x11;
/// OpenPGP Casual certification of a User ID and Public-Key packet (`CASUAL_KEY_SIGNATURE`).
pub const CASUAL_KEY_SIGNATURE: u8 = 0x12;
/// OpenPGP Positive certification of a User ID and Public-Key packet (`POSITIVE_KEY_SIGNATURE`).
pub const POSITIVE_KEY_SIGNATURE: u8 = 0x13;

/// OpenPGP Signature Issuer subpacket type (`ISSUER_SUBPACKET`).
pub const ISSUER_SUBPACKET: u8 = 0x10;

/// OpenPGP / libgcrypt public-key algorithm identifier for RSA (`GCRY_PK_RSA`).
pub const PK_ALGO_RSA: u8 = 1;
/// OpenPGP / libgcrypt public-key algorithm identifier for DSA (`GCRY_PK_DSA`).
pub const PK_ALGO_DSA: u8 = 17;

/// MPI buffer byte length for a 256-bit integer (2-byte bit-length header + 32 bytes).
pub const MPI_256_BUF_SIZE: usize = 2 + 256 / 8;
/// MPI buffer byte length for a 3072-bit integer (2-byte bit-length header + 384 bytes).
pub const MPI_3072_BUF_SIZE: usize = 2 + 3072 / 8;
/// MPI buffer byte length for a 4096-bit integer (2-byte bit-length header + 512 bytes).
pub const MPI_4096_BUF_SIZE: usize = 2 + 4096 / 8;

/// Base URL template used by VLC to fetch VideoLAN PGP signing keys.
pub const VIDEOLAN_KEY_URL_PREFIX: &str = "https://download.videolan.org/pub/keys/";

/// OpenPGP packet types recognized by VLC update verification.
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PacketType {
    Signature = SIGNATURE_PACKET,
    PublicKey = PUBLIC_KEY_PACKET,
    UserId = USER_ID_PACKET,
}

impl TryFrom<u8> for PacketType {
    type Error = VlcError;

    fn try_from(value: u8) -> VlcResult<Self> {
        match value {
            SIGNATURE_PACKET => Ok(Self::Signature),
            PUBLIC_KEY_PACKET => Ok(Self::PublicKey),
            USER_ID_PACKET => Ok(Self::UserId),
            other => Err(VlcError::Unsupported(format!(
                "unsupported OpenPGP packet type: 0x{other:02x}"
            ))),
        }
    }
}

/// OpenPGP signature types recognized by VLC update verification.
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SignatureType {
    Binary = BINARY_SIGNATURE,
    Text = TEXT_SIGNATURE,
    GenericKey = GENERIC_KEY_SIGNATURE,
    PersonaKey = PERSONA_KEY_SIGNATURE,
    CasualKey = CASUAL_KEY_SIGNATURE,
    PositiveKey = POSITIVE_KEY_SIGNATURE,
}

impl SignatureType {
    /// Returns `true` if this signature certifies a public key and User ID (`0x10..=0x13`).
    pub const fn is_key_signature(self) -> bool {
        matches!(
            self,
            Self::GenericKey | Self::PersonaKey | Self::CasualKey | Self::PositiveKey
        )
    }
}

impl TryFrom<u8> for SignatureType {
    type Error = VlcError;

    fn try_from(value: u8) -> VlcResult<Self> {
        match value {
            BINARY_SIGNATURE => Ok(Self::Binary),
            TEXT_SIGNATURE => Ok(Self::Text),
            GENERIC_KEY_SIGNATURE => Ok(Self::GenericKey),
            PERSONA_KEY_SIGNATURE => Ok(Self::PersonaKey),
            CASUAL_KEY_SIGNATURE => Ok(Self::CasualKey),
            POSITIVE_KEY_SIGNATURE => Ok(Self::PositiveKey),
            other => Err(VlcError::Unsupported(format!(
                "unsupported OpenPGP signature type: 0x{other:02x}"
            ))),
        }
    }
}

/// OpenPGP signature subpacket types recognized by VLC update verification.
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SignatureSubpacketType {
    Issuer = ISSUER_SUBPACKET,
}

impl TryFrom<u8> for SignatureSubpacketType {
    type Error = VlcError;

    fn try_from(value: u8) -> VlcResult<Self> {
        match value {
            ISSUER_SUBPACKET => Ok(Self::Issuer),
            other => Err(VlcError::Unsupported(format!(
                "unsupported OpenPGP signature subpacket type: 0x{other:02x}"
            ))),
        }
    }
}

/// DSA public-key Multi-Precision Integers (`p`, `q`, `g`, `y`), each prefixed by its 2-byte header.
#[derive(Clone, Eq, PartialEq)]
pub struct DsaPublicKeyMpis {
    pub p: [u8; MPI_3072_BUF_SIZE],
    pub q: [u8; MPI_256_BUF_SIZE],
    pub g: [u8; MPI_3072_BUF_SIZE],
    pub y: [u8; MPI_3072_BUF_SIZE],
}

impl Default for DsaPublicKeyMpis {
    fn default() -> Self {
        Self {
            p: [0u8; MPI_3072_BUF_SIZE],
            q: [0u8; MPI_256_BUF_SIZE],
            g: [0u8; MPI_3072_BUF_SIZE],
            y: [0u8; MPI_3072_BUF_SIZE],
        }
    }
}

impl fmt::Debug for DsaPublicKeyMpis {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DsaPublicKeyMpis")
            .field("p_bits", &u16::from_be_bytes([self.p[0], self.p[1]]))
            .field("q_bits", &u16::from_be_bytes([self.q[0], self.q[1]]))
            .field("g_bits", &u16::from_be_bytes([self.g[0], self.g[1]]))
            .field("y_bits", &u16::from_be_bytes([self.y[0], self.y[1]]))
            .finish()
    }
}

/// RSA public-key Multi-Precision Integers (`n`, `e`), each prefixed by its 2-byte header.
#[derive(Clone, Eq, PartialEq)]
pub struct RsaPublicKeyMpis {
    pub n: [u8; MPI_4096_BUF_SIZE],
    pub e: [u8; MPI_4096_BUF_SIZE],
}

impl Default for RsaPublicKeyMpis {
    fn default() -> Self {
        Self {
            n: [0u8; MPI_4096_BUF_SIZE],
            e: [0u8; MPI_4096_BUF_SIZE],
        }
    }
}

impl fmt::Debug for RsaPublicKeyMpis {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RsaPublicKeyMpis")
            .field("n_bits", &u16::from_be_bytes([self.n[0], self.n[1]]))
            .field("e_bits", &u16::from_be_bytes([self.e[0], self.e[1]]))
            .finish()
    }
}

/// Algorithm-specific public-key MPI payload replacing the C `union` inside `public_key_packet_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PublicKeySig {
    Dsa(DsaPublicKeyMpis),
    Rsa(RsaPublicKeyMpis),
}

impl Default for PublicKeySig {
    fn default() -> Self {
        Self::Rsa(RsaPublicKeyMpis::default())
    }
}

/// OpenPGP Public-Key Packet (`struct public_key_packet_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct public_key_packet_t {
    /// OpenPGP key packet version (VLC uses version 4).
    pub version: u8,
    /// Key creation timestamp (4-byte big-endian Unix epoch seconds).
    pub timestamp: [u8; 4],
    /// Public-key algorithm ID (`PK_ALGO_DSA` or `PK_ALGO_RSA`).
    pub algo: u8,
    /// Algorithm-specific public-key MPIs.
    pub sig: PublicKeySig,
}

/// Idiomatic PascalCase alias for [`public_key_packet_t`].
pub type PublicKeyPacket = public_key_packet_t;

impl Default for public_key_packet_t {
    fn default() -> Self {
        Self {
            version: 4,
            timestamp: [0u8; 4],
            algo: PK_ALGO_RSA,
            sig: PublicKeySig::default(),
        }
    }
}

impl public_key_packet_t {
    /// Returns the big-endian key creation timestamp as seconds since the Unix epoch.
    pub const fn creation_timestamp(&self) -> u32 {
        u32::from_be_bytes(self.timestamp)
    }
}

/// Version 4 signature packet subpacket sections (`specific.v4` in `signature_packet_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SignatureV4Specific {
    pub hashed_data_len: [u8; 2],
    pub hashed_data: Vec<u8>,
    pub unhashed_data_len: [u8; 2],
    pub unhashed_data: Vec<u8>,
}

impl SignatureV4Specific {
    /// Returns the big-endian byte length of the hashed subpacket data.
    pub const fn hashed_len(&self) -> usize {
        u16::from_be_bytes(self.hashed_data_len) as usize
    }

    /// Returns the big-endian byte length of the unhashed subpacket data.
    pub const fn unhashed_len(&self) -> usize {
        u16::from_be_bytes(self.unhashed_data_len) as usize
    }
}

/// Version 3 signature packet fixed metadata (`specific.v3` in `signature_packet_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SignatureV3Specific {
    /// Must be 5 in RFC 4880 v3 signatures.
    pub hashed_data_len: u8,
    /// 4-byte big-endian creation time.
    pub timestamp: [u8; 4],
}

impl Default for SignatureV3Specific {
    fn default() -> Self {
        Self {
            hashed_data_len: 5,
            timestamp: [0u8; 4],
        }
    }
}

impl SignatureV3Specific {
    /// Returns the big-endian signature creation timestamp.
    pub const fn creation_timestamp(&self) -> u32 {
        u32::from_be_bytes(self.timestamp)
    }
}

/// Version-specific signature data replacing the C `specific` union in `signature_packet_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SignatureSpecific {
    V3(SignatureV3Specific),
    V4(SignatureV4Specific),
}

impl Default for SignatureSpecific {
    fn default() -> Self {
        Self::V4(SignatureV4Specific::default())
    }
}

/// DSA signature MPIs (`r`, `s`), each prefixed by its 2-byte bit-length header.
#[derive(Clone, Eq, PartialEq)]
pub struct DsaSignatureMpis {
    pub r: [u8; MPI_256_BUF_SIZE],
    pub s: [u8; MPI_256_BUF_SIZE],
}

impl Default for DsaSignatureMpis {
    fn default() -> Self {
        Self {
            r: [0u8; MPI_256_BUF_SIZE],
            s: [0u8; MPI_256_BUF_SIZE],
        }
    }
}

impl fmt::Debug for DsaSignatureMpis {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DsaSignatureMpis")
            .field("r_bits", &u16::from_be_bytes([self.r[0], self.r[1]]))
            .field("s_bits", &u16::from_be_bytes([self.s[0], self.s[1]]))
            .finish()
    }
}

/// RSA signature MPI (`s`), prefixed by its 2-byte bit-length header.
#[derive(Clone, Eq, PartialEq)]
pub struct RsaSignatureMpis {
    pub s: [u8; MPI_4096_BUF_SIZE],
}

impl Default for RsaSignatureMpis {
    fn default() -> Self {
        Self {
            s: [0u8; MPI_4096_BUF_SIZE],
        }
    }
}

impl fmt::Debug for RsaSignatureMpis {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RsaSignatureMpis")
            .field("s_bits", &u16::from_be_bytes([self.s[0], self.s[1]]))
            .finish()
    }
}

/// Algorithm-specific signature MPIs replacing the C `algo_specific` union in `signature_packet_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SignatureAlgoSpecific {
    Dsa(DsaSignatureMpis),
    Rsa(RsaSignatureMpis),
}

impl Default for SignatureAlgoSpecific {
    fn default() -> Self {
        Self::Rsa(RsaSignatureMpis::default())
    }
}

/// OpenPGP Signature Packet (`struct signature_packet_t`), used for public key and file signatures.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct signature_packet_t {
    /// Signature packet version (3 or 4).
    pub version: u8,
    /// Signature type (`type` in C: `BINARY_SIGNATURE`, `TEXT_SIGNATURE`, etc.).
    pub sig_type: u8,
    /// Public-key algorithm ID (`PK_ALGO_DSA` or `PK_ALGO_RSA`).
    pub public_key_algo: u8,
    /// Hash digest algorithm ID.
    pub digest_algo: u8,
    /// Left 16 bits of the signed hash value.
    pub hash_verification: [u8; 2],
    /// 64-bit key ID of the signature issuer.
    pub issuer_longid: [u8; 8],
    /// Version-specific hashed/unhashed data or v3 timestamp.
    pub specific: SignatureSpecific,
    /// Consecutive signature MPIs (`r`/`s` for DSA, `s` for RSA).
    pub algo_specific: SignatureAlgoSpecific,
}

/// Idiomatic PascalCase alias for [`signature_packet_t`].
pub type SignaturePacket = signature_packet_t;

impl Default for signature_packet_t {
    fn default() -> Self {
        Self {
            version: 4,
            sig_type: BINARY_SIGNATURE,
            public_key_algo: PK_ALGO_RSA,
            digest_algo: 0,
            hash_verification: [0u8; 2],
            issuer_longid: [0u8; 8],
            specific: SignatureSpecific::default(),
            algo_specific: SignatureAlgoSpecific::default(),
        }
    }
}

impl signature_packet_t {
    /// Formats the 8-byte issuer long key ID as uppercase hexadecimal.
    pub fn issuer_hex(&self) -> String {
        format_longid_hex(&self.issuer_longid)
    }

    /// Builds the RFC 4880 signature hash trailer appended after the signed message/key bytes.
    pub fn hash_trailer(&self) -> VlcResult<Vec<u8>> {
        match &self.specific {
            SignatureSpecific::V3(v3) => {
                if self.version != 3 {
                    return Err(VlcError::InvalidArg(
                        "signature version does not match V3 specific payload".into(),
                    ));
                }
                let mut out = Vec::with_capacity(5);
                out.push(self.sig_type);
                out.extend_from_slice(&v3.timestamp);
                Ok(out)
            }
            SignatureSpecific::V4(v4) => {
                if self.version != 4 {
                    return Err(VlcError::InvalidArg(
                        "signature version does not match V4 specific payload".into(),
                    ));
                }
                let hashed_len = v4.hashed_data.len();
                let header_len: u32 = 6u32
                    .checked_add(u32::try_from(hashed_len).map_err(|_| {
                        VlcError::InvalidArg("v4 hashed subpacket data exceeds u32".into())
                    })?)
                    .ok_or_else(|| {
                        VlcError::InvalidArg("v4 signature hash trailer overflow".into())
                    })?;
                let mut out = Vec::with_capacity(6 + hashed_len + 6);
                out.push(0x04);
                out.push(self.sig_type);
                out.push(self.public_key_algo);
                out.push(self.digest_algo);
                out.extend_from_slice(&u16::try_from(hashed_len).map_err(|_| {
                    VlcError::InvalidArg("v4 hashed subpacket data exceeds u16".into())
                })?.to_be_bytes());
                out.extend_from_slice(&v4.hashed_data);
                out.push(0x04);
                out.push(0xff);
                out.extend_from_slice(&header_len.to_be_bytes());
                Ok(out)
            }
        }
    }
}

/// Complete OpenPGP Public Key with User ID and self/issuer signature (`struct public_key_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct public_key_t {
    /// 64-bit OpenPGP long key ID.
    pub longid: [u8; 8],
    /// User ID string (`psz_username` in C).
    pub psz_username: Option<String>,
    /// Public key packet.
    pub key: public_key_packet_t,
    /// Signature packet issued by the signing key.
    pub sig: signature_packet_t,
}

/// Idiomatic PascalCase alias for [`public_key_t`].
pub type PublicKey = public_key_t;

impl public_key_t {
    /// Formats [`Self::longid`] as 16 uppercase hex digits.
    pub fn longid_hex(&self) -> String {
        format_longid_hex(&self.longid)
    }

    /// Returns the VideoLAN HTTPS download URL for this key's `.asc` file.
    pub fn key_download_url(&self) -> String {
        key_url_for_longid(&self.longid)
    }
}

/// Describes an update VLC release number (`struct update_release_t` from `vlc_update.h`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct update_release_t {
    /// Version major (`i_major`).
    pub i_major: i32,
    /// Version minor (`i_minor`).
    pub i_minor: i32,
    /// Version revision (`i_revision`).
    pub i_revision: i32,
    /// Version extra (`i_extra`).
    pub i_extra: i32,
    /// Download URL (`psz_url`).
    pub psz_url: Option<String>,
    /// Release description (`psz_desc`).
    pub psz_desc: Option<String>,
}

/// Idiomatic PascalCase alias for [`update_release_t`].
pub type UpdateRelease = update_release_t;

impl update_release_t {
    /// Resets the release metadata to its empty state (`EmptyRelease`).
    pub fn empty(&mut self) {
        self.i_major = 0;
        self.i_minor = 0;
        self.i_revision = 0;
        self.i_extra = 0;
        self.psz_url = None;
        self.psz_desc = None;
    }

    /// Returns `true` if this release is strictly newer than the supplied `(major, minor, revision, extra)` tuple.
    pub const fn is_newer_than(&self, major: i32, minor: i32, revision: i32, extra: i32) -> bool {
        if self.i_major != major {
            return self.i_major > major;
        }
        if self.i_minor != minor {
            return self.i_minor > minor;
        }
        if self.i_revision != revision {
            return self.i_revision > revision;
        }
        self.i_extra > extra
    }
}

/// Non-blocking binary download worker state (`update_download_thread_t`).
pub struct update_download_thread_t {
    /// Background download worker handle (`thread`).
    pub thread: Option<JoinHandle<()>>,
    /// Atomic cancellation flag (`aborted`).
    pub aborted: AtomicBool,
    /// Destination directory path (`psz_destdir`).
    pub psz_destdir: Option<String>,
}

/// Idiomatic PascalCase alias for [`update_download_thread_t`].
pub type UpdateDownloadThread = update_download_thread_t;

impl Default for update_download_thread_t {
    fn default() -> Self {
        Self::new(None)
    }
}

impl fmt::Debug for update_download_thread_t {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("update_download_thread_t")
            .field("has_thread", &self.thread.is_some())
            .field("aborted", &self.aborted.load(Ordering::Relaxed))
            .field("psz_destdir", &self.psz_destdir)
            .finish()
    }
}

impl update_download_thread_t {
    /// Creates a download thread record with `aborted = false`.
    pub fn new(psz_destdir: Option<String>) -> Self {
        Self {
            thread: None,
            aborted: AtomicBool::new(false),
            psz_destdir,
        }
    }

    /// Signals the download worker to abort (`atomic_store(&aborted, true)`).
    pub fn abort(&self) {
        self.aborted.store(true, Ordering::Release);
    }

    /// Returns whether the download has been aborted.
    pub fn is_aborted(&self) -> bool {
        self.aborted.load(Ordering::Acquire)
    }

    /// Joins the download worker thread if one is attached.
    pub fn join(&mut self) -> VlcResult<()> {
        if let Some(handle) = self.thread.take() {
            handle
                .join()
                .map_err(|_| VlcError::Generic("update download thread panicked".into()))?;
        }
        Ok(())
    }
}

/// Safe Rust equivalent of `void (*pf_callback)(void *p_data, bool)`.
pub type UpdateCheckCallback = Box<dyn FnMut(bool) + Send + 'static>;

/// Non-blocking update availability verification worker (`update_check_thread_t`).
pub struct update_check_thread_t {
    /// Background check worker handle (`thread`).
    pub thread: Option<JoinHandle<()>>,
    /// Completion callback (`pf_callback` + captured `p_data`).
    pub pf_callback: Option<UpdateCheckCallback>,
}

/// Idiomatic PascalCase alias for [`update_check_thread_t`].
pub type UpdateCheckThread = update_check_thread_t;

impl Default for update_check_thread_t {
    fn default() -> Self {
        Self::new(None)
    }
}

impl fmt::Debug for update_check_thread_t {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("update_check_thread_t")
            .field("has_thread", &self.thread.is_some())
            .field("has_callback", &self.pf_callback.is_some())
            .finish()
    }
}

impl update_check_thread_t {
    /// Creates an update check worker record.
    pub fn new(pf_callback: Option<UpdateCheckCallback>) -> Self {
        Self {
            thread: None,
            pf_callback,
        }
    }

    /// Invokes the completion callback if registered.
    pub fn notify(&mut self, upgrade_available: bool) {
        if let Some(cb) = self.pf_callback.as_mut() {
            cb(upgrade_available);
        }
    }

    /// Joins the check worker thread if one is attached.
    pub fn join(&mut self) -> VlcResult<()> {
        if let Some(handle) = self.thread.take() {
            handle
                .join()
                .map_err(|_| VlcError::Generic("update check thread panicked".into()))?;
        }
        Ok(())
    }
}

/// Mutex-guarded inner state of [`update_t`].
#[derive(Debug, Default)]
pub struct UpdateState {
    pub release: update_release_t,
    pub p_pkey: Option<public_key_t>,
    pub p_download: Option<update_download_thread_t>,
    pub p_check: Option<update_check_thread_t>,
}

/// The update object (`struct update_t`). Stores and caches all information relative to updates.
#[derive(Debug, Default)]
pub struct update_t {
    pub lock: Mutex<UpdateState>,
}

/// Idiomatic PascalCase alias for [`update_t`].
pub type Update = update_t;

impl update_t {
    /// Creates a new initialized update object (`update_New`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a cloned snapshot of the cached release info (`update_GetRelease`).
    pub fn get_release(&self) -> VlcResult<update_release_t> {
        let guard = self
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("update mutex poisoned".into()))?;
        Ok(guard.release.clone())
    }

    /// Replaces the cached release info under the lock.
    pub fn set_release(&self, release: update_release_t) -> VlcResult<()> {
        let mut guard = self
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("update mutex poisoned".into()))?;
        guard.release = release;
        Ok(())
    }

    /// Clears the cached release info under the lock (`EmptyRelease`).
    pub fn empty_release(&self) -> VlcResult<()> {
        let mut guard = self
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("update mutex poisoned".into()))?;
        guard.release.empty();
        Ok(())
    }

    /// Checks whether the cached release is newer than the given version (`update_NeedUpgrade`).
    pub fn need_upgrade(&self, major: i32, minor: i32, revision: i32, extra: i32) -> VlcResult<bool> {
        let guard = self
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("update mutex poisoned".into()))?;
        Ok(guard.release.is_newer_than(major, minor, revision, extra))
    }

    /// Stores the parsed OpenPGP public key used for signature verification.
    pub fn set_public_key(&self, key: Option<public_key_t>) -> VlcResult<()> {
        let mut guard = self
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("update mutex poisoned".into()))?;
        guard.p_pkey = key;
        Ok(())
    }

    /// Signals any active download thread to abort and joins active worker threads (`update_Delete` cleanup).
    pub fn shutdown(&self) -> VlcResult<()> {
        let (mut check, mut download) = {
            let mut guard = self
                .lock
                .lock()
                .map_err(|_| VlcError::Generic("update mutex poisoned".into()))?;
            (guard.p_check.take(), guard.p_download.take())
        };
        if let Some(ref mut c) = check {
            c.join()?;
        }
        if let Some(ref mut d) = download {
            d.abort();
            d.join()?;
        }
        Ok(())
    }
}

/// Abstract backend trait matching the private PGP & network operations declared in `src/misc/update.h`.
pub trait UpdatePgpBackend {
    /// Download a public key from the VideoLAN server and parse it (`download_key`).
    fn download_key(
        &self,
        longid: &[u8; 8],
        signature_issuer: Option<&[u8; 8]>,
    ) -> VlcResult<public_key_t>;

    /// Parse OpenPGP public key data (`parse_public_key`).
    fn parse_public_key(
        &self,
        key_data: &[u8],
        sig_issuer: Option<&[u8; 8]>,
    ) -> VlcResult<public_key_t> {
        parse_public_key(key_data, sig_issuer)
    }

    /// Verify an OpenPGP signature over a digest (`verify_signature`).
    fn verify_signature(
        &self,
        sign: &signature_packet_t,
        key: &public_key_packet_t,
        hash: &[u8],
    ) -> VlcResult<()>;

    /// Download the detached `.asc` signature associated with an artifact URL (`download_signature`).
    fn download_signature(&self, url: &str) -> VlcResult<signature_packet_t>;

    /// Compute the OpenPGP digest of a text document (`hash_from_text`).
    fn hash_from_text(&self, text: &str, sig: &signature_packet_t) -> VlcResult<Vec<u8>>;

    /// Compute the OpenPGP digest of a binary file (`hash_from_file`).
    fn hash_from_file(&self, file_path: &str, sig: &signature_packet_t) -> VlcResult<Vec<u8>>;

    /// Compute the OpenPGP digest over a public key + User ID binding (`hash_from_public_key`).
    fn hash_from_public_key(&self, pkey: &public_key_t) -> VlcResult<Vec<u8>>;
}

/// Formats an 8-byte OpenPGP long key ID as 16 uppercase hexadecimal characters.
pub fn format_longid_hex(longid: &[u8; 8]) -> String {
    let mut s = String::with_capacity(16);
    for byte in longid {
        use fmt::Write as _;
        let _ = write!(&mut s, "{byte:02X}");
    }
    s
}

/// Constructs the VideoLAN HTTPS key URL for a given 8-byte long key ID (`download_key`).
pub fn key_url_for_longid(longid: &[u8; 8]) -> String {
    format!("{VIDEOLAN_KEY_URL_PREFIX}{}.asc", format_longid_hex(longid))
}

/// Constructs the detached signature URL by appending `.asc` (`download_signature`).
pub fn signature_url_for_artifact(url: &str) -> String {
    format!("{url}.asc")
}

/// Decodes a 1-, 2-, or 4-byte big-endian OpenPGP scalar number (`scalar_number`).
pub fn scalar_number(bytes: &[u8]) -> VlcResult<u32> {
    match bytes.len() {
        1 => Ok(bytes[0] as u32),
        2 => Ok(u16::from_be_bytes([bytes[0], bytes[1]]) as u32),
        4 => Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])),
        n => Err(VlcError::InvalidArg(format!(
            "invalid OpenPGP scalar length: {n} (expected 1, 2, or 4)"
        ))),
    }
}

/// Returns the number of payload bytes in an OpenPGP MPI (excluding its 2-byte bit-count header).
pub fn mpi_byte_len(mpi: &[u8]) -> VlcResult<usize> {
    if mpi.len() < 2 {
        return Err(VlcError::InvalidArg("MPI buffer shorter than 2 bytes".into()));
    }
    let bit_count = u16::from_be_bytes([mpi[0], mpi[1]]) as usize;
    Ok(bit_count.div_ceil(8))
}

/// Copies a single OpenPGP MPI (2-byte header + payload) into `dst`, returning total bytes consumed.
pub fn read_mpi_into(dst: &mut [u8], buf: &[u8], max_bits: usize) -> VlcResult<usize> {
    if buf.len() < 2 {
        return Err(VlcError::InvalidArg("truncated MPI header".into()));
    }
    let payload_len = mpi_byte_len(buf)?;
    if payload_len * 8 > max_bits {
        return Err(VlcError::InvalidArg(format!(
            "MPI bit size {} exceeds limit {max_bits}",
            payload_len * 8
        )));
    }
    let total_len = 2 + payload_len;
    if buf.len() < total_len || dst.len() < total_len {
        return Err(VlcError::InvalidArg("truncated MPI payload or undersized destination".into()));
    }
    dst.fill(0);
    dst[..total_len].copy_from_slice(&buf[..total_len]);
    Ok(total_len)
}

/// Parses a version 4 OpenPGP public-key packet body (`parse_public_key_packet`).
pub fn parse_public_key_packet(buf: &[u8]) -> VlcResult<public_key_packet_t> {
    if buf.len() < 6 {
        return Err(VlcError::InvalidArg("public key packet too short".into()));
    }
    let version = buf[0];
    if version != 4 {
        return Err(VlcError::Unsupported(format!(
            "unsupported OpenPGP public key version: {version}"
        )));
    }
    let timestamp = [buf[1], buf[2], buf[3], buf[4]];
    let algo = buf[5];
    let mut offset = 6usize;

    let sig = match algo {
        PK_ALGO_DSA => {
            let mut dsa = DsaPublicKeyMpis::default();
            offset += read_mpi_into(&mut dsa.p, &buf[offset..], 3072)?;
            offset += read_mpi_into(&mut dsa.q, &buf[offset..], 256)?;
            offset += read_mpi_into(&mut dsa.g, &buf[offset..], 3072)?;
            offset += read_mpi_into(&mut dsa.y, &buf[offset..], 3072)?;
            PublicKeySig::Dsa(dsa)
        }
        PK_ALGO_RSA => {
            let mut rsa = RsaPublicKeyMpis::default();
            offset += read_mpi_into(&mut rsa.n, &buf[offset..], 4096)?;
            offset += read_mpi_into(&mut rsa.e, &buf[offset..], 4096)?;
            PublicKeySig::Rsa(rsa)
        }
        other => {
            return Err(VlcError::Unsupported(format!(
                "unsupported OpenPGP public-key algorithm: {other}"
            )));
        }
    };

    if offset != buf.len() {
        return Err(VlcError::InvalidArg(
            "trailing bytes in OpenPGP public key packet".into(),
        ));
    }

    Ok(public_key_packet_t {
        version,
        timestamp,
        algo,
        sig,
    })
}

fn parse_v4_issuer_subpacket(unhashed: &[u8]) -> VlcResult<[u8; 8]> {
    let mut pos = 0usize;
    while pos < unhashed.len() {
        let first = unhashed[pos];
        let subpacket_len = if first < 192 {
            pos += 1;
            first as usize
        } else if first < 255 {
            if pos + 2 > unhashed.len() {
                return Err(VlcError::InvalidArg("truncated 2-byte subpacket length".into()));
            }
            let len = (((first as usize) - 192) << 8) + (unhashed[pos + 1] as usize) + 192;
            pos += 2;
            len
        } else {
            if pos + 5 > unhashed.len() {
                return Err(VlcError::InvalidArg("truncated 5-byte subpacket length".into()));
            }
            let len = u32::from_be_bytes([
                unhashed[pos + 1],
                unhashed[pos + 2],
                unhashed[pos + 3],
                unhashed[pos + 4],
            ]) as usize;
            pos += 5;
            len
        };

        if subpacket_len == 0 || subpacket_len > unhashed.len() - pos {
            return Err(VlcError::InvalidArg("invalid OpenPGP subpacket length".into()));
        }

        if unhashed[pos] == ISSUER_SUBPACKET {
            if subpacket_len < 9 {
                return Err(VlcError::InvalidArg("truncated issuer subpacket".into()));
            }
            let mut issuer = [0u8; 8];
            issuer.copy_from_slice(&unhashed[pos + 1..pos + 9]);
            return Ok(issuer);
        }
        pos += subpacket_len;
    }

    Err(VlcError::NotFound(
        "OpenPGP issuer subpacket not found in v4 signature".into(),
    ))
}

/// Parses an OpenPGP v3 or v4 signature packet body (`parse_signature_packet`).
pub fn parse_signature_packet(buf: &[u8]) -> VlcResult<signature_packet_t> {
    if buf.is_empty() {
        return Err(VlcError::InvalidArg("empty signature packet".into()));
    }

    let version = buf[0];
    let (sig_type, public_key_algo, digest_algo, hash_verification, issuer_longid, specific, mut offset) =
        match version {
            3 => {
                if buf.len() < 19 {
                    return Err(VlcError::InvalidArg("v3 signature packet too short".into()));
                }
                let hashed_data_len = buf[1];
                if hashed_data_len != 5 {
                    return Err(VlcError::InvalidArg(
                        "v3 signature hashed_data_len must be 5".into(),
                    ));
                }
                let sig_type = buf[2];
                let timestamp = [buf[3], buf[4], buf[5], buf[6]];
                let mut issuer = [0u8; 8];
                issuer.copy_from_slice(&buf[7..15]);
                let pk_algo = buf[15];
                let digest_algo = buf[16];
                let hash_ver = [buf[17], buf[18]];
                (
                    sig_type,
                    pk_algo,
                    digest_algo,
                    hash_ver,
                    issuer,
                    SignatureSpecific::V3(SignatureV3Specific {
                        hashed_data_len,
                        timestamp,
                    }),
                    19usize,
                )
            }
            4 => {
                if buf.len() < 10 {
                    return Err(VlcError::InvalidArg("v4 signature packet too short".into()));
                }
                let sig_type = buf[1];
                let pk_algo = buf[2];
                if pk_algo != PK_ALGO_DSA && pk_algo != PK_ALGO_RSA {
                    return Err(VlcError::Unsupported(format!(
                        "unsupported signature public-key algorithm: {pk_algo}"
                    )));
                }
                let digest_algo = buf[3];
                let hashed_data_len = [buf[4], buf[5]];
                let hashed_len = u16::from_be_bytes(hashed_data_len) as usize;
                let mut pos = 6usize;
                if hashed_len + 4 > buf.len() - pos {
                    return Err(VlcError::InvalidArg("truncated v4 hashed subpackets".into()));
                }
                let hashed_data = buf[pos..pos + hashed_len].to_vec();
                pos += hashed_len;

                let unhashed_data_len = [buf[pos], buf[pos + 1]];
                let unhashed_len = u16::from_be_bytes(unhashed_data_len) as usize;
                pos += 2;
                if unhashed_len + 2 > buf.len() - pos {
                    return Err(VlcError::InvalidArg("truncated v4 unhashed subpackets".into()));
                }
                let unhashed_data = buf[pos..pos + unhashed_len].to_vec();
                pos += unhashed_len;

                let hash_ver = [buf[pos], buf[pos + 1]];
                pos += 2;

                let issuer = parse_v4_issuer_subpacket(&unhashed_data)?;
                (
                    sig_type,
                    pk_algo,
                    digest_algo,
                    hash_ver,
                    issuer,
                    SignatureSpecific::V4(SignatureV4Specific {
                        hashed_data_len,
                        hashed_data,
                        unhashed_data_len,
                        unhashed_data,
                    }),
                    pos,
                )
            }
            other => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported OpenPGP signature version: {other}"
                )));
            }
        };

    let _ = SignatureType::try_from(sig_type)?;

    let algo_specific = match public_key_algo {
        PK_ALGO_DSA => {
            let mut dsa = DsaSignatureMpis::default();
            offset += read_mpi_into(&mut dsa.r, &buf[offset..], 256)?;
            offset += read_mpi_into(&mut dsa.s, &buf[offset..], 256)?;
            SignatureAlgoSpecific::Dsa(dsa)
        }
        PK_ALGO_RSA => {
            let mut rsa = RsaSignatureMpis::default();
            offset += read_mpi_into(&mut rsa.s, &buf[offset..], 4096)?;
            SignatureAlgoSpecific::Rsa(rsa)
        }
        other => {
            return Err(VlcError::Unsupported(format!(
                "unsupported signature public-key algorithm: {other}"
            )));
        }
    };

    if offset != buf.len() {
        return Err(VlcError::InvalidArg(
            "trailing bytes in OpenPGP signature packet".into(),
        ));
    }

    Ok(signature_packet_t {
        version,
        sig_type,
        public_key_algo,
        digest_algo,
        hash_verification,
        issuer_longid,
        specific,
        algo_specific,
    })
}

/// Computes the RFC 4880 24-bit CRC used in ASCII-armored OpenPGP blocks (`crc_octets`).
pub fn crc24_octets(octets: &[u8]) -> u32 {
    const CRC24_INIT: u32 = 0x00B7_04CE;
    const CRC24_POLY: u32 = 0x0186_4CFB;

    let mut crc = CRC24_INIT;
    for &byte in octets {
        crc ^= (byte as u32) << 16;
        for _ in 0..8 {
            crc <<= 1;
            if (crc & 0x0100_0000) != 0 {
                crc ^= CRC24_POLY;
            }
        }
    }
    crc & 0x00FF_FFFF
}

fn decode_b64_char(b: u8) -> Option<u8> {
    match b {
        b'A'..=b'Z' => Some(b - b'A'),
        b'a'..=b'z' => Some(b - b'a' + 26),
        b'0'..=b'9' => Some(b - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

fn decode_b64_str(input: &[u8]) -> VlcResult<Vec<u8>> {
    let mut clean = Vec::with_capacity(input.len());
    for &b in input {
        if !b.is_ascii_whitespace() {
            clean.push(b);
        }
    }
    if clean.len() % 4 != 0 {
        return Err(VlcError::InvalidArg("invalid base64 length".into()));
    }
    let mut out = Vec::with_capacity((clean.len() / 4) * 3);
    for chunk in clean.chunks_exact(4) {
        let a = decode_b64_char(chunk[0])
            .ok_or_else(|| VlcError::InvalidArg("invalid base64 character".into()))?;
        let b = decode_b64_char(chunk[1])
            .ok_or_else(|| VlcError::InvalidArg("invalid base64 character".into()))?;
        let c = if chunk[2] == b'=' {
            None
        } else {
            Some(
                decode_b64_char(chunk[2])
                    .ok_or_else(|| VlcError::InvalidArg("invalid base64 character".into()))?,
            )
        };
        let d = if chunk[3] == b'=' {
            None
        } else {
            Some(
                decode_b64_char(chunk[3])
                    .ok_or_else(|| VlcError::InvalidArg("invalid base64 character".into()))?,
            )
        };
        out.push((a << 2) | (b >> 4));
        if let Some(c_val) = c {
            out.push((b << 4) | (c_val >> 2));
            if let Some(d_val) = d {
                out.push((c_val << 6) | d_val);
            }
        } else if d.is_some() {
            return Err(VlcError::InvalidArg("malformed base64 padding".into()));
        }
    }
    Ok(out)
}

/// Decodes an ASCII-armored OpenPGP block and verifies its 24-bit CRC (`pgp_unarmor`).
pub fn pgp_unarmor(armored: &str) -> VlcResult<Vec<u8>> {
    let mut saw_begin = false;
    let mut in_body = false;
    let mut body_b64 = Vec::new();
    let mut crc_b64: Option<&[u8]> = None;

    for raw_line in armored.lines() {
        let line = raw_line.trim_end_matches('\r');
        if !saw_begin {
            if line.starts_with("-----BEGIN PGP") {
                saw_begin = true;
            }
            continue;
        }
        if !in_body {
            if line.is_empty() {
                in_body = true;
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix('=') {
            crc_b64 = Some(rest.as_bytes());
            break;
        }
        if line.starts_with("-----END PGP") {
            break;
        }
        body_b64.extend_from_slice(line.as_bytes());
    }

    let decoded = decode_b64_str(&body_b64)?;
    let crc_bytes_raw = crc_b64.ok_or_else(|| {
        VlcError::InvalidArg("missing CRC24 checksum line in armored OpenPGP data".into())
    })?;
    let crc_bytes = decode_b64_str(crc_bytes_raw)?;
    if crc_bytes.len() != 3 {
        return Err(VlcError::InvalidArg("invalid CRC24 length".into()));
    }
    let expected_crc =
        ((crc_bytes[0] as u32) << 16) | ((crc_bytes[1] as u32) << 8) | (crc_bytes[2] as u32);
    let actual_crc = crc24_octets(&decoded);
    if expected_crc != actual_crc {
        return Err(VlcError::InvalidArg(format!(
            "OpenPGP armor CRC24 mismatch: expected 0x{expected_crc:06x}, got 0x{actual_crc:06x}"
        )));
    }
    Ok(decoded)
}

/// Parses an OpenPGP public key (binary or ASCII-armored) into [`public_key_t`] (`parse_public_key`).
///
/// Extracts the public-key packet, the first User ID packet, and (when `sig_issuer` is provided)
/// the v4 signature packet issued by `sig_issuer`.
pub fn parse_public_key(
    key_data: &[u8],
    sig_issuer: Option<&[u8; 8]>,
) -> VlcResult<public_key_t> {
    if key_data.is_empty() {
        return Err(VlcError::InvalidArg("empty OpenPGP public key input".into()));
    }

    let owned_unarmored;
    let buf = if (key_data[0] & 0x80) == 0 {
        let text = std::str::from_utf8(key_data)
            .map_err(|_| VlcError::InvalidArg("non-UTF-8 armored OpenPGP public key".into()))?;
        owned_unarmored = pgp_unarmor(text)?;
        owned_unarmored.as_slice()
    } else {
        key_data
    };

    const PUBLIC_KEY_FOUND: u8 = 0x01;
    const USER_ID_FOUND: u8 = 0x02;
    const SIGNATURE_FOUND: u8 = 0x04;

    let mut status = 0u8;
    let mut out = public_key_t::default();
    let mut pos = 0usize;

    while pos < buf.len() {
        let tag = buf[pos];
        if (tag & 0x80) == 0 || (tag & 0x40) != 0 {
            return Err(VlcError::InvalidArg(
                "only OpenPGP old-format packets are supported".into(),
            ));
        }
        let pkt_type = (tag & 0x3c) >> 2;
        let header_len = ((tag & 0x03) + 1) as usize;
        pos += 1;

        if (header_len != 1 && header_len != 2 && header_len != 4) || header_len > buf.len() - pos {
            return Err(VlcError::InvalidArg(
                "invalid or truncated OpenPGP packet header length".into(),
            ));
        }
        let packet_len = scalar_number(&buf[pos..pos + header_len])? as usize;
        pos += header_len;
        if packet_len > buf.len() - pos {
            return Err(VlcError::InvalidArg("truncated OpenPGP packet payload".into()));
        }
        let payload = &buf[pos..pos + packet_len];
        pos += packet_len;

        match pkt_type {
            PUBLIC_KEY_PACKET => {
                status |= PUBLIC_KEY_FOUND;
                out.key = parse_public_key_packet(payload)?;
            }
            SIGNATURE_PACKET => {
                if (status & SIGNATURE_FOUND) != 0 || sig_issuer.is_none() {
                    continue;
                }
                if let Ok(sig) = parse_signature_packet(payload) {
                    if sig.version == 4 && sig_issuer == Some(&sig.issuer_longid) {
                        out.sig = sig;
                        status |= SIGNATURE_FOUND;
                    }
                }
            }
            USER_ID_PACKET => {
                if out.psz_username.is_none() {
                    status |= USER_ID_FOUND;
                    let uid = String::from_utf8(payload.to_vec()).map_err(|_| {
                        VlcError::InvalidArg("User ID packet is not valid UTF-8".into())
                    })?;
                    out.psz_username = Some(uid);
                }
            }
            _ => {}
        }
    }

    if (status & PUBLIC_KEY_FOUND) == 0 || (status & USER_ID_FOUND) == 0 {
        return Err(VlcError::InvalidArg(
            "OpenPGP key block missing public key or User ID packet".into(),
        ));
    }
    if sig_issuer.is_some() && (status & SIGNATURE_FOUND) == 0 {
        return Err(VlcError::NotFound(
            "matching v4 signature from requested issuer not found".into(),
        ));
    }

    Ok(out)
}

/// Builds the exact byte sequence hashed by `hash_from_public_key` for verifying key-UserID binding.
pub fn build_public_key_hash_payload(pkey: &public_key_t) -> VlcResult<Vec<u8>> {
    if pkey.sig.version != 4 {
        return Err(VlcError::Unsupported(
            "public key self/issuer signature must be v4".into(),
        ));
    }
    if pkey.sig.sig_type < GENERIC_KEY_SIGNATURE || pkey.sig.sig_type > POSITIVE_KEY_SIGNATURE {
        return Err(VlcError::InvalidArg(format!(
            "invalid public key signature type: 0x{:02x}",
            pkey.sig.sig_type
        )));
    }
    let username = pkey
        .psz_username
        .as_deref()
        .ok_or_else(|| VlcError::InvalidArg("public key missing User ID".into()))?;

    let mut key_body = Vec::new();
    key_body.push(pkey.key.version);
    key_body.extend_from_slice(&pkey.key.timestamp);
    key_body.push(pkey.key.algo);

    match (&pkey.key.algo, &pkey.key.sig) {
        (&PK_ALGO_DSA, PublicKeySig::Dsa(dsa)) => {
            for mpi in [&dsa.p[..], &dsa.q[..], &dsa.g[..], &dsa.y[..]] {
                let len = 2 + mpi_byte_len(mpi)?;
                key_body.extend_from_slice(&mpi[..len]);
            }
        }
        (&PK_ALGO_RSA, PublicKeySig::Rsa(rsa)) => {
            for mpi in [&rsa.n[..], &rsa.e[..]] {
                let len = 2 + mpi_byte_len(mpi)?;
                key_body.extend_from_slice(&mpi[..len]);
            }
        }
        _ => {
            return Err(VlcError::InvalidArg(
                "public key algorithm does not match MPI variant".into(),
            ));
        }
    }

    let key_size = u16::try_from(key_body.len())
        .map_err(|_| VlcError::InvalidArg("public key packet exceeds u16 length".into()))?;
    let uid_bytes = username.as_bytes();
    let uid_len = u32::try_from(uid_bytes.len())
        .map_err(|_| VlcError::InvalidArg("User ID exceeds u32 length".into()))?;
    let trailer = pkey.sig.hash_trailer()?;

    let mut out = Vec::with_capacity(3 + key_body.len() + 5 + uid_bytes.len() + trailer.len());
    out.push(0x99);
    out.extend_from_slice(&key_size.to_be_bytes());
    out.extend_from_slice(&key_body);
    out.push(0xb4);
    out.extend_from_slice(&uid_len.to_be_bytes());
    out.extend_from_slice(uid_bytes);
    out.extend_from_slice(&trailer);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_old_packet(pkt_type: u8, payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        if payload.len() <= 0xff {
            out.push(0x80 | (pkt_type << 2) | 0x00);
            out.push(payload.len() as u8);
        } else {
            out.push(0x80 | (pkt_type << 2) | 0x01);
            out.extend_from_slice(&(payload.len() as u16).to_be_bytes());
        }
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn constants_and_enum_conversions_match_upstream() {
        assert_eq!(PacketType::try_from(SIGNATURE_PACKET).unwrap(), PacketType::Signature);
        assert_eq!(PacketType::try_from(PUBLIC_KEY_PACKET).unwrap(), PacketType::PublicKey);
        assert_eq!(PacketType::try_from(USER_ID_PACKET).unwrap(), PacketType::UserId);
        assert!(PacketType::try_from(0xff).is_err());

        let sig_t = SignatureType::try_from(POSITIVE_KEY_SIGNATURE).unwrap();
        assert!(sig_t.is_key_signature());
        assert!(!SignatureType::Binary.is_key_signature());
        assert_eq!(
            SignatureSubpacketType::try_from(ISSUER_SUBPACKET).unwrap(),
            SignatureSubpacketType::Issuer
        );
        assert_eq!(MPI_256_BUF_SIZE, 34);
        assert_eq!(MPI_3072_BUF_SIZE, 386);
        assert_eq!(MPI_4096_BUF_SIZE, 514);
    }

    #[test]
    fn update_state_and_release_comparison_work() {
        let upd = update_t::new();
        upd.set_release(update_release_t {
            i_major: 3,
            i_minor: 0,
            i_revision: 21,
            i_extra: 1,
            psz_url: Some("https://get.videolan.org/vlc/3.0.21/vlc.exe".into()),
            psz_desc: Some("Security and bugfix update".into()),
        })
        .unwrap();

        assert!(upd.need_upgrade(3, 0, 20, 0).unwrap());
        assert!(upd.need_upgrade(3, 0, 21, 0).unwrap());
        assert!(!upd.need_upgrade(3, 0, 21, 1).unwrap());
        assert!(!upd.need_upgrade(4, 0, 0, 0).unwrap());

        upd.empty_release().unwrap();
        let rel = upd.get_release().unwrap();
        assert_eq!(rel.i_major, 0);
        assert!(rel.psz_url.is_none());
        upd.shutdown().unwrap();
    }

    #[test]
    fn parse_rsa_public_key_and_v4_signature_packets() {
        let issuer = [0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88];

        // Construct v4 RSA public-key packet: n = 16 bits (0x80, 0x01), e = 17 bits (0x01, 0x00, 0x01)
        let mut pk_payload = vec![4, 0x60, 0x00, 0x00, 0x01, PK_ALGO_RSA];
        pk_payload.extend_from_slice(&[0x00, 16, 0x80, 0x01]);
        pk_payload.extend_from_slice(&[0x00, 17, 0x01, 0x00, 0x01]);

        let uid_payload = b"VideoLAN Release Signing Key";

        // Construct v4 signature packet with issuer subpacket and RSA signature MPI
        let mut unhashed = vec![9, ISSUER_SUBPACKET];
        unhashed.extend_from_slice(&issuer);
        let mut sig_payload = vec![4, POSITIVE_KEY_SIGNATURE, PK_ALGO_RSA, 8];
        sig_payload.extend_from_slice(&0u16.to_be_bytes()); // hashed_data_len = 0
        sig_payload.extend_from_slice(&(unhashed.len() as u16).to_be_bytes());
        sig_payload.extend_from_slice(&unhashed);
        sig_payload.extend_from_slice(&[0xaa, 0xbb]); // hash_verification
        sig_payload.extend_from_slice(&[0x00, 16, 0xde, 0xad]); // RSA s MPI

        let mut stream = Vec::new();
        stream.extend_from_slice(&make_old_packet(PUBLIC_KEY_PACKET, &pk_payload));
        stream.extend_from_slice(&make_old_packet(USER_ID_PACKET, uid_payload));
        stream.extend_from_slice(&make_old_packet(SIGNATURE_PACKET, &sig_payload));

        let parsed = parse_public_key(&stream, Some(&issuer)).unwrap();
        assert_eq!(parsed.key.version, 4);
        assert_eq!(parsed.key.creation_timestamp(), 0x6000_0001);
        assert_eq!(
            parsed.psz_username.as_deref(),
            Some("VideoLAN Release Signing Key")
        );
        assert_eq!(parsed.sig.issuer_longid, issuer);
        assert_eq!(parsed.sig.hash_verification, [0xaa, 0xbb]);

        let hash_input = build_public_key_hash_payload(&parsed).unwrap();
        assert_eq!(hash_input[0], 0x99);
        assert!(hash_input.windows(uid_payload.len()).any(|w| w == uid_payload));
    }

    #[test]
    fn url_helpers_and_crc24_behave_accurately() {
        let id = [0x99, 0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22];
        assert_eq!(
            key_url_for_longid(&id),
            "https://download.videolan.org/pub/keys/9988776655443322.asc"
        );
        assert_eq!(
            signature_url_for_artifact("https://get.videolan.org/vlc.exe"),
            "https://get.videolan.org/vlc.exe.asc"
        );
        // RFC 4880 CRC-24 empty slice equals initial vector 0xB704CE
        assert_eq!(crc24_octets(&[]), 0x00B7_04CE);
    }
}
