//! Pure-Rust port of `videolan/vlc` `src/misc/update_crypto.c` (with types from `src/misc/update.h`).
//!
//! Original C source:
//! - `src/misc/update_crypto.c`: OpenPGP related functions used for updating
//! - Copyright © 2008-2009 VLC authors and VideoLAN (Rafaël Carré)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with GPL-2.0-or-later.
//!
//! This module implements OpenPGP ASCII-armor decoding (with RFC 4880 CRC-24 verification),
//! RFC 4880 old-format packet framing, v4 public key packet parsing (RSA and DSA),
//! v3 and v4 signature packet parsing (including Issuer subpacket extraction),
//! cryptographic hashing (`hash_from_text`, `hash_from_file`, `hash_from_public_key`),
//! pure-Rust RSA PKCS#1 v1.5 and DSA signature verification (`verify_signature`),
//! and stream-backed key/signature download helpers (`download_key`, `download_signature`).

use std::cmp::Ordering;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::prelude::*;

// =============================================================================
// OpenPGP & libgcrypt-compatible constants
// =============================================================================

/// OpenPGP Packet Type: Signature Packet (tag 2).
pub const SIGNATURE_PACKET: u8 = 0x02;
/// OpenPGP Packet Type: Public-Key Packet (tag 6).
pub const PUBLIC_KEY_PACKET: u8 = 0x06;
/// OpenPGP Packet Type: User ID Packet (tag 13).
pub const USER_ID_PACKET: u8 = 0x0d;

/// Signature of a binary document.
pub const BINARY_SIGNATURE: u8 = 0x00;
/// Signature of a canonical text document.
pub const TEXT_SIGNATURE: u8 = 0x01;
/// Generic certification of a User ID and Public-Key packet.
pub const GENERIC_KEY_SIGNATURE: u8 = 0x10;
/// Persona certification of a User ID and Public-Key packet.
pub const PERSONA_KEY_SIGNATURE: u8 = 0x11;
/// Casual certification of a User ID and Public-Key packet.
pub const CASUAL_KEY_SIGNATURE: u8 = 0x12;
/// Positive certification of a User ID and Public-Key packet.
pub const POSITIVE_KEY_SIGNATURE: u8 = 0x13;

/// Signature Subpacket Type: Issuer Key ID (type 16).
pub const ISSUER_SUBPACKET: u8 = 0x10;

/// Public-key algorithm ID: RSA (Encrypt or Sign), matching `GCRY_PK_RSA` / RFC 4880.
pub const GCRY_PK_RSA: u8 = 1;
/// Public-key algorithm ID: DSA (Digital Signature Algorithm), matching `GCRY_PK_DSA` / RFC 4880.
pub const GCRY_PK_DSA: u8 = 17;

/// Hash algorithm ID: MD5 (`GCRY_MD_MD5` / RFC 4880).
pub const GCRY_MD_MD5: u8 = 1;
/// Hash algorithm ID: SHA-1 (`GCRY_MD_SHA1` / RFC 4880).
pub const GCRY_MD_SHA1: u8 = 2;
/// Hash algorithm ID: RIPEMD-160 (`GCRY_MD_RMD160` / RFC 4880).
pub const GCRY_MD_RMD160: u8 = 3;
/// Hash algorithm ID: SHA-256 (`GCRY_MD_SHA256` / RFC 4880).
pub const GCRY_MD_SHA256: u8 = 8;
/// Hash algorithm ID: SHA-384 (`GCRY_MD_SHA384` / RFC 4880).
pub const GCRY_MD_SHA384: u8 = 9;
/// Hash algorithm ID: SHA-512 (`GCRY_MD_SHA512` / RFC 4880).
pub const GCRY_MD_SHA512: u8 = 10;
/// Hash algorithm ID: SHA-224 (`GCRY_MD_SHA224` / RFC 4880).
pub const GCRY_MD_SHA224: u8 = 11;

/// RFC 2440 / RFC 4880 CRC-24 initial value.
pub const CRC24_INIT: u32 = 0xB704CE;
/// RFC 2440 / RFC 4880 CRC-24 generator polynomial.
pub const CRC24_POLY: u32 = 0x1864CFB;

const PUBLIC_KEY_FOUND: u8 = 0x01;
const USER_ID_FOUND: u8 = 0x02;
const SIGNATURE_FOUND: u8 = 0x04;

// =============================================================================
// Data structures mirroring `src/misc/update.h`
// =============================================================================

/// Supported OpenPGP digest algorithms.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DigestAlgo {
    Md5,
    Sha1,
    Ripemd160,
    Sha256,
    Sha384,
    Sha512,
    Sha224,
}

impl DigestAlgo {
    /// Converts a raw RFC 4880 / libgcrypt digest algorithm ID into `DigestAlgo`.
    pub const fn from_id(id: u8) -> Option<Self> {
        match id {
            GCRY_MD_MD5 => Some(Self::Md5),
            GCRY_MD_SHA1 => Some(Self::Sha1),
            GCRY_MD_RMD160 => Some(Self::Ripemd160),
            GCRY_MD_SHA256 => Some(Self::Sha256),
            GCRY_MD_SHA384 => Some(Self::Sha384),
            GCRY_MD_SHA512 => Some(Self::Sha512),
            GCRY_MD_SHA224 => Some(Self::Sha224),
            _ => None,
        }
    }

    /// Returns the raw RFC 4880 / libgcrypt algorithm ID.
    pub const fn id(self) -> u8 {
        match self {
            Self::Md5 => GCRY_MD_MD5,
            Self::Sha1 => GCRY_MD_SHA1,
            Self::Ripemd160 => GCRY_MD_RMD160,
            Self::Sha256 => GCRY_MD_SHA256,
            Self::Sha384 => GCRY_MD_SHA384,
            Self::Sha512 => GCRY_MD_SHA512,
            Self::Sha224 => GCRY_MD_SHA224,
        }
    }

    /// Digest output length in bytes (`gcry_md_get_algo_dlen`).
    pub const fn digest_len(self) -> usize {
        match self {
            Self::Md5 => 16,
            Self::Sha1 => 20,
            Self::Ripemd160 => 20,
            Self::Sha256 => 32,
            Self::Sha384 => 48,
            Self::Sha512 => 64,
            Self::Sha224 => 28,
        }
    }

    /// DER-encoded ASN.1 DigestInfo prefix for EMSA-PKCS1-v1_5 (`GCRYCTL_GET_ASNOID`).
    pub const fn pkcs1_asn1_oid(self) -> &'static [u8] {
        match self {
            Self::Md5 => &[
                0x30, 0x20, 0x30, 0x0c, 0x06, 0x08, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x02, 0x05,
                0x05, 0x00, 0x04, 0x10,
            ],
            Self::Sha1 => &[
                0x30, 0x21, 0x30, 0x09, 0x06, 0x05, 0x2b, 0x0e, 0x03, 0x02, 0x1a, 0x05, 0x00, 0x04,
                0x14,
            ],
            Self::Ripemd160 => &[
                0x30, 0x21, 0x30, 0x09, 0x06, 0x05, 0x2b, 0x24, 0x03, 0x02, 0x01, 0x05, 0x00, 0x04,
                0x14,
            ],
            Self::Sha256 => &[
                0x30, 0x31, 0x30, 0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02,
                0x01, 0x05, 0x00, 0x04, 0x20,
            ],
            Self::Sha384 => &[
                0x30, 0x41, 0x30, 0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02,
                0x02, 0x05, 0x00, 0x04, 0x30,
            ],
            Self::Sha512 => &[
                0x30, 0x51, 0x30, 0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02,
                0x03, 0x05, 0x00, 0x04, 0x40,
            ],
            Self::Sha224 => &[
                0x30, 0x2d, 0x30, 0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02,
                0x04, 0x05, 0x00, 0x04, 0x1c,
            ],
        }
    }
}

/// Algorithm-specific public key multi-precision integers (each stored with its 2-byte OpenPGP bit-length prefix).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PublicKeyMaterial {
    Dsa {
        p: Vec<u8>,
        q: Vec<u8>,
        g: Vec<u8>,
        y: Vec<u8>,
    },
    Rsa {
        n: Vec<u8>,
        e: Vec<u8>,
    },
}

impl Default for PublicKeyMaterial {
    fn default() -> Self {
        Self::Rsa {
            n: Vec::new(),
            e: Vec::new(),
        }
    }
}

/// OpenPGP Public-Key Packet (`public_key_packet_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PublicKeyPacket {
    /// Key version (must be 4).
    pub version: u8,
    /// Key creation time (4-byte big-endian UNIX timestamp).
    pub timestamp: [u8; 4],
    /// Public-key algorithm (`GCRY_PK_DSA` or `GCRY_PK_RSA`).
    pub algo: u8,
    /// Algorithm-specific MPIs.
    pub sig: PublicKeyMaterial,
}

/// Version-specific signature packet metadata.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SignatureSpecific {
    V3 {
        /// Must be 5.
        hashed_data_len: u8,
        /// 4-byte creation timestamp.
        timestamp: [u8; 4],
    },
    V4 {
        /// Big-endian 2-byte hashed subpacket data length.
        hashed_data_len: [u8; 2],
        /// Raw hashed subpacket data.
        hashed_data: Vec<u8>,
        /// Big-endian 2-byte unhashed subpacket data length.
        unhashed_data_len: [u8; 2],
        /// Raw unhashed subpacket data.
        unhashed_data: Vec<u8>,
    },
}

impl Default for SignatureSpecific {
    fn default() -> Self {
        Self::V4 {
            hashed_data_len: [0; 2],
            hashed_data: Vec::new(),
            unhashed_data_len: [0; 2],
            unhashed_data: Vec::new(),
        }
    }
}

/// Algorithm-specific signature MPIs (each stored with its 2-byte OpenPGP bit-length prefix).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SignatureAlgoData {
    Dsa { r: Vec<u8>, s: Vec<u8> },
    Rsa { s: Vec<u8> },
}

impl Default for SignatureAlgoData {
    fn default() -> Self {
        Self::Rsa { s: Vec::new() }
    }
}

/// OpenPGP Signature Packet (`signature_packet_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SignaturePacket {
    /// Signature version (3 or 4).
    pub version: u8,
    /// Signature type (`BINARY_SIGNATURE`, `TEXT_SIGNATURE`, etc.).
    pub sig_type: u8,
    /// Public-key algorithm (`GCRY_PK_DSA` or `GCRY_PK_RSA`).
    pub public_key_algo: u8,
    /// Digest algorithm ID (`GCRY_MD_*`).
    pub digest_algo: u8,
    /// Left 16 bits of the signed hash value.
    pub hash_verification: [u8; 2],
    /// 8-byte Key ID of the signer.
    pub issuer_longid: [u8; 8],
    /// Version 3 or version 4 specific fields.
    pub specific: SignatureSpecific,
    /// Consecutive signature MPIs.
    pub algo_specific: SignatureAlgoData,
}

/// Parsed OpenPGP public key bundle (`public_key_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PublicKey {
    /// 8-byte long Key ID.
    pub longid: [u8; 8],
    /// Optional User ID string (`psz_username`).
    pub username: Option<String>,
    /// Public-Key packet (`key`).
    pub key: PublicKeyPacket,
    /// Self- or issuer-signature packet (`sig`).
    pub sig: SignaturePacket,
}

/// Abstract stream source used by `download_key` and `download_signature`
/// in place of `vlc_stream_NewURL` / `vlc_stream_Read`.
pub trait UpdateStreamSource {
    /// Fetches the complete byte payload for `url`.
    fn fetch_url(&self, url: &str) -> VlcResult<Vec<u8>>;
}

// =============================================================================
// Packet header & MPI helpers
// =============================================================================

/// Extracts the OpenPGP old-format packet tag (`(c & 0x3c) >> 2`).
#[inline]
pub const fn packet_type(c: u8) -> u8 {
    (c & 0x3c) >> 2
}

/// Extracts the OpenPGP old-format packet length-field size (`(c & 0x03) + 1`).
#[inline]
pub const fn packet_header_len(c: u8) -> usize {
    ((c & 0x03) + 1) as usize
}

/// Reads a 1-, 2-, or 4-byte big-endian scalar number (`scalar_number`).
#[inline]
pub fn scalar_number(p: &[u8], header_len: usize) -> VlcResult<u32> {
    match header_len {
        1 if !p.is_empty() => Ok(p[0] as u32),
        2 if p.len() >= 2 => Ok(((p[0] as u32) << 8) | (p[1] as u32)),
        4 if p.len() >= 4 => Ok(u32::from_be_bytes([p[0], p[1], p[2], p[3]])),
        1 | 2 | 4 => Err(VlcError::Generic("truncated scalar number".into())),
        _ => Err(VlcError::InvalidArg(format!(
            "invalid scalar header_len {header_len}"
        ))),
    }
}

/// Returns the number of data bytes (excluding the 2-byte bit-length header) in an OpenPGP MPI.
#[inline]
pub fn mpi_len(mpi: &[u8]) -> VlcResult<usize> {
    let bits = scalar_number(mpi, 2)? as usize;
    Ok((bits + 7) / 8)
}

/// Reads an OpenPGP MPI (2-byte bit-length header + data bytes) bounded by `max_bits`.
fn read_mpi(buf: &[u8], max_bits: usize) -> VlcResult<(Vec<u8>, usize)> {
    if buf.len() < 2 {
        return Err(VlcError::Generic("MPI truncated before length".into()));
    }
    let n = mpi_len(buf)?;
    if n.saturating_mul(8) > max_bits {
        return Err(VlcError::Generic(format!(
            "MPI size {} bits exceeds limit {} bits",
            n.saturating_mul(8),
            max_bits
        )));
    }
    let total = n + 2;
    if buf.len() < total {
        return Err(VlcError::Generic("MPI data truncated".into()));
    }
    Ok((buf[..total].to_vec(), total))
}

// =============================================================================
// Public-Key & Signature Packet Parsing
// =============================================================================

/// Parses a version-4 OpenPGP public-key packet (`parse_public_key_packet`).
pub fn parse_public_key_packet(packet: &[u8]) -> VlcResult<PublicKeyPacket> {
    if packet.len() < 6 {
        return Err(VlcError::Generic("public key packet too short".into()));
    }

    let version = packet[0];
    if version != 4 {
        return Err(VlcError::Unsupported(format!(
            "unsupported public key packet version {version}"
        )));
    }

    let mut timestamp = [0u8; 4];
    timestamp.copy_from_slice(&packet[1..5]);

    let algo = packet[5];
    let mut offset = 6usize;

    let sig = if algo == GCRY_PK_DSA {
        let (p, used) = read_mpi(&packet[offset..], 3072)?;
        offset += used;
        let (q, used) = read_mpi(&packet[offset..], 256)?;
        offset += used;
        let (g, used) = read_mpi(&packet[offset..], 3072)?;
        offset += used;
        let (y, used) = read_mpi(&packet[offset..], 3072)?;
        offset += used;
        PublicKeyMaterial::Dsa { p, q, g, y }
    } else if algo == GCRY_PK_RSA {
        let (n, used) = read_mpi(&packet[offset..], 4096)?;
        offset += used;
        let (e, used) = read_mpi(&packet[offset..], 4096)?;
        offset += used;
        PublicKeyMaterial::Rsa { n, e }
    } else {
        return Err(VlcError::Unsupported(format!(
            "unsupported public key algorithm {algo}"
        )));
    };

    if offset != packet.len() {
        return Err(VlcError::Generic(
            "trailing bytes in public key packet".into(),
        ));
    }

    Ok(PublicKeyPacket {
        version,
        timestamp,
        algo,
        sig,
    })
}

fn parse_signature_v3_packet(sig: &mut SignaturePacket, packet: &[u8]) -> VlcResult<usize> {
    // packet includes the version byte at index 0.
    if packet.len() < 19 {
        return Err(VlcError::Generic("v3 signature packet too short".into()));
    }

    let hashed_data_len = packet[1];
    if hashed_data_len != 5 {
        return Err(VlcError::Generic("invalid v3 hashed material length".into()));
    }

    sig.sig_type = packet[2];
    let mut timestamp = [0u8; 4];
    timestamp.copy_from_slice(&packet[3..7]);
    sig.issuer_longid.copy_from_slice(&packet[7..15]);
    sig.public_key_algo = packet[15];
    sig.digest_algo = packet[16];
    sig.hash_verification = [packet[17], packet[18]];
    sig.specific = SignatureSpecific::V3 {
        hashed_data_len,
        timestamp,
    };

    Ok(19)
}

fn parse_signature_v4_packet(sig: &mut SignaturePacket, packet: &[u8]) -> VlcResult<usize> {
    // packet includes the version byte at index 0.
    if packet.len() < 10 {
        return Err(VlcError::Generic("v4 signature packet too short".into()));
    }

    sig.sig_type = packet[1];
    sig.public_key_algo = packet[2];
    if sig.public_key_algo != GCRY_PK_DSA && sig.public_key_algo != GCRY_PK_RSA {
        return Err(VlcError::Unsupported(format!(
            "unsupported signature public-key algo {}",
            sig.public_key_algo
        )));
    }
    sig.digest_algo = packet[3];

    let hashed_data_len_bytes = [packet[4], packet[5]];
    let hashed_len = scalar_number(&hashed_data_len_bytes, 2)? as usize;

    let mut pos = 6usize;
    let after_hashed = pos
        .checked_add(hashed_len)
        .ok_or_else(|| VlcError::Generic("hashed data length overflow".into()))?;
    if after_hashed.saturating_add(4) > packet.len() {
        return Err(VlcError::Generic(
            "v4 signature hashed subpackets exceed packet".into(),
        ));
    }
    let hashed_data = packet[pos..after_hashed].to_vec();
    pos = after_hashed;

    let unhashed_data_len_bytes = [packet[pos], packet[pos + 1]];
    pos += 2;
    let unhashed_len = scalar_number(&unhashed_data_len_bytes, 2)? as usize;
    let after_unhashed = pos
        .checked_add(unhashed_len)
        .ok_or_else(|| VlcError::Generic("unhashed data length overflow".into()))?;
    if after_unhashed.saturating_add(2) > packet.len() {
        return Err(VlcError::Generic(
            "v4 signature unhashed subpackets exceed packet".into(),
        ));
    }
    let unhashed_data = packet[pos..after_unhashed].to_vec();
    pos = after_unhashed;

    sig.hash_verification = [packet[pos], packet[pos + 1]];
    pos += 2;

    // Locate ISSUER_SUBPACKET in unhashed subpacket area (matching update_crypto.c).
    let mut sub_pos = 0usize;
    let mut issuer_found = false;
    while sub_pos < unhashed_data.len() {
        let first = unhashed_data[sub_pos];
        let sub_len: usize = if first < 192 {
            sub_pos += 1;
            first as usize
        } else if first < 255 {
            if sub_pos + 2 > unhashed_data.len() {
                return Err(VlcError::Generic("truncated 2-byte subpacket length".into()));
            }
            let second = unhashed_data[sub_pos + 1];
            sub_pos += 2;
            (((first as usize) - 192) << 8) + (second as usize) + 192
        } else {
            if sub_pos + 5 > unhashed_data.len() {
                return Err(VlcError::Generic("truncated 5-byte subpacket length".into()));
            }
            let len = u32::from_be_bytes([
                unhashed_data[sub_pos + 1],
                unhashed_data[sub_pos + 2],
                unhashed_data[sub_pos + 3],
                unhashed_data[sub_pos + 4],
            ]) as usize;
            sub_pos += 5;
            len
        };

        if sub_len == 0 || sub_len > unhashed_data.len() - sub_pos {
            return Err(VlcError::Generic("invalid signature subpacket length".into()));
        }

        if unhashed_data[sub_pos] == ISSUER_SUBPACKET {
            if sub_len < 9 {
                return Err(VlcError::Generic("issuer subpacket too short".into()));
            }
            sig.issuer_longid
                .copy_from_slice(&unhashed_data[sub_pos + 1..sub_pos + 9]);
            issuer_found = true;
            break;
        }

        sub_pos += sub_len;
    }

    if !issuer_found {
        return Err(VlcError::Generic(
            "v4 signature missing issuer subpacket".into(),
        ));
    }

    sig.specific = SignatureSpecific::V4 {
        hashed_data_len: hashed_data_len_bytes,
        hashed_data,
        unhashed_data_len: unhashed_data_len_bytes,
        unhashed_data,
    };

    Ok(pos)
}

/// Parses a v3 or v4 OpenPGP signature packet (`parse_signature_packet`).
pub fn parse_signature_packet(packet: &[u8]) -> VlcResult<SignaturePacket> {
    if packet.is_empty() {
        return Err(VlcError::Generic("empty signature packet".into()));
    }

    let mut sig = SignaturePacket {
        version: packet[0],
        ..Default::default()
    };

    let mut offset = match sig.version {
        3 => parse_signature_v3_packet(&mut sig, packet)?,
        4 => parse_signature_v4_packet(&mut sig, packet)?,
        v => {
            return Err(VlcError::Unsupported(format!(
                "unsupported signature version {v}"
            )));
        }
    };

    if sig.public_key_algo != GCRY_PK_DSA && sig.public_key_algo != GCRY_PK_RSA {
        return Err(VlcError::Unsupported(format!(
            "unsupported signature algorithm {}",
            sig.public_key_algo
        )));
    }

    match sig.sig_type {
        BINARY_SIGNATURE
        | TEXT_SIGNATURE
        | GENERIC_KEY_SIGNATURE
        | PERSONA_KEY_SIGNATURE
        | CASUAL_KEY_SIGNATURE
        | POSITIVE_KEY_SIGNATURE => {}
        t => {
            return Err(VlcError::Unsupported(format!(
                "unsupported signature type 0x{t:02x}"
            )));
        }
    }

    if sig.public_key_algo == GCRY_PK_DSA {
        let (r, used) = read_mpi(&packet[offset..], 256)?;
        offset += used;
        let (s, used) = read_mpi(&packet[offset..], 256)?;
        offset += used;
        sig.algo_specific = SignatureAlgoData::Dsa { r, s };
    } else {
        let (s, used) = read_mpi(&packet[offset..], 4096)?;
        offset += used;
        sig.algo_specific = SignatureAlgoData::Rsa { s };
    }

    if offset != packet.len() {
        return Err(VlcError::Generic(
            "trailing bytes in signature packet".into(),
        ));
    }

    Ok(sig)
}

// =============================================================================
// CRC-24 & ASCII Armor Unarmoring
// =============================================================================

/// Computes the 24-bit OpenPGP CRC (`crc_octets` from RFC 2440 / RFC 4880).
pub fn crc_octets(octets: &[u8]) -> u32 {
    let mut crc = CRC24_INIT;
    for &b in octets {
        crc ^= (b as u32) << 16;
        for _ in 0..8 {
            crc <<= 1;
            if (crc & 0x100_0000) != 0 {
                crc ^= CRC24_POLY;
            }
        }
    }
    crc & 0xFF_FFFF
}

fn b64_val(b: u8) -> Option<u8> {
    match b {
        b'A'..=b'Z' => Some(b - b'A'),
        b'a'..=b'z' => Some(b - b'a' + 26),
        b'0'..=b'9' => Some(b - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

/// Decodes a Base64 slice (stopping on `=` padding or end of slice, matching `vlc_b64_decode_binary_to_buffer`).
fn b64_decode(input: &[u8]) -> VlcResult<Vec<u8>> {
    let mut out = Vec::with_capacity((input.len() * 3) / 4);
    let mut buf = [0u8; 4];
    let mut count = 0usize;

    for &b in input {
        if b == b'=' {
            break;
        }
        if b == b' ' || b == b'\t' {
            continue;
        }
        let Some(v) = b64_val(b) else {
            return Err(VlcError::Generic(format!(
                "invalid base64 character 0x{b:02x}"
            )));
        };
        buf[count] = v;
        count += 1;
        if count == 4 {
            out.push((buf[0] << 2) | (buf[1] >> 4));
            out.push((buf[1] << 4) | (buf[2] >> 2));
            out.push((buf[2] << 6) | buf[3]);
            count = 0;
        }
    }

    match count {
        0 => {}
        2 => out.push((buf[0] << 2) | (buf[1] >> 4)),
        3 => {
            out.push((buf[0] << 2) | (buf[1] >> 4));
            out.push((buf[1] << 4) | (buf[2] >> 2));
        }
        1 => return Err(VlcError::Generic("invalid base64 quantum length 1".into())),
        _ => {}
    }

    Ok(out)
}

/// Decodes an ASCII-armored OpenPGP key or signature and validates its CRC-24 (`pgp_unarmor`).
pub fn pgp_unarmor(input: &[u8]) -> VlcResult<Vec<u8>> {
    let mut pos = 0usize;
    let mut header_skipped = false;
    let mut ended = false;
    let mut decoded = Vec::new();

    while !ended && pos < input.len() && input[pos] != b'=' {
        if input[pos] == b'\r' || input[pos] == b'\n' {
            pos += 1;
            continue;
        }

        let rel_end = input[pos..]
            .iter()
            .position(|&c| c == b'\r' || c == b'\n')
            .unwrap_or(input.len() - pos);
        if rel_end == 0 {
            continue;
        }

        let line = &input[pos..pos + rel_end];
        let next_pos = (pos + rel_end + 1).min(input.len());

        if !header_skipped {
            if line.starts_with(b"-----BEGIN PGP") {
                header_skipped = true;
            }
            pos = next_pos;
            continue;
        }

        if line.starts_with(b"Version:") {
            pos = next_pos;
            continue;
        }

        if line[line.len() - 1] == b'=' {
            ended = true;
        }

        let chunk = b64_decode(line)?;
        decoded.extend_from_slice(&chunk);
        pos = next_pos;
    }

    while pos < input.len() && (input[pos] == b'\r' || input[pos] == b'\n') {
        pos += 1;
    }

    // CRC line: '=' followed by 4 base64 characters (3 bytes).
    if pos + 5 > input.len() || input[pos] != b'=' {
        return Err(VlcError::Generic("missing OpenPGP armor CRC-24".into()));
    }
    pos += 1;

    let crc_end = input[pos..]
        .iter()
        .position(|&c| c == b'\r' || c == b'\n')
        .map(|off| pos + off)
        .unwrap_or(input.len());
    let crc_bytes = b64_decode(&input[pos..crc_end])?;
    if crc_bytes.len() != 3 {
        return Err(VlcError::Generic("invalid OpenPGP armor CRC-24 length".into()));
    }

    let computed_crc = crc_octets(&decoded);
    let expected_crc =
        ((crc_bytes[0] as u32) << 16) | ((crc_bytes[1] as u32) << 8) | (crc_bytes[2] as u32);
    if computed_crc != expected_crc {
        return Err(VlcError::Generic(format!(
            "OpenPGP armor CRC-24 mismatch: got 0x{computed_crc:06x}, expected 0x{expected_crc:06x}"
        )));
    }

    Ok(decoded)
}

// =============================================================================
// Public key bundle parsing (`parse_public_key`)
// =============================================================================

/// Parses a binary or ASCII-armored OpenPGP public key (`parse_public_key`).
///
/// If `sig_issuer` is `Some`, requires a matching v4 signature packet issued by that 8-byte key ID.
pub fn parse_public_key(key_data: &[u8], sig_issuer: Option<&[u8; 8]>) -> VlcResult<PublicKey> {
    if key_data.is_empty() {
        return Err(VlcError::Generic("empty public key data".into()));
    }

    let owned_unarmored;
    let buf: &[u8] = if (key_data[0] & 0x80) == 0 {
        owned_unarmored = pgp_unarmor(key_data)?;
        &owned_unarmored
    } else {
        key_data
    };

    let mut pos = 0usize;
    let mut status = 0u8;
    let mut pkey = PublicKey::default();

    while pos < buf.len() {
        let tag = buf[pos];
        if (tag & 0x80) == 0 || (tag & 0x40) != 0 {
            return Err(VlcError::Generic(format!(
                "invalid OpenPGP old-format packet tag 0x{tag:02x}"
            )));
        }

        let ptype = packet_type(tag);
        let header_len = packet_header_len(tag);
        pos += 1;

        if header_len > buf.len() - pos || (header_len != 1 && header_len != 2 && header_len != 4) {
            return Err(VlcError::Generic("invalid OpenPGP packet header length".into()));
        }

        let packet_len = scalar_number(&buf[pos..pos + header_len], header_len)? as usize;
        pos += header_len;

        if packet_len > buf.len() - pos {
            return Err(VlcError::Generic("OpenPGP packet exceeds buffer".into()));
        }

        let payload = &buf[pos..pos + packet_len];
        match ptype {
            PUBLIC_KEY_PACKET => {
                status |= PUBLIC_KEY_FOUND;
                pkey.key = parse_public_key_packet(payload)?;
            }
            SIGNATURE_PACKET => {
                if (status & SIGNATURE_FOUND) == 0 {
                    if let Some(issuer) = sig_issuer {
                        if let Ok(sig) = parse_signature_packet(payload) {
                            if sig.version == 4 && &sig.issuer_longid == issuer {
                                pkey.sig = sig;
                                status |= SIGNATURE_FOUND;
                            }
                        }
                    }
                }
            }
            USER_ID_PACKET => {
                if pkey.username.is_none() {
                    status |= USER_ID_FOUND;
                    pkey.username = Some(String::from_utf8_lossy(payload).into_owned());
                }
            }
            _ => {}
        }

        pos += packet_len;
    }

    if (status & (PUBLIC_KEY_FOUND | USER_ID_FOUND)) == 0 {
        return Err(VlcError::Generic(
            "public key missing key and user ID packets".into(),
        ));
    }

    if sig_issuer.is_some() && (status & SIGNATURE_FOUND) == 0 {
        return Err(VlcError::Generic(
            "matching issuer signature not found in public key".into(),
        ));
    }

    Ok(pkey)
}

// =============================================================================
// Pure-Rust Cryptographic Hash Primitives (MD5, SHA-1, RIPEMD-160, SHA-2)
// =============================================================================

#[derive(Clone)]
enum HasherState {
    Md5(Md5),
    Sha1(Sha1),
    Ripemd160(Ripemd160),
    Sha256(Sha256),
    Sha512(Sha512),
}

impl HasherState {
    fn new(algo: DigestAlgo) -> Self {
        match algo {
            DigestAlgo::Md5 => Self::Md5(Md5::new()),
            DigestAlgo::Sha1 => Self::Sha1(Sha1::new()),
            DigestAlgo::Ripemd160 => Self::Ripemd160(Ripemd160::new()),
            DigestAlgo::Sha256 => Self::Sha256(Sha256::new_256()),
            DigestAlgo::Sha224 => Self::Sha256(Sha256::new_224()),
            DigestAlgo::Sha512 => Self::Sha512(Sha512::new_512()),
            DigestAlgo::Sha384 => Self::Sha512(Sha512::new_384()),
        }
    }

    fn update(&mut self, data: &[u8]) {
        match self {
            Self::Md5(h) => h.update(data),
            Self::Sha1(h) => h.update(data),
            Self::Ripemd160(h) => h.update(data),
            Self::Sha256(h) => h.update(data),
            Self::Sha512(h) => h.update(data),
        }
    }

    fn putc(&mut self, byte: u8) {
        self.update(&[byte]);
    }

    fn finalize(self) -> Vec<u8> {
        match self {
            Self::Md5(h) => h.finalize().to_vec(),
            Self::Sha1(h) => h.finalize().to_vec(),
            Self::Ripemd160(h) => h.finalize().to_vec(),
            Self::Sha256(h) => h.finalize(),
            Self::Sha512(h) => h.finalize(),
        }
    }
}

#[derive(Clone)]
struct Sha1 {
    state: [u32; 5],
    len_bits: u64,
    buf: [u8; 64],
    buf_len: usize,
}

impl Sha1 {
    fn new() -> Self {
        Self {
            state: [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0],
            len_bits: 0,
            buf: [0; 64],
            buf_len: 0,
        }
    }

    fn compress(state: &mut [u32; 5], block: &[u8; 64]) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }

        let [mut a, mut b, mut c, mut d, mut e] = *state;
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDCu32),
                _ => (b ^ c ^ d, 0xCA62C1D6u32),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
    }

    fn update(&mut self, mut data: &[u8]) {
        self.len_bits = self.len_bits.wrapping_add((data.len() as u64).wrapping_mul(8));
        if self.buf_len > 0 {
            let need = 64 - self.buf_len;
            let take = need.min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let blk = self.buf;
                Self::compress(&mut self.state, &blk);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let blk: [u8; 64] = data[..64].try_into().unwrap_or([0; 64]);
            Self::compress(&mut self.state, &blk);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    fn finalize(mut self) -> [u8; 20] {
        let total_bits = self.len_bits;
        self.update(&[0x80]);
        if self.buf_len > 56 {
            let zeros = [0u8; 64];
            self.update(&zeros[..64 - self.buf_len]);
        }
        while self.buf_len < 56 {
            self.buf[self.buf_len] = 0;
            self.buf_len += 1;
        }
        self.buf[56..64].copy_from_slice(&total_bits.to_be_bytes());
        let blk = self.buf;
        Self::compress(&mut self.state, &blk);
        let mut out = [0u8; 20];
        for (i, word) in self.state.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }
}

#[derive(Clone)]
struct Sha256 {
    state: [u32; 8],
    len_bits: u64,
    buf: [u8; 64],
    buf_len: usize,
    is_224: bool,
}

impl Sha256 {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    fn new_256() -> Self {
        Self {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            len_bits: 0,
            buf: [0; 64],
            buf_len: 0,
            is_224: false,
        }
    }

    fn new_224() -> Self {
        Self {
            state: [
                0xc1059ed8, 0x367cd507, 0x3070dd17, 0xf70e5939, 0xffc00b31, 0x68581511, 0x64f98fa7,
                0xbefa4fa4,
            ],
            len_bits: 0,
            buf: [0; 64],
            buf_len: 0,
            is_224: true,
        }
    }

    fn compress(state: &mut [u32; 8], block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(Self::K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }

    fn update(&mut self, mut data: &[u8]) {
        self.len_bits = self.len_bits.wrapping_add((data.len() as u64).wrapping_mul(8));
        if self.buf_len > 0 {
            let need = 64 - self.buf_len;
            let take = need.min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let blk = self.buf;
                Self::compress(&mut self.state, &blk);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let blk: [u8; 64] = data[..64].try_into().unwrap_or([0; 64]);
            Self::compress(&mut self.state, &blk);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    fn finalize(mut self) -> Vec<u8> {
        let total_bits = self.len_bits;
        self.update(&[0x80]);
        if self.buf_len > 56 {
            let zeros = [0u8; 64];
            self.update(&zeros[..64 - self.buf_len]);
        }
        while self.buf_len < 56 {
            self.buf[self.buf_len] = 0;
            self.buf_len += 1;
        }
        self.buf[56..64].copy_from_slice(&total_bits.to_be_bytes());
        let blk = self.buf;
        Self::compress(&mut self.state, &blk);

        let words = if self.is_224 { 7 } else { 8 };
        let mut out = Vec::with_capacity(words * 4);
        for word in &self.state[..words] {
            out.extend_from_slice(&word.to_be_bytes());
        }
        out
    }
}

#[derive(Clone)]
struct Sha512 {
    state: [u64; 8],
    len_bits: u128,
    buf: [u8; 128],
    buf_len: usize,
    is_384: bool,
}

impl Sha512 {
    const K: [u64; 80] = [
        0x428a2f98d728ae22,
        0x7137449123ef65cd,
        0xb5c0fbcfec4d3b2f,
        0xe9b5dba58189dbbc,
        0x3956c25bf348b538,
        0x59f111f1b605d019,
        0x923f82a4af194f9b,
        0xab1c5ed5da6d8118,
        0xd807aa98a3030242,
        0x12835b0145706fbe,
        0x243185be4ee4b28c,
        0x550c7dc3d5ffb4e2,
        0x72be5d74f27b896f,
        0x80deb1fe3b1696b1,
        0x9bdc06a725c71235,
        0xc19bf174cf692694,
        0xe49b69c19ef14ad2,
        0xefbe4786384f25e3,
        0x0fc19dc68b8cd5b5,
        0x240ca1cc77ac9c65,
        0x2de92c6f592b0275,
        0x4a7484aa6ea6e483,
        0x5cb0a9dcbd41fbd4,
        0x76f988da831153b5,
        0x983e5152ee66dfab,
        0xa831c66d2db43210,
        0xb00327c898fb213f,
        0xbf597fc7beef0ee4,
        0xc6e00bf33da88fc2,
        0xd5a79147930aa725,
        0x06ca6351e003826f,
        0x142929670a0e6e70,
        0x27b70a8546d22ffc,
        0x2e1b21385c26c926,
        0x4d2c6dfc5ac42aed,
        0x53380d139d95b3df,
        0x650a73548baf63de,
        0x766a0abb3c77b2a8,
        0x81c2c92e47edaee6,
        0x92722c851482353b,
        0xa2bfe8a14cf10364,
        0xa81a664bbc423001,
        0xc24b8b70d0f89791,
        0xc76c51a30654be30,
        0xd192e819d6ef5218,
        0xd69906245565a910,
        0xf40e35855771202a,
        0x106aa07032bbd1b8,
        0x19a4c116b8d2d0c8,
        0x1e376c085141ab53,
        0x2748774cdf8eeb99,
        0x34b0bcb5e19b48a8,
        0x391c0cb3c5c95a63,
        0x4ed8aa4ae3418acb,
        0x5b9cca4f7763e373,
        0x682e6ff3d6b2b8a3,
        0x748f82ee5defb2fc,
        0x78a5636f43172f60,
        0x84c87814a1f0ab72,
        0x8cc702081a6439ec,
        0x90befffa23631e28,
        0xa4506cebde82bde9,
        0xbef9a3f7b2c67915,
        0xc67178f2e372532b,
        0xca273eceea26619c,
        0xd186b8c721c0c207,
        0xeada7dd6cde0eb1e,
        0xf57d4f7fee6ed178,
        0x06f067aa72176fba,
        0x0a637dc5a2c898a6,
        0x113f9804bef90dae,
        0x1b710b35131c471b,
        0x28db77f523047d84,
        0x32caab7b40c72493,
        0x3c9ebe0a15c9bebc,
        0x431d67c49c100d4c,
        0x4cc5d4becb3e42b6,
        0x597f299cfc657e2a,
        0x5fcb6fab3ad6faec,
        0x6c44198c4a475817,
    ];

    fn new_512() -> Self {
        Self {
            state: [
                0x6a09e667f3bcc908,
                0xbb67ae8584caa73b,
                0x3c6ef372fe94f82b,
                0xa54ff53a5f1d36f1,
                0x510e527fade682d1,
                0x9b05688c2b3e6c1f,
                0x1f83d9abfb41bd6b,
                0x5be0cd19137e2179,
            ],
            len_bits: 0,
            buf: [0; 128],
            buf_len: 0,
            is_384: false,
        }
    }

    fn new_384() -> Self {
        Self {
            state: [
                0xcbbb9d5dc1059ed8,
                0x629a292a367cd507,
                0x9159015a3070dd17,
                0x152fecd8f70e5939,
                0x67332667ffc00b31,
                0x8eb44a8768581511,
                0xdb0c2e0d64f98fa7,
                0x47b5481dbefa4fa4,
            ],
            len_bits: 0,
            buf: [0; 128],
            buf_len: 0,
            is_384: true,
        }
    }

    fn compress(state: &mut [u64; 8], block: &[u8; 128]) {
        let mut w = [0u64; 80];
        for i in 0..16 {
            let b = &block[i * 8..i * 8 + 8];
            w[i] = u64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
        }
        for i in 16..80 {
            let s0 = w[i - 15].rotate_right(1) ^ w[i - 15].rotate_right(8) ^ (w[i - 15] >> 7);
            let s1 = w[i - 2].rotate_right(19) ^ w[i - 2].rotate_right(61) ^ (w[i - 2] >> 6);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
        for i in 0..80 {
            let s1 = e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(Self::K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }

    fn update(&mut self, mut data: &[u8]) {
        self.len_bits = self
            .len_bits
            .wrapping_add((data.len() as u128).wrapping_mul(8));
        if self.buf_len > 0 {
            let need = 128 - self.buf_len;
            let take = need.min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 128 {
                let blk = self.buf;
                Self::compress(&mut self.state, &blk);
                self.buf_len = 0;
            }
        }
        while data.len() >= 128 {
            let blk: [u8; 128] = data[..128].try_into().unwrap_or([0; 128]);
            Self::compress(&mut self.state, &blk);
            data = &data[128..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    fn finalize(mut self) -> Vec<u8> {
        let total_bits = self.len_bits;
        self.update(&[0x80]);
        if self.buf_len > 112 {
            let zeros = [0u8; 128];
            self.update(&zeros[..128 - self.buf_len]);
        }
        while self.buf_len < 112 {
            self.buf[self.buf_len] = 0;
            self.buf_len += 1;
        }
        self.buf[112..128].copy_from_slice(&total_bits.to_be_bytes());
        let blk = self.buf;
        Self::compress(&mut self.state, &blk);

        let words = if self.is_384 { 6 } else { 8 };
        let mut out = Vec::with_capacity(words * 8);
        for word in &self.state[..words] {
            out.extend_from_slice(&word.to_be_bytes());
        }
        out
    }
}

#[derive(Clone)]
struct Md5 {
    state: [u32; 4],
    len_bits: u64,
    buf: [u8; 64],
    buf_len: usize,
}

impl Md5 {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];

    fn new() -> Self {
        Self {
            state: [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476],
            len_bits: 0,
            buf: [0; 64],
            buf_len: 0,
        }
    }

    fn compress(state: &mut [u32; 4], block: &[u8; 64]) {
        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        let [mut a, mut b, mut c, mut d] = *state;
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let temp = d;
            d = c;
            c = b;
            let sum = a
                .wrapping_add(f)
                .wrapping_add(Self::K[i])
                .wrapping_add(m[g]);
            b = b.wrapping_add(sum.rotate_left(Self::S[i]));
            a = temp;
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
    }

    fn update(&mut self, mut data: &[u8]) {
        self.len_bits = self.len_bits.wrapping_add((data.len() as u64).wrapping_mul(8));
        if self.buf_len > 0 {
            let need = 64 - self.buf_len;
            let take = need.min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let blk = self.buf;
                Self::compress(&mut self.state, &blk);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let blk: [u8; 64] = data[..64].try_into().unwrap_or([0; 64]);
            Self::compress(&mut self.state, &blk);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    fn finalize(mut self) -> [u8; 16] {
        let total_bits = self.len_bits;
        self.update(&[0x80]);
        if self.buf_len > 56 {
            let zeros = [0u8; 64];
            self.update(&zeros[..64 - self.buf_len]);
        }
        while self.buf_len < 56 {
            self.buf[self.buf_len] = 0;
            self.buf_len += 1;
        }
        self.buf[56..64].copy_from_slice(&total_bits.to_le_bytes());
        let blk = self.buf;
        Self::compress(&mut self.state, &blk);
        let mut out = [0u8; 16];
        for (i, word) in self.state.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&word.to_le_bytes());
        }
        out
    }
}

#[derive(Clone)]
struct Ripemd160 {
    state: [u32; 5],
    len_bits: u64,
    buf: [u8; 64],
    buf_len: usize,
}

impl Ripemd160 {
    const RL: [usize; 80] = [
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 7, 4, 13, 1, 10, 6, 15, 3, 12, 0, 9,
        5, 2, 14, 11, 8, 3, 10, 14, 4, 9, 15, 8, 1, 2, 7, 0, 6, 13, 11, 5, 12, 1, 9, 11, 10, 0, 8,
        12, 4, 13, 3, 7, 15, 14, 5, 6, 2, 4, 0, 5, 9, 7, 12, 2, 10, 14, 1, 3, 8, 11, 6, 15, 13,
    ];
    const RR: [usize; 80] = [
        5, 14, 7, 0, 9, 2, 11, 4, 13, 6, 15, 8, 1, 10, 3, 12, 6, 11, 3, 7, 0, 13, 5, 10, 14, 15, 8,
        12, 4, 9, 1, 2, 15, 5, 1, 3, 7, 14, 6, 9, 11, 8, 12, 2, 10, 0, 4, 13, 8, 6, 4, 1, 3, 11,
        15, 0, 5, 12, 2, 13, 9, 7, 10, 14, 12, 15, 10, 4, 1, 5, 8, 7, 6, 2, 13, 14, 0, 3, 9, 11,
    ];
    const SL: [u32; 80] = [
        11, 14, 15, 12, 5, 8, 7, 9, 11, 13, 14, 15, 6, 7, 9, 8, 7, 6, 8, 13, 11, 9, 7, 15, 7, 12,
        15, 9, 11, 7, 13, 12, 11, 13, 6, 7, 14, 9, 13, 15, 14, 8, 13, 6, 5, 12, 7, 5, 11, 12, 14,
        15, 14, 15, 9, 8, 9, 14, 5, 6, 8, 6, 5, 12, 9, 15, 5, 11, 6, 8, 13, 12, 5, 12, 13, 14, 11,
        8, 5, 6,
    ];
    const SR: [u32; 80] = [
        8, 9, 9, 11, 13, 15, 15, 5, 7, 7, 8, 11, 14, 14, 12, 6, 9, 13, 15, 7, 12, 8, 9, 11, 7, 7,
        12, 7, 6, 15, 13, 11, 9, 7, 15, 11, 8, 6, 6, 14, 12, 13, 5, 14, 13, 13, 7, 5, 15, 5, 8, 11,
        14, 14, 6, 14, 6, 9, 12, 9, 12, 5, 15, 8, 8, 5, 12, 9, 12, 5, 14, 6, 8, 13, 6, 5, 15, 13,
        11, 11,
    ];

    fn new() -> Self {
        Self {
            state: [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0],
            len_bits: 0,
            buf: [0; 64],
            buf_len: 0,
        }
    }

    fn f(j: usize, x: u32, y: u32, z: u32) -> u32 {
        match j {
            0..=15 => x ^ y ^ z,
            16..=31 => (x & y) | ((!x) & z),
            32..=47 => (x | (!y)) ^ z,
            48..=63 => (x & z) | (y & (!z)),
            _ => x ^ (y | (!z)),
        }
    }

    fn kl(j: usize) -> u32 {
        match j {
            0..=15 => 0x00000000,
            16..=31 => 0x5a827999,
            32..=47 => 0x6ed9eba1,
            48..=63 => 0x8f1bbcdc,
            _ => 0xa953fd4e,
        }
    }

    fn kr(j: usize) -> u32 {
        match j {
            0..=15 => 0x50a28be6,
            16..=31 => 0x5c4dd124,
            32..=47 => 0x6d703ef3,
            48..=63 => 0x7a6d76e9,
            _ => 0x00000000,
        }
    }

    fn compress(state: &mut [u32; 5], block: &[u8; 64]) {
        let mut x = [0u32; 16];
        for i in 0..16 {
            x[i] = u32::from_le_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }

        let [mut al, mut bl, mut cl, mut dl, mut el] = *state;
        let [mut ar, mut br, mut cr, mut dr, mut er] = *state;

        for j in 0..80 {
            let tl = al
                .wrapping_add(Self::f(j, bl, cl, dl))
                .wrapping_add(x[Self::RL[j]])
                .wrapping_add(Self::kl(j))
                .rotate_left(Self::SL[j])
                .wrapping_add(el);
            al = el;
            el = dl;
            dl = cl.rotate_left(10);
            cl = bl;
            bl = tl;

            let tr = ar
                .wrapping_add(Self::f(79 - j, br, cr, dr))
                .wrapping_add(x[Self::RR[j]])
                .wrapping_add(Self::kr(j))
                .rotate_left(Self::SR[j])
                .wrapping_add(er);
            ar = er;
            er = dr;
            dr = cr.rotate_left(10);
            cr = br;
            br = tr;
        }

        let t = state[1].wrapping_add(cl).wrapping_add(dr);
        state[1] = state[2].wrapping_add(dl).wrapping_add(er);
        state[2] = state[3].wrapping_add(el).wrapping_add(ar);
        state[3] = state[4].wrapping_add(al).wrapping_add(br);
        state[4] = state[0].wrapping_add(bl).wrapping_add(cr);
        state[0] = t;
    }

    fn update(&mut self, mut data: &[u8]) {
        self.len_bits = self.len_bits.wrapping_add((data.len() as u64).wrapping_mul(8));
        if self.buf_len > 0 {
            let need = 64 - self.buf_len;
            let take = need.min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let blk = self.buf;
                Self::compress(&mut self.state, &blk);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let blk: [u8; 64] = data[..64].try_into().unwrap_or([0; 64]);
            Self::compress(&mut self.state, &blk);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    fn finalize(mut self) -> [u8; 20] {
        let total_bits = self.len_bits;
        self.update(&[0x80]);
        if self.buf_len > 56 {
            let zeros = [0u8; 64];
            self.update(&zeros[..64 - self.buf_len]);
        }
        while self.buf_len < 56 {
            self.buf[self.buf_len] = 0;
            self.buf_len += 1;
        }
        self.buf[56..64].copy_from_slice(&total_bits.to_le_bytes());
        let blk = self.buf;
        Self::compress(&mut self.state, &blk);
        let mut out = [0u8; 20];
        for (i, word) in self.state.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&word.to_le_bytes());
        }
        out
    }
}

// =============================================================================
// Hash calculation helpers (`hash_finish`, `hash_from_*`)
// =============================================================================

fn hash_finish(mut hd: HasherState, sig: &SignaturePacket) -> VlcResult<Vec<u8>> {
    match (sig.version, &sig.specific) {
        (3, SignatureSpecific::V3 { timestamp, .. }) => {
            hd.putc(sig.sig_type);
            hd.update(timestamp);
        }
        (
            4,
            SignatureSpecific::V4 {
                hashed_data_len,
                hashed_data,
                ..
            },
        ) => {
            hd.putc(sig.version);
            hd.putc(sig.sig_type);
            hd.putc(sig.public_key_algo);
            hd.putc(sig.digest_algo);
            hd.update(hashed_data_len);
            let len = scalar_number(hashed_data_len, 2)? as usize;
            if hashed_data.len() < len {
                return Err(VlcError::Generic("v4 hashed_data shorter than length".into()));
            }
            hd.update(&hashed_data[..len]);

            hd.putc(0x04);
            hd.putc(0xFF);

            let trailer_len = (len as u32).wrapping_add(6);
            hd.update(&trailer_len.to_be_bytes());
        }
        _ => {
            return Err(VlcError::Unsupported(format!(
                "unsupported signature version {}",
                sig.version
            )));
        }
    }

    Ok(hd.finalize())
}

/// Computes the OpenPGP hash over text (`hash_from_text`), normalizing line endings
/// to `\r\n` when `sig.sig_type == TEXT_SIGNATURE`.
pub fn hash_from_text(text: &str, sig: &SignaturePacket) -> VlcResult<Vec<u8>> {
    let algo = DigestAlgo::from_id(sig.digest_algo).ok_or_else(|| {
        VlcError::Unsupported(format!("unsupported digest algorithm {}", sig.digest_algo))
    })?;
    let mut hd = HasherState::new(algo);

    if sig.sig_type == TEXT_SIGNATURE {
        let bytes = text.as_bytes();
        let mut pos = 0usize;
        while pos < bytes.len() {
            let line_len = bytes[pos..]
                .iter()
                .position(|&b| b == b'\r' || b == b'\n')
                .unwrap_or(bytes.len() - pos);
            if line_len > 0 {
                hd.update(&bytes[pos..pos + line_len]);
                pos += line_len;
            }
            hd.putc(b'\r');
            hd.putc(b'\n');
            if pos < bytes.len() && bytes[pos] == b'\r' {
                pos += 1;
            }
            if pos < bytes.len() && bytes[pos] == b'\n' {
                pos += 1;
            }
        }
    } else {
        hd.update(text.as_bytes());
    }

    hash_finish(hd, sig)
}

/// Computes the OpenPGP hash over a binary file (`hash_from_file`).
pub fn hash_from_file(path: &Path, sig: &SignaturePacket) -> VlcResult<Vec<u8>> {
    let algo = DigestAlgo::from_id(sig.digest_algo).ok_or_else(|| {
        VlcError::Unsupported(format!("unsupported digest algorithm {}", sig.digest_algo))
    })?;
    let mut file = File::open(path).map_err(|e| VlcError::Io(e.to_string()))?;
    let mut hd = HasherState::new(algo);
    let mut buf = [0u8; 4096];

    loop {
        let read = file.read(&mut buf).map_err(|e| VlcError::Io(e.to_string()))?;
        if read == 0 {
            break;
        }
        hd.update(&buf[..read]);
    }

    hash_finish(hd, sig)
}

/// Computes the OpenPGP certification hash over a public key + User ID (`hash_from_public_key`).
pub fn hash_from_public_key(pkey: &PublicKey) -> VlcResult<Vec<u8>> {
    if pkey.sig.version != 4 {
        return Err(VlcError::Unsupported(
            "public key signature must be version 4".into(),
        ));
    }

    if pkey.sig.sig_type < GENERIC_KEY_SIGNATURE || pkey.sig.sig_type > POSITIVE_KEY_SIGNATURE {
        return Err(VlcError::Generic(format!(
            "invalid public key certification type 0x{:02x}",
            pkey.sig.sig_type
        )));
    }

    let username = pkey
        .username
        .as_deref()
        .ok_or_else(|| VlcError::Generic("public key missing user ID".into()))?;

    let algo = DigestAlgo::from_id(pkey.sig.digest_algo).ok_or_else(|| {
        VlcError::Unsupported(format!(
            "unsupported digest algorithm {}",
            pkey.sig.digest_algo
        ))
    })?;

    let size: usize = match (&pkey.key.algo, &pkey.key.sig) {
        (&GCRY_PK_DSA, PublicKeyMaterial::Dsa { p, q, g, y }) => {
            6 + 2 * 4 + mpi_len(p)? + mpi_len(g)? + mpi_len(q)? + mpi_len(y)?
        }
        (&GCRY_PK_RSA, PublicKeyMaterial::Rsa { n, e }) => {
            6 + 2 * 2 + mpi_len(n)? + mpi_len(e)?
        }
        _ => {
            return Err(VlcError::Unsupported(format!(
                "unsupported public key algorithm {}",
                pkey.key.algo
            )));
        }
    };

    let size_u16 = u16::try_from(size)
        .map_err(|_| VlcError::Generic("public key packet size exceeds u16".into()))?;
    let ulen = u32::try_from(username.len())
        .map_err(|_| VlcError::Generic("user ID length exceeds u32".into()))?;

    let mut hd = HasherState::new(algo);
    hd.putc(0x99);
    hd.update(&size_u16.to_be_bytes());

    hd.putc(pkey.key.version);
    hd.update(&pkey.key.timestamp);
    hd.putc(pkey.key.algo);

    match &pkey.key.sig {
        PublicKeyMaterial::Dsa { p, q, g, y } => {
            hd.update(p);
            hd.update(q);
            hd.update(g);
            hd.update(y);
        }
        PublicKeyMaterial::Rsa { n, e } => {
            hd.update(n);
            hd.update(e);
        }
    }

    hd.putc(0xb4);
    hd.update(&ulen.to_be_bytes());
    hd.update(username.as_bytes());

    let hash = hash_finish(hd, &pkey.sig)?;
    if hash.len() < 2
        || hash[0] != pkey.sig.hash_verification[0]
        || hash[1] != pkey.sig.hash_verification[1]
    {
        return Err(VlcError::Generic(
            "public key hash verification prefix mismatch".into(),
        ));
    }

    Ok(hash)
}

// =============================================================================
// Pure-Rust BigUint Arithmetic for RSA & DSA Verification
// =============================================================================

#[derive(Clone, Eq, PartialEq, Debug)]
struct BigUint {
    /// Little-endian 32-bit limbs (least significant limb at index 0).
    limbs: Vec<u32>,
}

impl BigUint {
    fn zero() -> Self {
        Self { limbs: Vec::new() }
    }

    fn one() -> Self {
        Self { limbs: vec![1] }
    }

    fn trim(&mut self) {
        while self.limbs.last() == Some(&0) {
            self.limbs.pop();
        }
    }

    fn is_zero(&self) -> bool {
        self.limbs.is_empty()
    }

    fn is_one(&self) -> bool {
        self.limbs.len() == 1 && self.limbs[0] == 1
    }

    fn from_be_bytes(bytes: &[u8]) -> Self {
        let mut start = 0usize;
        while start < bytes.len() && bytes[start] == 0 {
            start += 1;
        }
        let sig = &bytes[start..];
        if sig.is_empty() {
            return Self::zero();
        }
        let mut limbs = Vec::with_capacity(sig.len().div_ceil(4));
        let mut end = sig.len();
        while end > 0 {
            let chunk_start = end.saturating_sub(4);
            let mut buf = [0u8; 4];
            let chunk = &sig[chunk_start..end];
            buf[4 - chunk.len()..].copy_from_slice(chunk);
            limbs.push(u32::from_be_bytes(buf));
            end = chunk_start;
        }
        let mut out = Self { limbs };
        out.trim();
        out
    }

    fn to_be_bytes_padded(&self, len: usize) -> Option<Vec<u8>> {
        let mut raw = Vec::with_capacity(self.limbs.len() * 4);
        for &limb in self.limbs.iter().rev() {
            raw.extend_from_slice(&limb.to_be_bytes());
        }
        let first_nz = raw.iter().position(|&b| b != 0).unwrap_or(raw.len());
        let minimal = &raw[first_nz..];
        if minimal.len() > len {
            return None;
        }
        let mut out = vec![0u8; len];
        out[len - minimal.len()..].copy_from_slice(minimal);
        Some(out)
    }

    fn bit_len(&self) -> usize {
        match self.limbs.last() {
            None => 0,
            Some(&top) => (self.limbs.len() - 1) * 32 + (32 - top.leading_zeros() as usize),
        }
    }

    fn get_bit(&self, idx: usize) -> bool {
        let word = idx / 32;
        let bit = idx % 32;
        if word >= self.limbs.len() {
            false
        } else {
            ((self.limbs[word] >> bit) & 1) != 0
        }
    }

    fn set_bit(&mut self, idx: usize) {
        let word = idx / 32;
        let bit = idx % 32;
        if word >= self.limbs.len() {
            self.limbs.resize(word + 1, 0);
        }
        self.limbs[word] |= 1u32 << bit;
    }

    fn shl1_add_bit(&mut self, bit: bool) {
        let mut carry = u32::from(bit);
        for limb in &mut self.limbs {
            let next_carry = *limb >> 31;
            *limb = (*limb << 1) | carry;
            carry = next_carry;
        }
        if carry != 0 {
            self.limbs.push(carry);
        }
    }

    fn cmp_val(&self, other: &Self) -> Ordering {
        if self.limbs.len() != other.limbs.len() {
            return self.limbs.len().cmp(&other.limbs.len());
        }
        for i in (0..self.limbs.len()).rev() {
            match self.limbs[i].cmp(&other.limbs[i]) {
                Ordering::Equal => continue,
                ord => return ord,
            }
        }
        Ordering::Equal
    }

    fn add(&self, other: &Self) -> Self {
        let max_len = self.limbs.len().max(other.limbs.len());
        let mut out = Vec::with_capacity(max_len + 1);
        let mut carry = 0u64;
        for i in 0..max_len {
            let a = self.limbs.get(i).copied().unwrap_or(0) as u64;
            let b = other.limbs.get(i).copied().unwrap_or(0) as u64;
            let sum = a + b + carry;
            out.push(sum as u32);
            carry = sum >> 32;
        }
        if carry != 0 {
            out.push(carry as u32);
        }
        let mut res = Self { limbs: out };
        res.trim();
        res
    }

    fn sub(&self, other: &Self) -> Option<Self> {
        if self.cmp_val(other) == Ordering::Less {
            return None;
        }
        let mut out = Vec::with_capacity(self.limbs.len());
        let mut borrow = 0i64;
        for i in 0..self.limbs.len() {
            let a = self.limbs[i] as i64;
            let b = other.limbs.get(i).copied().unwrap_or(0) as i64;
            let mut diff = a - b - borrow;
            if diff < 0 {
                diff += 1i64 << 32;
                borrow = 1;
            } else {
                borrow = 0;
            }
            out.push(diff as u32);
        }
        let mut res = Self { limbs: out };
        res.trim();
        Some(res)
    }

    fn sub_assign(&mut self, other: &Self) {
        let mut borrow = 0i64;
        for i in 0..self.limbs.len() {
            let a = self.limbs[i] as i64;
            let b = other.limbs.get(i).copied().unwrap_or(0) as i64;
            let mut diff = a - b - borrow;
            if diff < 0 {
                diff += 1i64 << 32;
                borrow = 1;
            } else {
                borrow = 0;
            }
            self.limbs[i] = diff as u32;
        }
        self.trim();
    }

    fn mul(&self, other: &Self) -> Self {
        if self.is_zero() || other.is_zero() {
            return Self::zero();
        }
        let mut out = vec![0u32; self.limbs.len() + other.limbs.len()];
        for (i, &a) in self.limbs.iter().enumerate() {
            let mut carry = 0u64;
            for (j, &b) in other.limbs.iter().enumerate() {
                let prod = (a as u64) * (b as u64) + (out[i + j] as u64) + carry;
                out[i + j] = prod as u32;
                carry = prod >> 32;
            }
            out[i + other.limbs.len()] = out[i + other.limbs.len()].wrapping_add(carry as u32);
        }
        let mut res = Self { limbs: out };
        res.trim();
        res
    }

    fn div_rem(&self, divisor: &Self) -> VlcResult<(Self, Self)> {
        if divisor.is_zero() {
            return Err(VlcError::Generic("division by zero".into()));
        }
        match self.cmp_val(divisor) {
            Ordering::Less => return Ok((Self::zero(), self.clone())),
            Ordering::Equal => return Ok((Self::one(), Self::zero())),
            Ordering::Greater => {}
        }

        let mut q = Self::zero();
        let mut r = Self::zero();
        let bits = self.bit_len();
        for idx in (0..bits).rev() {
            r.shl1_add_bit(self.get_bit(idx));
            if r.cmp_val(divisor) != Ordering::Less {
                r.sub_assign(divisor);
                q.set_bit(idx);
            }
        }
        q.trim();
        r.trim();
        Ok((q, r))
    }

    fn rem(&self, modulus: &Self) -> VlcResult<Self> {
        Ok(self.div_rem(modulus)?.1)
    }

    fn mod_mul(&self, other: &Self, modulus: &Self) -> VlcResult<Self> {
        self.mul(other).rem(modulus)
    }

    fn mod_pow(&self, exp: &Self, modulus: &Self) -> VlcResult<Self> {
        if modulus.is_zero() || modulus.is_one() {
            return Err(VlcError::Generic("invalid RSA/DSA modulus".into()));
        }
        let mut result = Self::one();
        let mut base = self.rem(modulus)?;
        let bits = exp.bit_len();
        for idx in 0..bits {
            if exp.get_bit(idx) {
                result = result.mod_mul(&base, modulus)?;
            }
            if idx + 1 < bits {
                base = base.mod_mul(&base, modulus)?;
            }
        }
        Ok(result)
    }

    fn mod_inv(&self, modulus: &Self) -> VlcResult<Option<Self>> {
        if modulus.is_zero() || modulus.is_one() {
            return Err(VlcError::Generic("invalid modulus for inverse".into()));
        }
        let mut old_r = modulus.clone();
        let mut r = self.rem(modulus)?;
        let mut old_t = SignedBig::zero();
        let mut t = SignedBig::one();

        while !r.is_zero() {
            let (q, rem) = old_r.div_rem(&r)?;
            old_r = r;
            r = rem;

            let qt = t.mul_uint(&q);
            let next_t = old_t.sub(&qt);
            old_t = t;
            t = next_t;
        }

        if !old_r.is_one() {
            return Ok(None);
        }

        if old_t.neg {
            let rem = old_t.mag.rem(modulus)?;
            if rem.is_zero() {
                Ok(Some(Self::zero()))
            } else {
                Ok(modulus.sub(&rem))
            }
        } else {
            Ok(Some(old_t.mag.rem(modulus)?))
        }
    }
}

#[derive(Clone)]
struct SignedBig {
    mag: BigUint,
    neg: bool,
}

impl SignedBig {
    fn zero() -> Self {
        Self {
            mag: BigUint::zero(),
            neg: false,
        }
    }

    fn one() -> Self {
        Self {
            mag: BigUint::one(),
            neg: false,
        }
    }

    fn normalized(mag: BigUint, neg: bool) -> Self {
        if mag.is_zero() {
            Self::zero()
        } else {
            Self { mag, neg }
        }
    }

    fn add(&self, other: &Self) -> Self {
        if self.neg == other.neg {
            Self::normalized(self.mag.add(&other.mag), self.neg)
        } else if self.mag.cmp_val(&other.mag) != Ordering::Less {
            Self::normalized(self.mag.sub(&other.mag).unwrap_or_else(BigUint::zero), self.neg)
        } else {
            Self::normalized(
                other.mag.sub(&self.mag).unwrap_or_else(BigUint::zero),
                other.neg,
            )
        }
    }

    fn sub(&self, other: &Self) -> Self {
        let neg_other = Self::normalized(other.mag.clone(), !other.neg);
        self.add(&neg_other)
    }

    fn mul_uint(&self, other: &BigUint) -> Self {
        Self::normalized(self.mag.mul(other), self.neg)
    }
}

// =============================================================================
// Signature Verification (`rsa_pkcs1_encode_sig`, `verify_signature`)
// =============================================================================

/// Builds an EMSA-PKCS1-v1_5 encoded signature block (`rsa_pkcs1_encode_sig`).
pub fn rsa_pkcs1_encode_sig(size: usize, hash: &[u8], algo_id: u8) -> VlcResult<Vec<u8>> {
    let algo = DigestAlgo::from_id(algo_id)
        .ok_or_else(|| VlcError::Unsupported(format!("unsupported digest algorithm {algo_id}")))?;
    let asn = algo.pkcs1_asn1_oid();
    let hashlen = algo.digest_len();

    if hash.len() < hashlen {
        return Err(VlcError::InvalidArg("hash slice shorter than digest".into()));
    }
    if hashlen + asn.len() + 4 > size {
        return Err(VlcError::Generic(
            "RSA modulus too small for PKCS#1 v1.5 encoding".into(),
        ));
    }

    let pad = size - hashlen - asn.len() - 3;
    let mut frame = Vec::with_capacity(size);
    frame.push(0x00);
    frame.push(0x01);
    frame.resize(2 + pad, 0xff);
    frame.push(0x00);
    frame.extend_from_slice(asn);
    frame.extend_from_slice(&hash[..hashlen]);
    Ok(frame)
}

fn verify_signature_rsa(
    sign: &SignaturePacket,
    key: &PublicKeyPacket,
    hash: &[u8],
) -> VlcResult<()> {
    let (n_mpi, e_mpi) = match &key.sig {
        PublicKeyMaterial::Rsa { n, e } => (n, e),
        _ => return Err(VlcError::Generic("expected RSA public key".into())),
    };
    let s_mpi = match &sign.algo_specific {
        SignatureAlgoData::Rsa { s } => s,
        _ => return Err(VlcError::Generic("expected RSA signature".into())),
    };

    let i_n_len = mpi_len(n_mpi)?;
    let _i_e_len = mpi_len(e_mpi)?;
    let _i_s_len = mpi_len(s_mpi)?;

    let n = BigUint::from_be_bytes(&n_mpi[2..]);
    let e = BigUint::from_be_bytes(&e_mpi[2..]);
    let s = BigUint::from_be_bytes(&s_mpi[2..]);

    if n.is_zero() || e.is_zero() || s.cmp_val(&n) != Ordering::Less {
        return Err(VlcError::Generic("invalid RSA parameters or signature".into()));
    }

    let encoded = rsa_pkcs1_encode_sig(i_n_len, hash, sign.digest_algo)?;
    let m = s.mod_pow(&e, &n)?;
    let m_bytes = m
        .to_be_bytes_padded(i_n_len)
        .ok_or_else(|| VlcError::Generic("RSA decrypted representative overflow".into()))?;

    if m_bytes == encoded {
        Ok(())
    } else {
        Err(VlcError::Generic("RSA signature verification failed".into()))
    }
}

fn verify_signature_dsa(
    sign: &SignaturePacket,
    key: &PublicKeyPacket,
    hash: &[u8],
) -> VlcResult<()> {
    let (p_mpi, q_mpi, g_mpi, y_mpi) = match &key.sig {
        PublicKeyMaterial::Dsa { p, q, g, y } => (p, q, g, y),
        _ => return Err(VlcError::Generic("expected DSA public key".into())),
    };
    let (r_mpi, s_mpi) = match &sign.algo_specific {
        SignatureAlgoData::Dsa { r, s } => (r, s),
        _ => return Err(VlcError::Generic("expected DSA signature".into())),
    };

    let i_q_len = mpi_len(q_mpi)?;
    let p = BigUint::from_be_bytes(&p_mpi[2..]);
    let q = BigUint::from_be_bytes(&q_mpi[2..]);
    let g = BigUint::from_be_bytes(&g_mpi[2..]);
    let y = BigUint::from_be_bytes(&y_mpi[2..]);
    let r = BigUint::from_be_bytes(&r_mpi[2..]);
    let s = BigUint::from_be_bytes(&s_mpi[2..]);

    if p.is_zero()
        || q.is_zero()
        || r.is_zero()
        || s.is_zero()
        || r.cmp_val(&q) != Ordering::Less
        || s.cmp_val(&q) != Ordering::Less
    {
        return Err(VlcError::Generic("invalid DSA signature bounds".into()));
    }

    let algo = DigestAlgo::from_id(sign.digest_algo).ok_or_else(|| {
        VlcError::Unsupported(format!(
            "unsupported digest algorithm {}",
            sign.digest_algo
        ))
    })?;
    let mut hash_len = algo.digest_len();
    if hash_len > i_q_len {
        hash_len = i_q_len;
    }
    if hash.len() < hash_len {
        return Err(VlcError::InvalidArg("hash slice shorter than expected".into()));
    }
    let z = BigUint::from_be_bytes(&hash[..hash_len]);

    let w = s
        .mod_inv(&q)?
        .ok_or_else(|| VlcError::Generic("DSA s has no modular inverse mod q".into()))?;
    let u1 = z.mod_mul(&w, &q)?;
    let u2 = r.mod_mul(&w, &q)?;

    let gu1 = g.mod_pow(&u1, &p)?;
    let yu2 = y.mod_pow(&u2, &p)?;
    let v = gu1.mod_mul(&yu2, &p)?.rem(&q)?;

    if v == r {
        Ok(())
    } else {
        Err(VlcError::Generic("DSA signature verification failed".into()))
    }
}

/// Verifies an OpenPGP RSA or DSA signature over `hash` (`verify_signature`).
pub fn verify_signature(
    sign: &SignaturePacket,
    key: &PublicKeyPacket,
    hash: &[u8],
) -> VlcResult<()> {
    if sign.public_key_algo != key.algo {
        return Err(VlcError::Generic(
            "signature and public key algorithms do not match".into(),
        ));
    }

    match sign.public_key_algo {
        GCRY_PK_DSA => verify_signature_dsa(sign, key, hash),
        GCRY_PK_RSA => verify_signature_rsa(sign, key, hash),
        algo => Err(VlcError::Unsupported(format!(
            "unsupported public key algorithm {algo}"
        ))),
    }
}

// =============================================================================
// Download helpers (`download_key`, `download_signature`)
// =============================================================================

/// Formats the VideoLAN public key URL for an 8-byte key ID.
pub fn videolan_key_url(longid: &[u8; 8]) -> String {
    format!(
        "https://download.videolan.org/pub/keys/{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}.asc",
        longid[0], longid[1], longid[2], longid[3], longid[4], longid[5], longid[6], longid[7]
    )
}

/// Formats the `.asc` signature URL for a given file/manifest URL.
pub fn signature_url(url: &str) -> String {
    format!("{url}.asc")
}

/// Downloads and parses a VideoLAN OpenPGP public key (`download_key`).
pub fn download_key(
    source: &dyn UpdateStreamSource,
    longid: &[u8; 8],
    sig_issuer: Option<&[u8; 8]>,
) -> VlcResult<PublicKey> {
    let url = videolan_key_url(longid);
    let data = source.fetch_url(&url)?;
    if data.len() > i32::MAX as usize {
        return Err(VlcError::Generic("downloaded key exceeds INT_MAX".into()));
    }

    let mut pkey = parse_public_key(&data, sig_issuer)?;
    pkey.longid = *longid;
    Ok(pkey)
}

/// Downloads, unarmors (if ASCII), and parses an OpenPGP signature (`download_signature`).
pub fn download_signature(
    source: &dyn UpdateStreamSource,
    url: &str,
) -> VlcResult<SignaturePacket> {
    let sig_url = signature_url(url);
    let raw = source.fetch_url(&sig_url)?;
    if raw.is_empty() || raw.len() > i32::MAX as usize {
        return Err(VlcError::Generic("invalid signature stream size".into()));
    }

    let owned_unarmored;
    let buf: &[u8] = if raw[0] < 0x80 {
        owned_unarmored = pgp_unarmor(&raw)?;
        if owned_unarmored.len() < 2 {
            return Err(VlcError::Generic("unarmored signature too short".into()));
        }
        &owned_unarmored
    } else {
        &raw
    };

    if packet_type(buf[0]) != SIGNATURE_PACKET {
        return Err(VlcError::Generic(format!(
            "not a signature packet: 0x{:02x}",
            buf[0]
        )));
    }

    let header_len = packet_header_len(buf[0]);
    if (header_len != 1 && header_len != 2 && header_len != 4) || header_len + 1 > buf.len() {
        return Err(VlcError::Generic("invalid signature packet header".into()));
    }

    let len = scalar_number(&buf[1..1 + header_len], header_len)? as usize;
    if len + header_len + 1 != buf.len() {
        return Err(VlcError::Generic("invalid signature packet length".into()));
    }

    let sig = parse_signature_packet(&buf[1 + header_len..])?;
    if sig.sig_type != BINARY_SIGNATURE && sig.sig_type != TEXT_SIGNATURE {
        return Err(VlcError::Generic(format!(
            "invalid signature type: 0x{:02x}",
            sig.sig_type
        )));
    }

    Ok(sig)
}

// =============================================================================
// Unit Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn b64_encode(input: &[u8]) -> String {
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        let mut i = 0usize;
        while i < input.len() {
            let b0 = input[i];
            let b1 = if i + 1 < input.len() { input[i + 1] } else { 0 };
            let b2 = if i + 2 < input.len() { input[i + 2] } else { 0 };
            out.push(TABLE[(b0 >> 2) as usize] as char);
            out.push(TABLE[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
            if i + 1 < input.len() {
                out.push(TABLE[(((b1 & 0x0f) << 2) | (b2 >> 6)) as usize] as char);
            } else {
                out.push('=');
            }
            if i + 2 < input.len() {
                out.push(TABLE[(b2 & 0x3f) as usize] as char);
            } else {
                out.push('=');
            }
            i += 3;
        }
        out
    }

    fn armor_block(label: &str, binary: &[u8]) -> Vec<u8> {
        let crc = crc_octets(binary);
        let crc_bytes = [
            ((crc >> 16) & 0xff) as u8,
            ((crc >> 8) & 0xff) as u8,
            (crc & 0xff) as u8,
        ];
        format!(
            "-----BEGIN PGP {label}-----\r\nVersion: Test\r\n\r\n{}\r\n={}\r\n-----END PGP {label}-----\r\n",
            b64_encode(binary),
            b64_encode(&crc_bytes)
        )
        .into_bytes()
    }

    fn make_mpi(bytes: &[u8]) -> Vec<u8> {
        let first_nz = bytes.iter().position(|&b| b != 0).unwrap_or(bytes.len());
        let sig = &bytes[first_nz..];
        let bits = if sig.is_empty() {
            0u16
        } else {
            ((sig.len() - 1) * 8 + (8 - sig[0].leading_zeros() as usize)) as u16
        };
        let mut out = Vec::with_capacity(2 + sig.len());
        out.extend_from_slice(&bits.to_be_bytes());
        out.extend_from_slice(sig);
        out
    }

    fn wrap_old_packet(ptype: u8, payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        if payload.len() < 256 {
            out.push(0x80 | ((ptype & 0x0f) << 2));
            out.push(payload.len() as u8);
        } else {
            out.push(0x80 | ((ptype & 0x0f) << 2) | 0x01);
            out.extend_from_slice(&(payload.len() as u16).to_be_bytes());
        }
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn test_packet_headers_crc24_and_armor() {
        let tag = 0x89u8; // old format, packet type 2 (signature), length-type 1 (2-byte len)
        assert_eq!(packet_type(tag), SIGNATURE_PACKET);
        assert_eq!(packet_header_len(tag), 2);
        assert_eq!(scalar_number(&[0x01, 0x04], 2).unwrap(), 260);
        assert_eq!(mpi_len(&[0x00, 0x09, 0x01, 0x00]).unwrap(), 2);

        let payload = b"hello openpgp armor";
        let armored = armor_block("SIGNATURE", payload);
        let decoded = pgp_unarmor(&armored).unwrap();
        assert_eq!(decoded, payload);

        let mut corrupted = armored.clone();
        let last_eq = corrupted.iter().rposition(|&b| b == b'=').unwrap();
        corrupted[last_eq + 1] = if corrupted[last_eq + 1] == b'A' {
            b'B'
        } else {
            b'A'
        };
        assert!(pgp_unarmor(&corrupted).is_err());
    }

    #[test]
    fn test_hashes_and_text_crlf_normalization() {
        // Known NIST vectors for SHA-1, SHA-256, MD5 via HasherState
        let mut s256 = HasherState::new(DigestAlgo::Sha256);
        s256.update(b"abc");
        assert_eq!(
            s256.finalize(),
            [
                0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae,
                0x22, 0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61,
                0xf2, 0x00, 0x15, 0xad
            ]
        );

        let mut s1 = HasherState::new(DigestAlgo::Sha1);
        s1.update(b"abc");
        assert_eq!(
            s1.finalize(),
            [
                0xa9, 0x99, 0x3e, 0x36, 0x47, 0x06, 0x81, 0x6a, 0xba, 0x3e, 0x25, 0x71, 0x78, 0x50,
                0xc2, 0x6c, 0x9c, 0xd0, 0xd8, 0x9d
            ]
        );

        let mut md5 = HasherState::new(DigestAlgo::Md5);
        md5.update(b"abc");
        assert_eq!(
            md5.finalize(),
            [
                0x90, 0x01, 0x50, 0x98, 0x3c, 0xd2, 0x4f, 0xb0, 0xd6, 0x96, 0x3f, 0x7d, 0x28, 0xe1,
                0x7f, 0x72
            ]
        );

        // TEXT_SIGNATURE normalizes LF/CRLF identically
        let v3_text_sig = SignaturePacket {
            version: 3,
            sig_type: TEXT_SIGNATURE,
            public_key_algo: GCRY_PK_RSA,
            digest_algo: GCRY_MD_SHA256,
            specific: SignatureSpecific::V3 {
                hashed_data_len: 5,
                timestamp: [0x50, 0x00, 0x00, 0x01],
            },
            ..Default::default()
        };
        let h_lf = hash_from_text("line1\nline2", &v3_text_sig).unwrap();
        let h_crlf = hash_from_text("line1\r\nline2\r\n", &v3_text_sig).unwrap();
        assert_eq!(h_lf, h_crlf);
    }

    #[test]
    fn test_rsa_parse_and_verify_signature() {
        // Construct a real 319-bit RSA keypair using two proven primes:
        // p = 2^192 - 2^64 - 1 (NIST P-192 prime)
        // q = 2^127 - 1 (Mersenne prime M_127)
        let p = BigUint::from_be_bytes(&[
            0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
            0xff, 0xfe, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
        ]);
        let q = BigUint::from_be_bytes(&[
            0x7f, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
            0xff, 0xff,
        ]);
        let n = p.mul(&q);
        let p1 = p.sub(&BigUint::one()).unwrap();
        let q1 = q.sub(&BigUint::one()).unwrap();
        let phi = p1.mul(&q1);
        let e = BigUint::from_be_bytes(&[0x01, 0x00, 0x01]); // 65537
        let d = e.mod_inv(&phi).unwrap().unwrap();

        let n_bytes = n.to_be_bytes_padded(40).unwrap();
        let n_mpi = make_mpi(&n_bytes);
        let e_mpi = make_mpi(&[0x01, 0x00, 0x01]);

        let mut pk_payload = vec![4u8, 0x60, 0x00, 0x00, 0x01, GCRY_PK_RSA];
        pk_payload.extend_from_slice(&n_mpi);
        pk_payload.extend_from_slice(&e_mpi);

        let issuer = [0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88];
        let mut unhashed = Vec::new();
        unhashed.push(9); // subpacket len
        unhashed.push(ISSUER_SUBPACKET);
        unhashed.extend_from_slice(&issuer);

        let mut sig_prefix = vec![4u8, BINARY_SIGNATURE, GCRY_PK_RSA, GCRY_MD_MD5];
        sig_prefix.extend_from_slice(&0u16.to_be_bytes());
        sig_prefix.extend_from_slice(&(unhashed.len() as u16).to_be_bytes());
        sig_prefix.extend_from_slice(&unhashed);

        // Build partial signature to compute hash_from_text
        let mut partial_sig = sig_prefix.clone();
        partial_sig.extend_from_slice(&[0x00, 0x00]); // placeholder hash_verification
        partial_sig.extend_from_slice(&make_mpi(&[0x01]));
        let parsed_partial = parse_signature_packet(&partial_sig).unwrap();
        let digest = hash_from_text("vlc-update-payload", &parsed_partial).unwrap();

        // Sign EMSA-PKCS1-v1_5 block: s = m^d mod n
        let encoded =
            rsa_pkcs1_encode_sig(mpi_len(&n_mpi).unwrap(), &digest, GCRY_MD_MD5).unwrap();
        let m_big = BigUint::from_be_bytes(&encoded);
        let s_big = m_big.mod_pow(&d, &n).unwrap();
        let s_mpi = make_mpi(&s_big.to_be_bytes_padded(40).unwrap());

        let mut sig_payload = sig_prefix;
        sig_payload.extend_from_slice(&[digest[0], digest[1]]);
        sig_payload.extend_from_slice(&s_mpi);

        let mut key_blob = Vec::new();
        key_blob.extend_from_slice(&wrap_old_packet(PUBLIC_KEY_PACKET, &pk_payload));
        key_blob.extend_from_slice(&wrap_old_packet(USER_ID_PACKET, b"VLC Test <test@videolan.org>"));
        key_blob.extend_from_slice(&wrap_old_packet(SIGNATURE_PACKET, &sig_payload));

        let parsed_key = parse_public_key(&key_blob, Some(&issuer)).unwrap();
        assert_eq!(parsed_key.username.as_deref(), Some("VLC Test <test@videolan.org>"));
        assert!(verify_signature(&parsed_key.sig, &parsed_key.key, &digest).is_ok());

        let mut bad_digest = digest.clone();
        bad_digest[0] ^= 0xff;
        assert!(verify_signature(&parsed_key.sig, &parsed_key.key, &bad_digest).is_err());
    }

    #[test]
    fn test_dsa_verify_and_key_certification_hash() {
        // Small textbook-valid DSA group: q = 101, p = 7879 (78 * 101 + 1), h = 2 -> g = 2^78 mod 7879
        let p = BigUint::from_be_bytes(&7879u16.to_be_bytes());
        let q = BigUint::from_be_bytes(&101u16.to_be_bytes());
        let g = BigUint::from_be_bytes(&2u16.to_be_bytes())
            .mod_pow(&BigUint::from_be_bytes(&78u16.to_be_bytes()), &p)
            .unwrap();
        let x = BigUint::from_be_bytes(&[17]); // private key
        let y = g.mod_pow(&x, &p).unwrap();

        let key = PublicKeyPacket {
            version: 4,
            timestamp: [0x50, 0x00, 0x00, 0x00],
            algo: GCRY_PK_DSA,
            sig: PublicKeyMaterial::Dsa {
                p: make_mpi(&p.to_be_bytes_padded(2).unwrap()),
                q: make_mpi(&q.to_be_bytes_padded(1).unwrap()),
                g: make_mpi(&g.to_be_bytes_padded(2).unwrap()),
                y: make_mpi(&y.to_be_bytes_padded(2).unwrap()),
            },
        };

        let mut pkey = PublicKey {
            longid: [1, 2, 3, 4, 5, 6, 7, 8],
            username: Some("DSA User".to_string()),
            key: key.clone(),
            sig: SignaturePacket {
                version: 4,
                sig_type: POSITIVE_KEY_SIGNATURE,
                public_key_algo: GCRY_PK_DSA,
                digest_algo: GCRY_MD_SHA1,
                hash_verification: [0, 0],
                issuer_longid: [1, 2, 3, 4, 5, 6, 7, 8],
                specific: SignatureSpecific::V4 {
                    hashed_data_len: [0, 0],
                    hashed_data: Vec::new(),
                    unhashed_data_len: [0, 0],
                    unhashed_data: Vec::new(),
                },
                algo_specific: SignatureAlgoData::Dsa {
                    r: make_mpi(&[1]),
                    s: make_mpi(&[1]),
                },
            },
        };

        // Compute certification hash prefix and populate hash_verification
        let probe_hash = {
            // Temporarily bypass prefix check by reading the first 2 bytes from hash_from_text-style calculation
            let mut hd = HasherState::new(DigestAlgo::Sha1);
            let p_l = mpi_len(match &key.sig { PublicKeyMaterial::Dsa { p, .. } => p, _ => unreachable!() }).unwrap();
            let q_l = mpi_len(match &key.sig { PublicKeyMaterial::Dsa { q, .. } => q, _ => unreachable!() }).unwrap();
            let g_l = mpi_len(match &key.sig { PublicKeyMaterial::Dsa { g, .. } => g, _ => unreachable!() }).unwrap();
            let y_l = mpi_len(match &key.sig { PublicKeyMaterial::Dsa { y, .. } => y, _ => unreachable!() }).unwrap();
            let size = 6 + 8 + p_l + q_l + g_l + y_l;
            hd.putc(0x99);
            hd.update(&(size as u16).to_be_bytes());
            hd.putc(key.version);
            hd.update(&key.timestamp);
            hd.putc(key.algo);
            if let PublicKeyMaterial::Dsa { p, q, g, y } = &key.sig {
                hd.update(p);
                hd.update(q);
                hd.update(g);
                hd.update(y);
            }
            hd.putc(0xb4);
            hd.update(&(8u32).to_be_bytes());
            hd.update(b"DSA User");
            hash_finish(hd, &pkey.sig).unwrap()
        };
        pkey.sig.hash_verification = [probe_hash[0], probe_hash[1]];
        let cert_hash = hash_from_public_key(&pkey).unwrap();
        assert_eq!(cert_hash, probe_hash);

        // Sign cert_hash[..1] (since q is 1 byte) with first k producing non-zero (r, s)
        let z = BigUint::from_be_bytes(&cert_hash[..1]);
        let mut sig_pair = None;
        for k_val in 2u8..100 {
            let k = BigUint::from_be_bytes(&[k_val]);
            let r_cand = g.mod_pow(&k, &p).unwrap().rem(&q).unwrap();
            if r_cand.is_zero() {
                continue;
            }
            let k_inv = k.mod_inv(&q).unwrap().unwrap();
            let xr = x.mod_mul(&r_cand, &q).unwrap();
            let s_cand = k_inv.mod_mul(&z.add(&xr), &q).unwrap();
            if !s_cand.is_zero() {
                sig_pair = Some((r_cand, s_cand));
                break;
            }
        }
        let (r, s) = sig_pair.unwrap();

        pkey.sig.algo_specific = SignatureAlgoData::Dsa {
            r: make_mpi(&r.to_be_bytes_padded(1).unwrap()),
            s: make_mpi(&s.to_be_bytes_padded(1).unwrap()),
        };

        assert!(verify_signature(&pkey.sig, &pkey.key, &cert_hash).is_ok());
    }

    #[test]
    fn test_download_key_and_signature_mock_stream() {
        struct MockSource {
            key_url: String,
            key_bytes: Vec<u8>,
            sig_url: String,
            sig_bytes: Vec<u8>,
        }
        impl UpdateStreamSource for MockSource {
            fn fetch_url(&self, url: &str) -> VlcResult<Vec<u8>> {
                if url == self.key_url {
                    Ok(self.key_bytes.clone())
                } else if url == self.sig_url {
                    Ok(self.sig_bytes.clone())
                } else {
                    Err(VlcError::NotFound(url.to_string()))
                }
            }
        }

        let longid = [0xDE, 0xAD, 0xBE, 0xEF, 0xCA, 0xFE, 0xBA, 0xBE];
        let pk_payload = {
            let mut v = vec![4u8, 0x60, 0, 0, 1, GCRY_PK_RSA];
            v.extend_from_slice(&make_mpi(&[0xab, 0xcd]));
            v.extend_from_slice(&make_mpi(&[0x01, 0x00, 0x01]));
            v
        };
        let mut key_bin = wrap_old_packet(PUBLIC_KEY_PACKET, &pk_payload);
        key_bin.extend_from_slice(&wrap_old_packet(USER_ID_PACKET, b"VideoLAN"));

        let mut sig_payload = vec![3u8, 5, BINARY_SIGNATURE, 0x60, 0, 0, 1];
        sig_payload.extend_from_slice(&longid);
        sig_payload.push(GCRY_PK_RSA);
        sig_payload.push(GCRY_MD_SHA256);
        sig_payload.extend_from_slice(&[0xaa, 0xbb]);
        sig_payload.extend_from_slice(&make_mpi(&[0x12, 0x34]));
        let sig_bin = wrap_old_packet(SIGNATURE_PACKET, &sig_payload);

        let src = MockSource {
            key_url: videolan_key_url(&longid),
            key_bytes: armor_block("PUBLIC KEY BLOCK", &key_bin),
            sig_url: signature_url("https://get.videolan.org/vlc.tar.xz"),
            sig_bytes: armor_block("SIGNATURE", &sig_bin),
        };

        assert_eq!(
            src.key_url,
            "https://download.videolan.org/pub/keys/DEADBEEFCAFEBABE.asc"
        );

        let pkey = download_key(&src, &longid, None).unwrap();
        assert_eq!(pkey.longid, longid);
        assert_eq!(pkey.username.as_deref(), Some("VideoLAN"));

        let sig = download_signature(&src, "https://get.videolan.org/vlc.tar.xz").unwrap();
        assert_eq!(sig.version, 3);
        assert_eq!(sig.sig_type, BINARY_SIGNATURE);
        assert_eq!(sig.issuer_longid, longid);
    }
}
