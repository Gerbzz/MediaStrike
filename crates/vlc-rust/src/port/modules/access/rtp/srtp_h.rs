//! Secure RTP (SRTP / SRTCP) session interface and pure-Rust engine.
//!
//! Pure-Rust port of `videolan/vlc` [`modules/access/rtp/srtp.h`].
//!
//! Upstream copyright and license provenance:
//! - Copyright © 2007 Rémi Denis-Courmont
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (`LGPL-2.1-or-later`) / GNU General Public License v2.0 or later
//!   (`GPL-2.0-or-later`).

use crate::prelude::*;

/// Do not encrypt SRTP packets.
pub const SRTP_UNENCRYPTED: u32 = 0x1;
/// Do not encrypt SRTCP packets.
pub const SRTCP_UNENCRYPTED: u32 = 0x2;
/// Authenticate only SRTCP packets (skip SRTP authentication).
pub const SRTP_UNAUTHENTICATED: u32 = 0x4;

/// Use Roll-over-Counter Carry (RCC) mode 1 (integrity protection only for ROC-carrying packets).
pub const SRTP_RCC_MODE1: u32 = 0x10;
/// Use Roll-over-Counter Carry (RCC) mode 2 (integrity protection for all packets).
pub const SRTP_RCC_MODE2: u32 = 0x20;
/// Use Roll-over-Counter Carry (RCC) mode 3 (no integrity protection; insecure).
pub const SRTP_RCC_MODE3: u32 = 0x30;

/// Bitmask for all valid SRTP session flags.
pub const SRTP_FLAGS_MASK: u32 = 0x37;

/// SRTP encryption algorithm constant: no encryption (MIKEY value).
pub const SRTP_ENCR_NULL: i32 = 0;
/// SRTP encryption algorithm constant: AES counter mode (MIKEY value).
pub const SRTP_ENCR_AES_CM: i32 = 1;
/// SRTP encryption algorithm constant: AES F8 mode (MIKEY value; not implemented).
pub const SRTP_ENCR_AES_F8: i32 = 2;

/// SRTP authentication algorithm constant: no authentication code (MIKEY value).
pub const SRTP_AUTH_NULL: i32 = 0;
/// SRTP authentication algorithm constant: HMAC-SHA1 (MIKEY value).
pub const SRTP_AUTH_HMAC_SHA1: i32 = 1;

/// SRTP pseudo-random function constant: AES counter mode (MIKEY value).
pub const SRTP_PRF_AES_CM: i32 = 0;

const SRTP_LABEL_RTP_ENCR: u8 = 0x00;
const SRTP_LABEL_RTP_AUTH: u8 = 0x01;
const SRTP_LABEL_RTP_SALT: u8 = 0x02;
const SRTP_LABEL_RTCP_ENCR: u8 = 0x03;
const SRTP_LABEL_RTCP_AUTH: u8 = 0x04;
const SRTP_LABEL_RTCP_SALT: u8 = 0x05;

const SHA1_DIGEST_LEN: usize = 20;
const SRTP_SALT_LEN: usize = 14;
const SRTP_SESSION_KEY_LEN: usize = 16;

/// SRTP encryption algorithms (ciphers); values match MIKEY.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SrtpEncr {
    /// No encryption (`SRTP_ENCR_NULL`).
    #[default]
    Null = SRTP_ENCR_NULL,
    /// AES counter mode (`SRTP_ENCR_AES_CM`).
    AesCm = SRTP_ENCR_AES_CM,
    /// AES F8 mode (`SRTP_ENCR_AES_F8`, not implemented).
    AesF8 = SRTP_ENCR_AES_F8,
}

impl SrtpEncr {
    /// Converts a raw MIKEY/C integer constant into [`SrtpEncr`].
    pub fn from_raw(value: i32) -> VlcResult<Self> {
        match value {
            SRTP_ENCR_NULL => Ok(Self::Null),
            SRTP_ENCR_AES_CM => Ok(Self::AesCm),
            SRTP_ENCR_AES_F8 => Ok(Self::AesF8),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown SRTP encryption algorithm: {value}"
            ))),
        }
    }
}

/// SRTP authentication algorithms; values match MIKEY.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SrtpAuth {
    /// No authentication code (`SRTP_AUTH_NULL`).
    #[default]
    Null = SRTP_AUTH_NULL,
    /// HMAC-SHA1 (`SRTP_AUTH_HMAC_SHA1`).
    HmacSha1 = SRTP_AUTH_HMAC_SHA1,
}

impl SrtpAuth {
    /// Converts a raw MIKEY/C integer constant into [`SrtpAuth`].
    pub fn from_raw(value: i32) -> VlcResult<Self> {
        match value {
            SRTP_AUTH_NULL => Ok(Self::Null),
            SRTP_AUTH_HMAC_SHA1 => Ok(Self::HmacSha1),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown SRTP authentication algorithm: {value}"
            ))),
        }
    }

    /// Maximum authentication tag length in bytes for this algorithm.
    pub const fn digest_len(self) -> usize {
        match self {
            Self::Null => 0,
            Self::HmacSha1 => SHA1_DIGEST_LEN,
        }
    }
}

/// SRTP pseudo-random functions; values match MIKEY.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SrtpPrf {
    /// AES counter mode (`SRTP_PRF_AES_CM`).
    #[default]
    AesCm = SRTP_PRF_AES_CM,
}

impl SrtpPrf {
    /// Converts a raw MIKEY/C integer constant into [`SrtpPrf`].
    pub fn from_raw(value: i32) -> VlcResult<Self> {
        match value {
            SRTP_PRF_AES_CM => Ok(Self::AesCm),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown SRTP pseudo-random function: {value}"
            ))),
        }
    }
}

/// C-style alias for [`SrtpSession`] matching `typedef struct srtp_session_t srtp_session_t;`.
#[allow(non_camel_case_types)]
pub type srtp_session_t = SrtpSession;

#[derive(Debug, Clone)]
enum CipherKey {
    Null,
    Aes(AesKey),
}

impl CipherKey {
    fn set_aes_key(&mut self, key: &[u8]) -> VlcResult<()> {
        match self {
            Self::Null => Ok(()),
            Self::Aes(aes) => {
                *aes = AesKey::new(key)?;
                Ok(())
            }
        }
    }

    fn ctr_crypt(&self, iv: &[u8; 16], data: &mut [u8]) {
        if let Self::Aes(aes) = self {
            aes.ctr_crypt(iv, data);
        }
    }
}

#[derive(Debug, Clone)]
enum MacKey {
    Null,
    HmacSha1([u8; SHA1_DIGEST_LEN]),
}

impl MacKey {
    fn set_key(&mut self, key: &[u8; SHA1_DIGEST_LEN]) {
        if let Self::HmacSha1(k) = self {
            *k = *key;
        }
    }

    fn compute(&self, chunks: &[&[u8]]) -> [u8; SHA1_DIGEST_LEN] {
        match self {
            Self::Null => [0u8; SHA1_DIGEST_LEN],
            Self::HmacSha1(key) => hmac_sha1_chunks(key, chunks),
        }
    }
}

#[derive(Debug, Clone)]
struct SrtpProto {
    cipher: CipherKey,
    mac: MacKey,
    window: u64,
    salt: [u8; SRTP_SALT_LEN],
}

impl SrtpProto {
    fn new(encr: SrtpEncr, auth: SrtpAuth) -> VlcResult<Self> {
        let cipher = match encr {
            SrtpEncr::Null => CipherKey::Null,
            SrtpEncr::AesCm => CipherKey::Aes(AesKey::zeroed_128()),
            SrtpEncr::AesF8 => {
                return Err(VlcError::Unsupported(
                    "SRTP AES F8 encryption is not implemented".to_string(),
                ));
            }
        };
        let mac = match auth {
            SrtpAuth::Null => MacKey::Null,
            SrtpAuth::HmacSha1 => MacKey::HmacSha1([0u8; SHA1_DIGEST_LEN]),
        };
        Ok(Self {
            cipher,
            mac,
            window: 0,
            salt: [0u8; SRTP_SALT_LEN],
        })
    }
}

/// One-way Secure RTP / Secure RTCP session (`srtp_session_t`).
///
/// A single `SrtpSession` must only be used in one direction (either sending
/// or receiving), because encryption/decryption and replay protection update
/// internal roll-over and sequence counters.
#[derive(Debug, Clone)]
pub struct SrtpSession {
    rtp: SrtpProto,
    rtcp: SrtpProto,
    encr: SrtpEncr,
    auth: SrtpAuth,
    prf: SrtpPrf,
    flags: u32,
    rtcp_index: u32,
    rtp_roc: u32,
    rtp_seq: u16,
    rtp_rcc: u16,
    tag_len: u8,
    key_configured: bool,
}

impl SrtpSession {
    /// Allocates a one-way SRTP/SRTCP session (`srtp_create`).
    ///
    /// Validates `flags` against [`SRTP_FLAGS_MASK`], checks `tag_len` against
    /// the authentication algorithm's maximum digest length (and requires
    /// `tag_len >= 4` when an RCC mode is enabled), and rejects unimplemented
    /// ciphers (`SRTP_ENCR_AES_F8`).
    pub fn new(
        encr: SrtpEncr,
        auth: SrtpAuth,
        tag_len: usize,
        prf: SrtpPrf,
        flags: u32,
    ) -> VlcResult<Self> {
        if (flags & !SRTP_FLAGS_MASK) != 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid SRTP flags: 0x{flags:x}"
            )));
        }

        if tag_len > auth.digest_len() {
            return Err(VlcError::InvalidArg(format!(
                "SRTP tag_len {tag_len} exceeds algorithm digest length {}",
                auth.digest_len()
            )));
        }

        let rcc = (flags >> 4) & 0x3;
        if rcc != 0 && tag_len < 4 {
            return Err(VlcError::InvalidArg(
                "SRTP RCC mode requires tag_len >= 4".to_string(),
            ));
        }

        let rtp = SrtpProto::new(encr, auth)?;
        let rtcp = SrtpProto::new(encr, auth)?;

        Ok(Self {
            rtp,
            rtcp,
            encr,
            auth,
            prf,
            flags,
            rtcp_index: 0,
            rtp_roc: 0,
            rtp_seq: 0,
            rtp_rcc: 1,
            tag_len: tag_len as u8,
            key_configured: false,
        })
    }

    /// Returns the configured encryption algorithm.
    pub const fn encr(&self) -> SrtpEncr {
        self.encr
    }

    /// Returns the configured authentication algorithm.
    pub const fn auth(&self) -> SrtpAuth {
        self.auth
    }

    /// Returns the configured PRF algorithm.
    pub const fn prf(&self) -> SrtpPrf {
        self.prf
    }

    /// Returns the session flags bitmask.
    pub const fn flags(&self) -> u32 {
        self.flags
    }

    /// Returns the authentication tag length in bytes (excluding any 4-byte RCC).
    pub const fn tag_len(&self) -> usize {
        self.tag_len as usize
    }

    /// Returns the active Roll-over-Counter Carry (RCC) rate.
    pub const fn rcc_rate(&self) -> u16 {
        self.rtp_rcc
    }

    /// Returns `true` if master key and salt have been derived via [`Self::set_key`].
    pub const fn is_key_configured(&self) -> bool {
        self.key_configured
    }

    #[inline]
    const fn rcc_mode(&self) -> u32 {
        (self.flags >> 4) & 0x3
    }

    /// Sets (or resets) the master key and 14-byte master salt (`srtp_setkey`).
    pub fn set_key(&mut self, key: &[u8], salt: &[u8]) -> VlcResult<()> {
        if salt.len() != SRTP_SALT_LEN {
            return Err(VlcError::InvalidArg(format!(
                "SRTP master salt must be {SRTP_SALT_LEN} bytes, got {}",
                salt.len()
            )));
        }

        let prf_aes = AesKey::new(key)?;

        let r_rtp = [0u8; 6];
        let mut keybuf = [0u8; SHA1_DIGEST_LEN];

        derive_key(
            &prf_aes,
            salt,
            &r_rtp,
            SRTP_LABEL_RTP_ENCR,
            &mut keybuf[..SRTP_SESSION_KEY_LEN],
        );
        self.rtp.cipher.set_aes_key(&keybuf[..SRTP_SESSION_KEY_LEN])?;

        derive_key(&prf_aes, salt, &r_rtp, SRTP_LABEL_RTP_AUTH, &mut keybuf);
        self.rtp.mac.set_key(&keybuf);

        derive_key(&prf_aes, salt, &r_rtp, SRTP_LABEL_RTP_SALT, &mut self.rtp.salt);

        let r_rtcp = self.rtcp_index.to_be_bytes();
        derive_key(
            &prf_aes,
            salt,
            &r_rtcp,
            SRTP_LABEL_RTCP_ENCR,
            &mut keybuf[..SRTP_SESSION_KEY_LEN],
        );
        self.rtcp
            .cipher
            .set_aes_key(&keybuf[..SRTP_SESSION_KEY_LEN])?;

        derive_key(&prf_aes, salt, &r_rtcp, SRTP_LABEL_RTCP_AUTH, &mut keybuf);
        self.rtcp.mac.set_key(&keybuf);

        derive_key(
            &prf_aes,
            salt,
            &r_rtcp,
            SRTP_LABEL_RTCP_SALT,
            &mut self.rtcp.salt,
        );

        self.key_configured = true;
        Ok(())
    }

    /// Sets the master key and master salt from hexadecimal strings (`srtp_setkeystring`).
    pub fn set_key_string(&mut self, key_hex: &str, salt_hex: &str) -> VlcResult<()> {
        let mut bkey = [0u8; 16];
        let mut bsalt = [0u8; SRTP_SALT_LEN];
        let key_len = decode_hex_into(key_hex, &mut bkey)?;
        let salt_len = decode_hex_into(salt_hex, &mut bsalt)?;
        self.set_key(&bkey[..key_len], &bsalt[..salt_len])
    }

    /// Sets the Roll-over-Counter Carry (RCC) rate (`srtp_setrcc_rate`).
    ///
    /// `rate` MUST NOT be zero.
    pub fn set_rcc_rate(&mut self, rate: u16) -> VlcResult<()> {
        if rate == 0 {
            return Err(VlcError::InvalidArg(
                "SRTP RCC rate must not be zero".to_string(),
            ));
        }
        self.rtp_rcc = rate;
        Ok(())
    }

    fn compute_roc(&self, seq: u16) -> u32 {
        let mut roc = self.rtp_roc;
        if seq.wrapping_sub(self.rtp_seq) < 0x8000 {
            if seq < self.rtp_seq {
                roc = roc.wrapping_add(1);
            }
        } else if seq > self.rtp_seq {
            roc = roc.wrapping_sub(1);
        }
        roc
    }

    fn rtp_tag_and_roc_len(&self, seq: u16) -> (usize, usize) {
        if (self.flags & SRTP_UNAUTHENTICATED) != 0 {
            return (0, 0);
        }

        let mut tag_len = self.tag_len as usize;
        let mut roc_len = 0usize;
        let mode = self.rcc_mode();

        if mode != 0 {
            if (seq % self.rtp_rcc) == 0 {
                roc_len = 4;
                if mode == 3 {
                    tag_len = 0;
                } else {
                    tag_len = tag_len.saturating_sub(4);
                }
            } else if (mode & 1) != 0 {
                tag_len = 0;
            }
        }

        (tag_len, roc_len)
    }

    fn crypt_rtp(&mut self, pkt: &mut [u8]) -> VlcResult<()> {
        if pkt.len() < 12 || (pkt[0] >> 6) != 2 {
            return Err(VlcError::InvalidArg("malformed RTP packet".to_string()));
        }

        let mut offset = 12usize + ((pkt[0] & 0x0f) as usize) * 4;
        if (pkt[0] & 0x10) != 0 {
            if pkt.len() < offset + 4 {
                return Err(VlcError::InvalidArg(
                    "truncated RTP header extension".to_string(),
                ));
            }
            let ext_words = u16::from_be_bytes([pkt[offset + 2], pkt[offset + 3]]) as usize;
            offset = offset
                .checked_add(4 + ext_words * 4)
                .ok_or_else(|| VlcError::InvalidArg("RTP extension length overflow".to_string()))?;
        }

        if pkt.len() < offset {
            return Err(VlcError::InvalidArg(
                "RTP packet shorter than header".to_string(),
            ));
        }

        let seq = u16::from_be_bytes([pkt[2], pkt[3]]);
        let roc = self.compute_roc(seq);
        let ssrc = [pkt[8], pkt[9], pkt[10], pkt[11]];

        let diff = seq.wrapping_sub(self.rtp_seq) as i16;
        if diff > 0 {
            let shift = diff as u32;
            self.rtp.window = if shift >= 64 {
                1
            } else {
                (self.rtp.window << shift) | 1
            };
            self.rtp_seq = seq;
            self.rtp_roc = roc;
        } else {
            let back = (diff as i32).unsigned_abs();
            if back >= 64 || ((self.rtp.window >> back) & 1) != 0 {
                return Err(VlcError::Generic(
                    "SRTP replay or out-of-window packet".to_string(),
                ));
            }
            self.rtp.window |= 1u64 << back;
        }

        if (self.flags & SRTP_UNENCRYPTED) != 0 {
            return Ok(());
        }

        let iv = build_rtp_iv(&self.rtp.salt, &ssrc, roc, seq);
        self.rtp.cipher.ctr_crypt(&iv, &mut pkt[offset..]);
        Ok(())
    }

    fn crypt_rtcp(&mut self, buf: &mut [u8], payload_len: usize) -> VlcResult<()> {
        if payload_len < 12 || buf.len() < payload_len + 4 || (buf[0] >> 6) != 2 {
            return Err(VlcError::InvalidArg("malformed RTCP packet".to_string()));
        }

        let raw_index = u32::from_be_bytes([
            buf[payload_len],
            buf[payload_len + 1],
            buf[payload_len + 2],
            buf[payload_len + 3],
        ]);
        let encrypted_flag = (raw_index >> 31) != 0;
        let expect_encrypted = (self.flags & SRTCP_UNENCRYPTED) == 0;
        if encrypted_flag != expect_encrypted {
            return Err(VlcError::InvalidArg("SRTCP E-bit mismatch".to_string()));
        }

        let index = raw_index & 0x7fff_ffff;
        let diff = index.wrapping_sub(self.rtcp_index) as i32;
        if diff > 0 {
            let shift = diff as u32;
            self.rtcp.window = if shift >= 64 {
                1
            } else {
                (self.rtcp.window << shift) | 1
            };
            self.rtcp_index = index;
        } else {
            let back = diff.unsigned_abs();
            if back >= 64 || ((self.rtcp.window >> back) & 1) != 0 {
                return Err(VlcError::Generic(
                    "SRTCP replay or out-of-window packet".to_string(),
                ));
            }
            self.rtcp.window |= 1u64 << back;
        }

        if (self.flags & SRTCP_UNENCRYPTED) != 0 {
            return Ok(());
        }

        let ssrc = [buf[4], buf[5], buf[6], buf[7]];
        let iv = build_rtp_iv(&self.rtcp.salt, &ssrc, index >> 16, (index & 0xffff) as u16);
        self.rtcp
            .cipher
            .ctr_crypt(&iv, &mut buf[8..payload_len]);
        Ok(())
    }

    /// Encrypts and authenticates an RTP packet in place (`srtp_send`).
    ///
    /// On entry `*len` is the plaintext RTP packet length inside `buf`.
    /// On success `*len` is updated to the resulting SRTP packet length.
    /// If `buf` is too small, `*len` is updated to the required byte size and
    /// an error is returned.
    pub fn send_rtp(&mut self, buf: &mut [u8], len: &mut usize) -> VlcResult<()> {
        if !self.key_configured {
            return Err(VlcError::InvalidArg("SRTP key not configured".to_string()));
        }
        let pkt_len = *len;
        if pkt_len < 12 || pkt_len > buf.len() {
            return Err(VlcError::InvalidArg("invalid RTP packet length".to_string()));
        }

        let seq = u16::from_be_bytes([buf[2], buf[3]]);
        let (tag_len, roc_len) = self.rtp_tag_and_roc_len(seq);
        let required = pkt_len + roc_len + tag_len;
        if (self.flags & SRTP_UNAUTHENTICATED) == 0 {
            *len = required;
        }

        if buf.len() < required {
            *len = required;
            return Err(VlcError::InvalidArg(format!(
                "SRTP output buffer too small: need {required}, have {}",
                buf.len()
            )));
        }

        self.crypt_rtp(&mut buf[..pkt_len])?;

        if (self.flags & SRTP_UNAUTHENTICATED) == 0 {
            let roc = self.compute_roc(seq);
            let roc_be = roc.to_be_bytes();
            let tag = self.rtp.mac.compute(&[&buf[..pkt_len], &roc_be]);
            let mut pos = pkt_len;
            if roc_len != 0 {
                buf[pos..pos + 4].copy_from_slice(&self.rtp_roc.to_be_bytes());
                pos += 4;
            }
            buf[pos..pos + tag_len].copy_from_slice(&tag[..tag_len]);
            *len = pos + tag_len;
        }

        Ok(())
    }

    /// Authenticates and decrypts an SRTP packet in place (`srtp_recv`).
    ///
    /// On entry `*len` is the received SRTP packet length inside `buf`.
    /// On success `*len` is updated to the plaintext RTP packet length.
    pub fn recv_rtp(&mut self, buf: &mut [u8], len: &mut usize) -> VlcResult<()> {
        if !self.key_configured {
            return Err(VlcError::InvalidArg("SRTP key not configured".to_string()));
        }
        let mut pkt_len = *len;
        if pkt_len < 12 || pkt_len > buf.len() {
            return Err(VlcError::InvalidArg("invalid SRTP packet length".to_string()));
        }

        if (self.flags & SRTP_UNAUTHENTICATED) == 0 {
            let seq = u16::from_be_bytes([buf[2], buf[3]]);
            let (tag_len, roc_len) = self.rtp_tag_and_roc_len(seq);

            if pkt_len < 12 + roc_len + tag_len {
                return Err(VlcError::InvalidArg(
                    "SRTP packet shorter than minimum authenticated length".to_string(),
                ));
            }
            pkt_len -= roc_len + tag_len;

            let roc = self.compute_roc(seq);
            let rcc = if roc_len != 0 {
                u32::from_be_bytes([
                    buf[pkt_len],
                    buf[pkt_len + 1],
                    buf[pkt_len + 2],
                    buf[pkt_len + 3],
                ])
            } else {
                roc
            };

            let tag = self.rtp.mac.compute(&[&buf[..pkt_len], &rcc.to_be_bytes()]);
            if !constant_time_eq(&buf[pkt_len + roc_len..pkt_len + roc_len + tag_len], &tag[..tag_len])
            {
                return Err(VlcError::Generic(
                    "SRTP authentication failed".to_string(),
                ));
            }

            if roc_len != 0 {
                self.rtp_roc = self.rtp_roc.wrapping_add(rcc.wrapping_sub(roc));
            }
            *len = pkt_len;
        }

        self.crypt_rtp(&mut buf[..pkt_len])
    }

    /// Encrypts and authenticates an RTCP packet in place (`srtcp_send`).
    pub fn send_rtcp(&mut self, buf: &mut [u8], len: &mut usize) -> VlcResult<()> {
        if !self.key_configured {
            return Err(VlcError::InvalidArg("SRTP key not configured".to_string()));
        }
        let pkt_len = *len;
        if pkt_len < 12 || pkt_len > buf.len() {
            return Err(VlcError::InvalidArg("invalid RTCP packet length".to_string()));
        }

        let tag_len = self.tag_len as usize;
        let required = pkt_len + 4 + tag_len;
        if buf.len() < required {
            *len = required;
            return Err(VlcError::InvalidArg(format!(
                "SRTCP output buffer too small: need {required}, have {}",
                buf.len()
            )));
        }

        let mut index = self.rtcp_index.wrapping_add(1);
        if (index >> 31) != 0 {
            index = 0;
        }
        self.rtcp_index = index;

        if (self.flags & SRTCP_UNENCRYPTED) == 0 {
            index |= 0x8000_0000;
        }
        buf[pkt_len..pkt_len + 4].copy_from_slice(&index.to_be_bytes());

        self.crypt_rtcp(buf, pkt_len)?;

        let auth_len = pkt_len + 4;
        let tag = self.rtcp.mac.compute(&[&buf[..auth_len]]);
        buf[auth_len..auth_len + tag_len].copy_from_slice(&tag[..tag_len]);
        *len = auth_len + tag_len;
        Ok(())
    }

    /// Authenticates and decrypts an SRTCP packet in place (`srtcp_recv`).
    pub fn recv_rtcp(&mut self, buf: &mut [u8], len: &mut usize) -> VlcResult<()> {
        if !self.key_configured {
            return Err(VlcError::InvalidArg("SRTP key not configured".to_string()));
        }
        let pkt_len = *len;
        let tag_len = self.tag_len as usize;
        if pkt_len < 12 + 4 + tag_len || pkt_len > buf.len() {
            return Err(VlcError::InvalidArg(
                "invalid SRTCP packet length".to_string(),
            ));
        }

        let auth_len = pkt_len - tag_len;
        let tag = self.rtcp.mac.compute(&[&buf[..auth_len]]);
        if !constant_time_eq(&buf[auth_len..pkt_len], &tag[..tag_len]) {
            return Err(VlcError::Generic(
                "SRTCP authentication failed".to_string(),
            ));
        }

        let payload_len = auth_len - 4;
        *len = payload_len;
        self.crypt_rtcp(buf, payload_len)
    }
}

/// Allocates a Secure RTP one-way session (`srtp_create`).
pub fn srtp_create(
    encr: i32,
    auth: i32,
    tag_len: u32,
    prf: i32,
    flags: u32,
) -> VlcResult<SrtpSession> {
    let encr = SrtpEncr::from_raw(encr)?;
    let auth = SrtpAuth::from_raw(auth)?;
    let prf = SrtpPrf::from_raw(prf)?;
    SrtpSession::new(encr, auth, tag_len as usize, prf, flags)
}

/// Releases all resources associated with a Secure RTP session (`srtp_destroy`).
pub fn srtp_destroy(session: SrtpSession) {
    drop(session);
}

/// Sets (or resets) the master key and master salt for an SRTP session (`srtp_setkey`).
pub fn srtp_setkey(s: &mut SrtpSession, key: &[u8], salt: &[u8]) -> VlcResult<()> {
    s.set_key(key, salt)
}

/// Sets (or resets) the master key and master salt from hexadecimal strings (`srtp_setkeystring`).
pub fn srtp_setkeystring(s: &mut SrtpSession, key: &str, salt: &str) -> VlcResult<()> {
    s.set_key_string(key, salt)
}

/// Sets the Roll-over-Counter Carry (RCC) rate for an SRTP session (`srtp_setrcc_rate`).
pub fn srtp_setrcc_rate(s: &mut SrtpSession, rate: u16) -> VlcResult<()> {
    s.set_rcc_rate(rate)
}

/// Encrypts and authenticates an RTP packet in place (`srtp_send`).
pub fn srtp_send(s: &mut SrtpSession, buf: &mut [u8], lenp: &mut usize) -> VlcResult<()> {
    s.send_rtp(buf, lenp)
}

/// Authenticates and decrypts an SRTP packet in place (`srtp_recv`).
pub fn srtp_recv(s: &mut SrtpSession, buf: &mut [u8], lenp: &mut usize) -> VlcResult<()> {
    s.recv_rtp(buf, lenp)
}

/// Encrypts and authenticates an RTCP packet in place (`srtcp_send`).
pub fn srtcp_send(s: &mut SrtpSession, buf: &mut [u8], lenp: &mut usize) -> VlcResult<()> {
    s.send_rtcp(buf, lenp)
}

/// Authenticates and decrypts an SRTCP packet in place (`srtcp_recv`).
pub fn srtcp_recv(s: &mut SrtpSession, buf: &mut [u8], lenp: &mut usize) -> VlcResult<()> {
    s.recv_rtcp(buf, lenp)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn decode_hex_into(hex: &str, out: &mut [u8]) -> VlcResult<usize> {
    let bytes = hex.as_bytes();
    if bytes.len() > out.len() * 2 || (bytes.len() & 1) != 0 {
        return Err(VlcError::InvalidArg(
            "invalid hexadecimal key or salt length".to_string(),
        ));
    }
    for (i, pair) in bytes.chunks_exact(2).enumerate() {
        let hi = hex_nibble(pair[0])?;
        let lo = hex_nibble(pair[1])?;
        out[i] = (hi << 4) | lo;
    }
    Ok(bytes.len() / 2)
}

fn hex_nibble(b: u8) -> VlcResult<u8> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(VlcError::InvalidArg(format!(
            "invalid hexadecimal digit: {:?}",
            b as char
        ))),
    }
}

fn build_rtp_iv(salt: &[u8; SRTP_SALT_LEN], ssrc: &[u8; 4], roc: u32, seq: u16) -> [u8; 16] {
    let mut iv = [0u8; 16];
    iv[..SRTP_SALT_LEN].copy_from_slice(salt);
    for i in 0..4 {
        iv[4 + i] ^= ssrc[i];
    }
    let roc_be = roc.to_be_bytes();
    for i in 0..4 {
        iv[8 + i] ^= roc_be[i];
    }
    let seq_be = seq.to_be_bytes();
    iv[12] ^= seq_be[0];
    iv[13] ^= seq_be[1];
    iv
}

fn derive_key(prf: &AesKey, salt: &[u8], r: &[u8], label: u8, out: &mut [u8]) {
    let mut iv = [0u8; 16];
    iv[..SRTP_SALT_LEN].copy_from_slice(salt);
    iv[13 - r.len()] ^= label;
    let start = SRTP_SALT_LEN - r.len();
    for (i, &b) in r.iter().enumerate() {
        iv[start + i] ^= b;
    }
    out.fill(0);
    prf.ctr_crypt(&iv, out);
}

#[derive(Debug, Clone)]
struct AesKey {
    round_keys: [[u8; 16]; 15],
    rounds: usize,
}

impl AesKey {
    fn zeroed_128() -> Self {
        Self {
            round_keys: [[0u8; 16]; 15],
            rounds: 10,
        }
    }

    fn new(key: &[u8]) -> VlcResult<Self> {
        let (nk, rounds) = match key.len() {
            16 => (4, 10),
            24 => (6, 12),
            32 => (8, 14),
            n => {
                return Err(VlcError::InvalidArg(format!(
                    "unsupported AES key length {n} (expected 16, 24, or 32 bytes)"
                )));
            }
        };

        let total_words = 4 * (rounds + 1);
        let mut words = [[0u8; 4]; 60];
        for i in 0..nk {
            words[i].copy_from_slice(&key[4 * i..4 * i + 4]);
        }

        for i in nk..total_words {
            let mut temp = words[i - 1];
            if i % nk == 0 {
                temp = [
                    AES_SBOX[temp[1] as usize] ^ AES_RCON[i / nk],
                    AES_SBOX[temp[2] as usize],
                    AES_SBOX[temp[3] as usize],
                    AES_SBOX[temp[0] as usize],
                ];
            } else if nk > 6 && i % nk == 4 {
                temp = [
                    AES_SBOX[temp[0] as usize],
                    AES_SBOX[temp[1] as usize],
                    AES_SBOX[temp[2] as usize],
                    AES_SBOX[temp[3] as usize],
                ];
            }
            let prev = words[i - nk];
            words[i] = [
                prev[0] ^ temp[0],
                prev[1] ^ temp[1],
                prev[2] ^ temp[2],
                prev[3] ^ temp[3],
            ];
        }

        let mut round_keys = [[0u8; 16]; 15];
        for r in 0..=rounds {
            for c in 0..4 {
                round_keys[r][4 * c..4 * c + 4].copy_from_slice(&words[4 * r + c]);
            }
        }

        Ok(Self { round_keys, rounds })
    }

    fn encrypt_block(&self, block: &[u8; 16]) -> [u8; 16] {
        let mut state = *block;
        add_round_key(&mut state, &self.round_keys[0]);

        for round in 1..self.rounds {
            sub_bytes(&mut state);
            shift_rows(&mut state);
            mix_columns(&mut state);
            add_round_key(&mut state, &self.round_keys[round]);
        }

        sub_bytes(&mut state);
        shift_rows(&mut state);
        add_round_key(&mut state, &self.round_keys[self.rounds]);
        state
    }

    fn ctr_crypt(&self, iv: &[u8; 16], data: &mut [u8]) {
        let mut ctr = *iv;
        for chunk in data.chunks_mut(16) {
            let keystream = self.encrypt_block(&ctr);
            for (b, &k) in chunk.iter_mut().zip(keystream.iter()) {
                *b ^= k;
            }
            for byte in ctr.iter_mut().rev() {
                let (next, overflow) = byte.overflowing_add(1);
                *byte = next;
                if !overflow {
                    break;
                }
            }
        }
    }
}

#[inline]
fn add_round_key(state: &mut [u8; 16], rk: &[u8; 16]) {
    for (s, &k) in state.iter_mut().zip(rk.iter()) {
        *s ^= k;
    }
}

#[inline]
fn sub_bytes(state: &mut [u8; 16]) {
    for s in state.iter_mut() {
        *s = AES_SBOX[*s as usize];
    }
}

#[inline]
fn shift_rows(s: &mut [u8; 16]) {
    let t1 = s[1];
    s[1] = s[5];
    s[5] = s[9];
    s[9] = s[13];
    s[13] = t1;

    s.swap(2, 10);
    s.swap(6, 14);

    let t3 = s[15];
    s[15] = s[11];
    s[11] = s[7];
    s[7] = s[3];
    s[3] = t3;
}

#[inline]
const fn xtime(x: u8) -> u8 {
    let shifted = x << 1;
    if (x & 0x80) != 0 {
        shifted ^ 0x1b
    } else {
        shifted
    }
}

#[inline]
fn mix_columns(s: &mut [u8; 16]) {
    for c in 0..4 {
        let i = c * 4;
        let (a0, a1, a2, a3) = (s[i], s[i + 1], s[i + 2], s[i + 3]);
        let t = a0 ^ a1 ^ a2 ^ a3;
        s[i] = a0 ^ t ^ xtime(a0 ^ a1);
        s[i + 1] = a1 ^ t ^ xtime(a1 ^ a2);
        s[i + 2] = a2 ^ t ^ xtime(a2 ^ a3);
        s[i + 3] = a3 ^ t ^ xtime(a3 ^ a0);
    }
}

const AES_RCON: [u8; 11] = [
    0x00, 0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x1b, 0x36,
];

#[rustfmt::skip]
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

struct Sha1 {
    state: [u32; 5],
    buf: [u8; 64],
    buf_len: usize,
    total_bytes: u64,
}

impl Sha1 {
    fn new() -> Self {
        Self {
            state: [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476, 0xc3d2_e1f0],
            buf: [0u8; 64],
            buf_len: 0,
            total_bytes: 0,
        }
    }

    fn update(&mut self, mut data: &[u8]) {
        self.total_bytes += data.len() as u64;

        if self.buf_len > 0 {
            let need = 64 - self.buf_len;
            if data.len() < need {
                self.buf[self.buf_len..self.buf_len + data.len()].copy_from_slice(data);
                self.buf_len += data.len();
                return;
            }
            self.buf[self.buf_len..64].copy_from_slice(&data[..need]);
            let block = self.buf;
            self.compress(&block);
            self.buf_len = 0;
            data = &data[need..];
        }

        while data.len() >= 64 {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[..64]);
            self.compress(&block);
            data = &data[64..];
        }

        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    fn finalize(mut self) -> [u8; SHA1_DIGEST_LEN] {
        let bit_len = self.total_bytes.saturating_mul(8);
        self.update(&[0x80]);
        if self.buf_len > 56 {
            let pad = [0u8; 64];
            self.update(&pad[..64 - self.buf_len]);
        }
        if self.buf_len < 56 {
            let pad = [0u8; 56];
            self.update(&pad[..56 - self.buf_len]);
        }
        self.update(&bit_len.to_be_bytes());

        let mut out = [0u8; SHA1_DIGEST_LEN];
        for (i, &word) in self.state.iter().enumerate() {
            out[4 * i..4 * i + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[4 * i],
                block[4 * i + 1],
                block[4 * i + 2],
                block[4 * i + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }

        let [mut a, mut b, mut c, mut d, mut e] = self.state;
        for (t, &wt) in w.iter().enumerate() {
            let (f, k) = match t {
                0..=19 => ((b & c) | ((!b) & d), 0x5a82_7999u32),
                20..=39 => (b ^ c ^ d, 0x6ed9_eba1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1b_bcdcu32),
                _ => (b ^ c ^ d, 0xca62_c1d6u32),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wt);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }

        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
        self.state[4] = self.state[4].wrapping_add(e);
    }
}

fn hmac_sha1_chunks(key: &[u8], chunks: &[&[u8]]) -> [u8; SHA1_DIGEST_LEN] {
    let mut k0 = [0u8; 64];
    if key.len() > 64 {
        let mut h = Sha1::new();
        h.update(key);
        k0[..SHA1_DIGEST_LEN].copy_from_slice(&h.finalize());
    } else {
        k0[..key.len()].copy_from_slice(key);
    }

    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= k0[i];
        opad[i] ^= k0[i];
    }

    let mut inner = Sha1::new();
    inner.update(&ipad);
    for chunk in chunks {
        inner.update(chunk);
    }
    let inner_hash = inner.finalize();

    let mut outer = Sha1::new();
    outer.update(&opad);
    outer.update(&inner_hash);
    outer.finalize()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_enum_validation() {
        assert_eq!(SRTP_FLAGS_MASK, 0x37);
        assert_eq!(SrtpEncr::from_raw(SRTP_ENCR_AES_CM), Ok(SrtpEncr::AesCm));
        assert_eq!(
            SrtpAuth::from_raw(SRTP_AUTH_HMAC_SHA1),
            Ok(SrtpAuth::HmacSha1)
        );
        assert_eq!(SrtpPrf::from_raw(SRTP_PRF_AES_CM), Ok(SrtpPrf::AesCm));

        assert!(srtp_create(SRTP_ENCR_AES_CM, SRTP_AUTH_HMAC_SHA1, 10, SRTP_PRF_AES_CM, 0).is_ok());
        assert!(srtp_create(SRTP_ENCR_AES_F8, SRTP_AUTH_HMAC_SHA1, 10, SRTP_PRF_AES_CM, 0).is_err());
        assert!(srtp_create(SRTP_ENCR_AES_CM, SRTP_AUTH_HMAC_SHA1, 21, SRTP_PRF_AES_CM, 0).is_err());
        assert!(
            srtp_create(
                SRTP_ENCR_AES_CM,
                SRTP_AUTH_HMAC_SHA1,
                3,
                SRTP_PRF_AES_CM,
                SRTP_RCC_MODE1
            )
            .is_err()
        );
        assert!(
            srtp_create(SRTP_ENCR_AES_CM, SRTP_AUTH_HMAC_SHA1, 10, SRTP_PRF_AES_CM, 0x80).is_err()
        );
    }

    #[test]
    fn aes128_and_hmac_sha1_kat() {
        // FIPS 197 Appendix B AES-128 test vector
        let aes = AesKey::new(&[
            0x2b, 0x7e, 0x15, 0x16, 0x28, 0xae, 0xd2, 0xa6, 0xab, 0xf7, 0x15, 0x88, 0x09, 0xcf,
            0x4f, 0x3c,
        ])
        .unwrap();
        let ct = aes.encrypt_block(&[
            0x32, 0x43, 0xf6, 0xa8, 0x88, 0x5a, 0x30, 0x8d, 0x31, 0x31, 0x98, 0xa2, 0xe0, 0x37,
            0x07, 0x34,
        ]);
        assert_eq!(
            ct,
            [
                0x39, 0x25, 0x84, 0x1d, 0x02, 0xdc, 0x09, 0xfb, 0xdc, 0x11, 0x85, 0x97, 0x19, 0x6a,
                0x0b, 0x32,
            ]
        );

        // RFC 2202 HMAC-SHA1 Test Case 2
        let mac = hmac_sha1_chunks(b"Jefe", &[b"what do ya want for nothing?"]);
        assert_eq!(
            mac,
            [
                0xef, 0xfc, 0xdf, 0x6a, 0xe5, 0xeb, 0x2f, 0xa2, 0xd2, 0x74, 0x16, 0xd5, 0xf1, 0x84,
                0xdf, 0x9c, 0x25, 0x9a, 0x7c, 0x79,
            ]
        );
    }

    #[test]
    fn srtp_send_recv_roundtrip_tamper_and_replay() {
        let key_hex = "e1f97a0d3e018be0d64fa32c06de4139";
        let salt_hex = "0ec675ad498afeebb6960b3aabe6";

        let mut tx = srtp_create(SRTP_ENCR_AES_CM, SRTP_AUTH_HMAC_SHA1, 10, SRTP_PRF_AES_CM, 0)
            .unwrap();
        let mut rx = srtp_create(SRTP_ENCR_AES_CM, SRTP_AUTH_HMAC_SHA1, 10, SRTP_PRF_AES_CM, 0)
            .unwrap();
        srtp_setkeystring(&mut tx, key_hex, salt_hex).unwrap();
        srtp_setkeystring(&mut rx, key_hex, salt_hex).unwrap();

        let original_payload = b"MediaStrike SRTP payload!";
        let mut buf = [0u8; 64];
        // RTP v2 header: seq=1, ts=160, ssrc=0x11223344
        buf[0] = 0x80;
        buf[1] = 96;
        buf[2..4].copy_from_slice(&1u16.to_be_bytes());
        buf[4..8].copy_from_slice(&160u32.to_be_bytes());
        buf[8..12].copy_from_slice(&0x1122_3344u32.to_be_bytes());
        let plain_len = 12 + original_payload.len();
        buf[12..plain_len].copy_from_slice(original_payload);

        let mut len = plain_len;
        srtp_send(&mut tx, &mut buf, &mut len).unwrap();
        assert_eq!(len, plain_len + 10);
        assert_ne!(&buf[12..plain_len], original_payload);
        let encrypted = buf;

        // Tamper detection
        let mut tampered = encrypted;
        tampered[15] ^= 0xff;
        let mut tampered_len = len;
        assert!(srtp_recv(&mut rx, &mut tampered, &mut tampered_len).is_err());

        // Valid decryption
        let mut rx_len = len;
        srtp_recv(&mut rx, &mut buf, &mut rx_len).unwrap();
        assert_eq!(rx_len, plain_len);
        assert_eq!(&buf[12..rx_len], original_payload);

        // Replay rejection on seq=1 with authentic packet
        let mut replay = encrypted;
        let mut replay_len = len;
        assert!(srtp_recv(&mut rx, &mut replay, &mut replay_len).is_err());
        srtp_destroy(tx);
        srtp_destroy(rx);
    }

    #[test]
    fn srtcp_send_recv_roundtrip_and_rcc_mode() {
        let key = [0x11u8; 16];
        let salt = [0x22u8; 14];

        let mut tx = srtp_create(
            SRTP_ENCR_AES_CM,
            SRTP_AUTH_HMAC_SHA1,
            10,
            SRTP_PRF_AES_CM,
            SRTP_RCC_MODE2,
        )
        .unwrap();
        let mut rx = srtp_create(
            SRTP_ENCR_AES_CM,
            SRTP_AUTH_HMAC_SHA1,
            10,
            SRTP_PRF_AES_CM,
            SRTP_RCC_MODE2,
        )
        .unwrap();
        srtp_setkey(&mut tx, &key, &salt).unwrap();
        srtp_setkey(&mut rx, &key, &salt).unwrap();
        srtp_setrcc_rate(&mut tx, 2).unwrap();
        srtp_setrcc_rate(&mut rx, 2).unwrap();
        assert!(srtp_setrcc_rate(&mut tx, 0).is_err());

        let mut rtcp = [0u8; 64];
        rtcp[0] = 0x80; // V=2
        rtcp[1] = 200; // SR
        rtcp[2..4].copy_from_slice(&6u16.to_be_bytes());
        rtcp[4..8].copy_from_slice(&0xdead_beefu32.to_be_bytes());
        let plain_rtcp = b"RTCP report block";
        let rtcp_len = 8 + plain_rtcp.len();
        rtcp[8..rtcp_len].copy_from_slice(plain_rtcp);

        let mut len = rtcp_len;
        srtcp_send(&mut tx, &mut rtcp, &mut len).unwrap();
        assert_eq!(len, rtcp_len + 4 + 10);
        assert_ne!(&rtcp[8..rtcp_len], plain_rtcp);

        srtcp_recv(&mut rx, &mut rtcp, &mut len).unwrap();
        assert_eq!(len, rtcp_len);
        assert_eq!(&rtcp[8..len], plain_rtcp);
    }
}
