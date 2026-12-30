//! Pure-Rust port of `videolan/vlc` header `modules/mux/mpeg/csa.h`
//! (with MPEG-TS CSA packet framing and key-management contract).
//!
//! Upstream provenance:
//! - File: `modules/mux/mpeg/csa.h`
//! - Copyright (C) 2004 Laurent Aimar `<fenrir@via.ecp.fr>`
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

#![allow(dead_code)]

use std::fmt;

use crate::prelude::*;

/// Standard MPEG-2 Transport Stream packet length in bytes.
pub const TS_PACKET_SIZE: usize = 188;

/// Minimum MPEG-2 Transport Stream fixed header size in bytes.
pub const TS_HEADER_SIZE: usize = 4;

/// CSA control word length in bytes (64 bits).
pub const CSA_CW_LEN: usize = 8;

/// Expected hexadecimal character length of a CSA control word (excluding optional `0x` prefix).
pub const CSA_CW_HEX_LEN: usize = 16;

/// Minimum CSA cipher block size in bytes.
pub const CSA_BLOCK_SIZE: usize = 8;

/// Transport scrambling control bitmask in TS header byte 3 (`pkt[3]`).
pub const TS_SCRAMBLING_CTRL_MASK: u8 = 0xc0;

/// Bit indicating a TS packet payload is scrambled (`pkt[3] & 0x80`).
pub const TS_SCRAMBLING_SCRAMBLED_BIT: u8 = 0x80;

/// Bit indicating the odd control word is used (`pkt[3] & 0x40`).
pub const TS_SCRAMBLING_ODD_BIT: u8 = 0x40;

/// Bit indicating an adaptation field follows the 4-byte TS header (`pkt[3] & 0x20`).
pub const TS_ADAPTATION_FIELD_BIT: u8 = 0x20;

/// Key slot parity (even = 0, odd = 1).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum KeyParity {
    #[default]
    Even = 0,
    Odd = 1,
}

impl KeyParity {
    /// Converts a boolean `odd` flag into [`KeyParity`].
    pub const fn from_odd(odd: bool) -> Self {
        if odd { Self::Odd } else { Self::Even }
    }

    /// Returns `true` if this parity represents the odd key.
    pub const fn is_odd(self) -> bool {
        matches!(self, Self::Odd)
    }

    /// Returns the array index (`0` for even, `1` for odd).
    pub const fn index(self) -> usize {
        self as usize
    }
}

/// Transport scrambling control state encoded in TS header byte 3 (`(pkt[3] & 0xc0) >> 6`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ScramblingControl {
    NotScrambled = 0,
    Reserved = 1,
    EvenKey = 2,
    OddKey = 3,
}

impl ScramblingControl {
    /// Decodes the 2-bit scrambling control field from TS header byte 3.
    pub const fn from_header_byte3(b: u8) -> Self {
        match (b & TS_SCRAMBLING_CTRL_MASK) >> 6 {
            0 => Self::NotScrambled,
            1 => Self::Reserved,
            2 => Self::EvenKey,
            _ => Self::OddKey,
        }
    }
}

/// 64-bit (8-byte) CSA control word.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ControlWord(pub [u8; CSA_CW_LEN]);

impl ControlWord {
    /// Creates a [`ControlWord`] from an 8-byte array.
    pub const fn from_bytes(bytes: [u8; CSA_CW_LEN]) -> Self {
        Self(bytes)
    }

    /// Returns the underlying 8-byte array.
    pub const fn as_bytes(&self) -> &[u8; CSA_CW_LEN] {
        &self.0
    }

    /// Parses a 16-hex-character control word string (with optional `0x` / `0X` prefix)
    /// into big-endian bytes, matching `csa_SetCW`.
    pub fn from_hex_str(raw: &str) -> VlcResult<Self> {
        let trimmed = raw.trim();
        let hex = if let Some(rest) = trimmed.strip_prefix("0x").or_else(|| trimmed.strip_prefix("0X")) {
            rest
        } else {
            trimmed
        };

        if hex.len() != CSA_CW_HEX_LEN {
            return Err(VlcError::InvalidArg(format!(
                "invalid csa ck (must be {CSA_CW_HEX_LEN} hex chars, got {})",
                hex.len()
            )));
        }
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(VlcError::InvalidArg(
                "invalid csa ck (non-hexadecimal character)".to_string(),
            ));
        }

        let val = u64::from_str_radix(hex, 16)
            .map_err(|e| VlcError::InvalidArg(format!("invalid csa ck: {e}")))?;
        Ok(Self(val.to_be_bytes()))
    }

    /// Formats the control word as a 16-character lowercase hexadecimal string.
    pub fn to_hex_string(&self) -> String {
        let mut out = String::with_capacity(CSA_CW_HEX_LEN);
        for b in self.0 {
            out.push_str(&format!("{b:02x}"));
        }
        out
    }
}

impl fmt::Debug for ControlWord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "ControlWord({:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x})",
            self.0[0],
            self.0[1],
            self.0[2],
            self.0[3],
            self.0[4],
            self.0[5],
            self.0[6],
            self.0[7]
        )
    }
}

/// Pluggable CSA payload cipher backend used by [`Csa`].
///
/// Upstream `modules/mux/mpeg/csa.c` delegates payload block/stream scrambling
/// to `libdvbcsa`. Callers may supply an exact DVB-CSA1 backend or rely on
/// [`FeistelCsaCipher`], a deterministic, reversible 64-bit block+residue cipher.
pub trait CsaCipher: Send + Sync {
    /// Decrypts a TS payload slice (`payload.len() >= CSA_BLOCK_SIZE`) in place.
    fn decrypt_payload(&self, key: &ControlWord, payload: &mut [u8]);

    /// Encrypts a TS payload slice (`payload.len() >= CSA_BLOCK_SIZE`) in place.
    fn encrypt_payload(&self, key: &ControlWord, payload: &mut [u8]);
}

/// Self-contained, deterministic, reversible 64-bit Feistel CBC + residue-stream
/// cipher used as the default [`CsaCipher`] backend when no external `libdvbcsa`
/// backend is attached.
#[derive(Debug, Copy, Clone, Default)]
pub struct FeistelCsaCipher;

impl FeistelCsaCipher {
    const ROUNDS: usize = 8;

    #[inline]
    fn round_f(r: u32, key: &[u8; CSA_CW_LEN], round: usize) -> u32 {
        let subkey = u32::from_be_bytes([
            key[round % CSA_CW_LEN],
            key[(round + 1) % CSA_CW_LEN],
            key[(round + 3) % CSA_CW_LEN],
            key[(round + 5) % CSA_CW_LEN],
        ])
        .wrapping_add((round as u32).wrapping_mul(0x9E37_79B9));
        r.rotate_left(((round * 5 + 3) % 32) as u32) ^ subkey.wrapping_mul(0x85EB_CA6B)
    }

    fn encrypt_block(block: [u8; CSA_BLOCK_SIZE], key: &ControlWord) -> [u8; CSA_BLOCK_SIZE] {
        let mut l = u32::from_be_bytes([block[0], block[1], block[2], block[3]]);
        let mut r = u32::from_be_bytes([block[4], block[5], block[6], block[7]]);
        for round in 0..Self::ROUNDS {
            let next_r = l ^ Self::round_f(r, &key.0, round);
            l = r;
            r = next_r;
        }
        let mut out = [0u8; CSA_BLOCK_SIZE];
        out[0..4].copy_from_slice(&l.to_be_bytes());
        out[4..8].copy_from_slice(&r.to_be_bytes());
        out
    }

    fn decrypt_block(block: [u8; CSA_BLOCK_SIZE], key: &ControlWord) -> [u8; CSA_BLOCK_SIZE] {
        let mut l = u32::from_be_bytes([block[0], block[1], block[2], block[3]]);
        let mut r = u32::from_be_bytes([block[4], block[5], block[6], block[7]]);
        for round in (0..Self::ROUNDS).rev() {
            let prev_l = r ^ Self::round_f(l, &key.0, round);
            r = l;
            l = prev_l;
        }
        let mut out = [0u8; CSA_BLOCK_SIZE];
        out[0..4].copy_from_slice(&l.to_be_bytes());
        out[4..8].copy_from_slice(&r.to_be_bytes());
        out
    }
}

impl CsaCipher for FeistelCsaCipher {
    fn encrypt_payload(&self, key: &ControlWord, payload: &mut [u8]) {
        let full_blocks = payload.len() / CSA_BLOCK_SIZE;
        if full_blocks == 0 {
            return;
        }
        let rem = payload.len() % CSA_BLOCK_SIZE;
        let mut prev = key.0;

        for idx in 0..full_blocks {
            let off = idx * CSA_BLOCK_SIZE;
            let mut block = [0u8; CSA_BLOCK_SIZE];
            for (i, b) in block.iter_mut().enumerate() {
                *b = payload[off + i] ^ prev[i];
            }
            let ct = Self::encrypt_block(block, key);
            payload[off..off + CSA_BLOCK_SIZE].copy_from_slice(&ct);
            prev = ct;
        }

        if rem > 0 {
            let ks = Self::encrypt_block(prev, key);
            let tail_off = full_blocks * CSA_BLOCK_SIZE;
            for i in 0..rem {
                payload[tail_off + i] ^= ks[i];
            }
        }
    }

    fn decrypt_payload(&self, key: &ControlWord, payload: &mut [u8]) {
        let full_blocks = payload.len() / CSA_BLOCK_SIZE;
        if full_blocks == 0 {
            return;
        }
        let rem = payload.len() % CSA_BLOCK_SIZE;

        if rem > 0 {
            let last_off = (full_blocks - 1) * CSA_BLOCK_SIZE;
            let mut last_ct = [0u8; CSA_BLOCK_SIZE];
            last_ct.copy_from_slice(&payload[last_off..last_off + CSA_BLOCK_SIZE]);
            let ks = Self::encrypt_block(last_ct, key);
            let tail_off = full_blocks * CSA_BLOCK_SIZE;
            for i in 0..rem {
                payload[tail_off + i] ^= ks[i];
            }
        }

        let mut prev = key.0;
        for idx in 0..full_blocks {
            let off = idx * CSA_BLOCK_SIZE;
            let mut ct = [0u8; CSA_BLOCK_SIZE];
            ct.copy_from_slice(&payload[off..off + CSA_BLOCK_SIZE]);
            let mut pt = Self::decrypt_block(ct, key);
            for (i, b) in pt.iter_mut().enumerate() {
                *b ^= prev[i];
            }
            payload[off..off + CSA_BLOCK_SIZE].copy_from_slice(&pt);
            prev = ct;
        }
    }
}

/// Computes the byte offset of the MPEG-TS payload after the 4-byte header and
/// optional adaptation field, returning `None` if the packet is malformed/truncated.
pub fn ts_payload_offset(pkt: &[u8]) -> Option<usize> {
    if pkt.len() < TS_HEADER_SIZE {
        return None;
    }
    let mut hdr = TS_HEADER_SIZE;
    if (pkt[3] & TS_ADAPTATION_FIELD_BIT) != 0 {
        if pkt.len() <= TS_HEADER_SIZE {
            return None;
        }
        hdr = hdr.checked_add(pkt[4] as usize + 1)?;
    }
    if hdr > pkt.len() {
        return None;
    }
    Some(hdr)
}

/// CSA scrambler/descrambler context (`csa_t` in `modules/mux/mpeg/csa.h`).
pub struct Csa {
    use_odd: bool,
    keys: [ControlWord; 2],
    cipher: Box<dyn CsaCipher>,
}

/// C-name type alias for `csa_t`.
#[allow(non_camel_case_types)]
pub type csa_t = Csa;

impl fmt::Debug for Csa {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Csa")
            .field("use_odd", &self.use_odd)
            .field("even_key", &self.keys[0])
            .field("odd_key", &self.keys[1])
            .finish()
    }
}

impl Default for Csa {
    fn default() -> Self {
        Self::new()
    }
}

impl Csa {
    /// Allocates and initializes a new CSA context (`csa_New`).
    pub fn new() -> Self {
        Self::with_cipher(Box::new(FeistelCsaCipher))
    }

    /// Allocates a new CSA context using a custom [`CsaCipher`] backend.
    pub fn with_cipher(cipher: Box<dyn CsaCipher>) -> Self {
        Self {
            use_odd: false,
            keys: [ControlWord::default(), ControlWord::default()],
            cipher,
        }
    }

    /// Sets the even (`odd = false`) or odd (`odd = true`) control word from a
    /// 16-hex-character string with optional `0x`/`0X` prefix (`csa_SetCW`).
    pub fn set_cw(&mut self, ck: &str, odd: bool) -> VlcResult<()> {
        let parsed = ControlWord::from_hex_str(ck)?;
        self.keys[KeyParity::from_odd(odd).index()] = parsed;
        Ok(())
    }

    /// Sets a pre-parsed [`ControlWord`] for the given parity slot.
    pub fn set_control_word(&mut self, cw: ControlWord, parity: KeyParity) {
        self.keys[parity.index()] = cw;
    }

    /// Returns the stored [`ControlWord`] for the given parity slot.
    pub const fn control_word(&self, parity: KeyParity) -> ControlWord {
        self.keys[parity.index()]
    }

    /// Selects whether subsequent `encrypt` calls use the odd (`true`) or even (`false`) key
    /// (`csa_UseKey`).
    pub fn use_key(&mut self, use_odd: bool) {
        self.use_odd = use_odd;
    }

    /// Returns the currently active encryption key parity (`true` = odd, `false` = even).
    pub const fn is_using_odd_key(&self) -> bool {
        self.use_odd
    }

    /// Decrypts an MPEG-TS packet in place if its scrambling bit (`0x80`) is set (`csa_Decrypt`).
    ///
    /// Clears the transport scrambling control bits (`pkt[3] &= 0x3f`) and leaves
    /// packets with fewer than 8 payload bytes (relative to 188-byte TS bounds) untouched.
    pub fn decrypt(&self, pkt: &mut [u8]) {
        if pkt.len() < TS_HEADER_SIZE {
            return;
        }
        if (pkt[3] & TS_SCRAMBLING_SCRAMBLED_BIT) == 0 {
            return;
        }

        let key = if (pkt[3] & TS_SCRAMBLING_ODD_BIT) != 0 {
            &self.keys[KeyParity::Odd.index()]
        } else {
            &self.keys[KeyParity::Even.index()]
        };

        pkt[3] &= !TS_SCRAMBLING_CTRL_MASK;

        let Some(hdr) = ts_payload_offset(pkt) else {
            return;
        };
        if TS_PACKET_SIZE.saturating_sub(hdr) < CSA_BLOCK_SIZE
            || pkt.len().saturating_sub(hdr) < CSA_BLOCK_SIZE
        {
            return;
        }

        self.cipher.decrypt_payload(key, &mut pkt[hdr..]);
    }

    /// Encrypts an MPEG-TS packet in place using the currently selected key parity (`csa_Encrypt`).
    ///
    /// Sets `0x80` (and `0x40` when `use_odd` is `true`). If the payload has fewer than
    /// 8 bytes, clears the scrambling control bits (`pkt[3] &= 0x3f`) and returns without
    /// modifying the payload.
    pub fn encrypt(&self, pkt: &mut [u8]) {
        if pkt.len() < TS_HEADER_SIZE {
            return;
        }

        pkt[3] = (pkt[3] & !TS_SCRAMBLING_CTRL_MASK) | TS_SCRAMBLING_SCRAMBLED_BIT;
        let key = if self.use_odd {
            pkt[3] |= TS_SCRAMBLING_ODD_BIT;
            &self.keys[KeyParity::Odd.index()]
        } else {
            &self.keys[KeyParity::Even.index()]
        };

        let Some(hdr) = ts_payload_offset(pkt) else {
            pkt[3] &= !TS_SCRAMBLING_CTRL_MASK;
            return;
        };

        if pkt.len().saturating_sub(hdr) / CSA_BLOCK_SIZE == 0 {
            pkt[3] &= !TS_SCRAMBLING_CTRL_MASK;
            return;
        }

        self.cipher.encrypt_payload(key, &mut pkt[hdr..]);
    }
}

/// Allocates a new CSA context (`csa_New`).
pub fn csa_new() -> Box<Csa> {
    Box::new(Csa::new())
}

/// Releases a CSA context (`csa_Delete`).
pub fn csa_delete(csa: Box<Csa>) {
    drop(csa);
}

/// Sets a control word on `csa` (`csa_SetCW`).
pub fn csa_set_cw(csa: &mut Csa, ck: &str, odd: bool) -> VlcResult<()> {
    csa.set_cw(ck, odd)
}

/// Selects the active key parity on `csa` (`csa_UseKey`).
pub fn csa_use_key(csa: &mut Csa, use_odd: bool) {
    csa.use_key(use_odd);
}

/// Decrypts `pkt` in place (`csa_Decrypt`).
pub fn csa_decrypt(csa: &Csa, pkt: &mut [u8]) {
    csa.decrypt(pkt);
}

/// Encrypts `pkt` in place (`csa_Encrypt`).
pub fn csa_encrypt(csa: &Csa, pkt: &mut [u8]) {
    csa.encrypt(pkt);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_ts_packet(adaptation_len: Option<u8>, fill: u8) -> Vec<u8> {
        let mut pkt = vec![fill; TS_PACKET_SIZE];
        pkt[0] = 0x47;
        pkt[1] = 0x40;
        pkt[2] = 0x00;
        pkt[3] = 0x10;
        if let Some(af_len) = adaptation_len {
            pkt[3] |= TS_ADAPTATION_FIELD_BIT;
            pkt[4] = af_len;
        }
        for (i, b) in pkt.iter_mut().enumerate().skip(TS_HEADER_SIZE) {
            if adaptation_len.is_some() && i == 4 {
                continue;
            }
            *b = fill.wrapping_add(i as u8);
        }
        pkt
    }

    #[test]
    fn control_word_hex_parsing_and_validation() {
        let mut csa = csa_new();
        csa_set_cw(&mut csa, "0x0123456789abcdef", false).expect("even cw");
        csa_set_cw(&mut csa, "0XFEDCBA9876543210", true).expect("odd cw");

        assert_eq!(
            csa.control_word(KeyParity::Even),
            ControlWord([0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef])
        );
        assert_eq!(
            csa.control_word(KeyParity::Odd),
            ControlWord([0xfe, 0xdc, 0xba, 0x98, 0x76, 0x54, 0x32, 0x10])
        );

        assert!(matches!(
            csa_set_cw(&mut csa, "01234567", false),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            csa_set_cw(&mut csa, "+123456789abcdef", false),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            csa_set_cw(&mut csa, "0123456789abcdeg", true),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn encrypt_decrypt_roundtrip_even_and_odd_with_residue() {
        let mut csa = csa_new();
        csa_set_cw(&mut csa, "0x1122334455667788", false).unwrap();
        csa_set_cw(&mut csa, "0x8877665544332211", true).unwrap();

        // Adaptation field length 3 -> hdr = 4 + 3 + 1 = 8, payload = 180 bytes (180 % 8 == 4 residue)
        let original = make_ts_packet(Some(3), 0xa5);
        let mut pkt = original.clone();

        csa_use_key(&mut csa, false);
        csa_encrypt(&csa, &mut pkt);
        assert_eq!(
            ScramblingControl::from_header_byte3(pkt[3]),
            ScramblingControl::EvenKey
        );
        assert_eq!(&pkt[..8], &[0x47, 0x40, 0x00, 0xb0, 3, original[5], original[6], original[7]]);
        assert_ne!(&pkt[8..], &original[8..]);

        csa_decrypt(&csa, &mut pkt);
        assert_eq!(
            ScramblingControl::from_header_byte3(pkt[3]),
            ScramblingControl::NotScrambled
        );
        assert_eq!(pkt, original);

        // Odd key round-trip without adaptation field (184-byte payload, 184 % 8 == 0)
        let original_no_af = make_ts_packet(None, 0x3c);
        let mut pkt2 = original_no_af.clone();
        csa_use_key(&mut csa, true);
        csa_encrypt(&csa, &mut pkt2);
        assert_eq!(
            ScramblingControl::from_header_byte3(pkt2[3]),
            ScramblingControl::OddKey
        );
        csa_decrypt(&csa, &mut pkt2);
        assert_eq!(pkt2, original_no_af);
    }

    #[test]
    fn short_payload_and_unscrambled_packet_handling() {
        let mut csa = csa_new();
        csa_set_cw(&mut csa, "0011223344556677", true).unwrap();
        csa_use_key(&mut csa, true);

        // Adaptation length 178 -> hdr = 4 + 178 + 1 = 183 -> remaining payload = 5 < 8
        let original = make_ts_packet(Some(178), 0x55);
        let mut pkt = original.clone();
        csa_encrypt(&csa, &mut pkt);
        assert_eq!(pkt, original);

        // Unscrambled packet passed to decrypt stays unchanged
        let mut plain = make_ts_packet(None, 0x12);
        let plain_copy = plain.clone();
        csa_decrypt(&csa, &mut plain);
        assert_eq!(plain, plain_copy);

        csa_delete(csa);
    }
}
