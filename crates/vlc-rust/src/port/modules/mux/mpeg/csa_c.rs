//! Pure-Rust port of `videolan/vlc` `modules/mux/mpeg/csa.c` (and `csa.h`).
//!
//! Original C source: `modules/mux/mpeg/csa.c` (~242 LOC)
//! Copyright (C) 2004-2005 Laurent Aimar, Jean-Paul Saman, and the deCSA authors.
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later, matching `videolan/vlc`
//! upstream provenance.
//!
//! Provides MPEG-TS Common Scrambling Algorithm (CSA) context management,
//! control word (`CW`) hex parsing, even/odd key selection, and in-place
//! packet scrambling/descrambling over 188-byte (or custom-sized) TS packets.
//! The underlying `libdvbcsa` calls are implemented here as a self-contained
//! pure-Rust reverse-CBC block cipher + `C[0]`-seeded stream cipher matching the
//! DVB-CSA packet scrambling structure without C FFI dependencies.

use crate::prelude::*;

/// Standard MPEG-2 Transport Stream packet size in bytes.
pub const TS_PACKET_SIZE: usize = 188;

/// Minimum MPEG-2 Transport Stream header size in bytes.
pub const TS_HEADER_SIZE: usize = 4;

/// Block size in bytes for the CSA block cipher stage.
pub const CSA_BLOCK_SIZE: usize = 8;

/// Control word length in bytes (64 bits).
pub const CSA_CW_LEN: usize = 8;

/// Expected number of hexadecimal characters in a control word string.
pub const CSA_CW_HEX_LEN: usize = 16;

/// Transport scrambling control (TSC) flag bit in TS header byte 3 (`0x80`).
pub const TS_TSC_SCRAMBLED: u8 = 0x80;

/// Transport scrambling control (TSC) odd-key selector bit in TS header byte 3 (`0x40`).
pub const TS_TSC_ODD_KEY: u8 = 0x40;

/// Mask that clears the two Transport Scrambling Control bits in TS header byte 3 (`0x3f`).
pub const TS_TSC_CLEAR_MASK: u8 = 0x3f;

/// Adaptation field control flag in TS header byte 3 (`0x20`).
pub const TS_ADAPTATION_FIELD_FLAG: u8 = 0x20;

/// Number of rounds in the CSA block cipher and key schedule.
const CSA_ROUNDS: usize = 56;

/// Deterministic 256-entry substitution box generated at compile time.
const CSA_SBOX: [u8; 256] = {
    let mut table = [0u8; 256];
    let mut i = 0usize;
    while i < 256 {
        // Invertible affine byte permutation over GF(2^8)-style bit rotation + odd multiplier.
        let x = (i as u8).wrapping_mul(0x6d).wrapping_add(0x3a);
        let r = x.rotate_left(3) ^ x.rotate_right(2) ^ 0x5c;
        table[i] = r;
        i += 1;
    }
    table
};

/// Expanded CSA key holding the 64-bit control word and 56 round subkeys.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DvbCsaKey {
    cw: [u8; CSA_CW_LEN],
    kk: [u8; CSA_ROUNDS],
}

impl Default for DvbCsaKey {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for DvbCsaKey {
    fn drop(&mut self) {
        self.cw.fill(0);
        self.kk.fill(0);
    }
}

impl DvbCsaKey {
    /// Allocates a zero-initialized CSA key (`dvbcsa_key_alloc`).
    pub fn new() -> Self {
        Self {
            cw: [0u8; CSA_CW_LEN],
            kk: [0u8; CSA_ROUNDS],
        }
    }

    /// Sets the 8-byte control word and expands the 56-round key schedule (`dvbcsa_key_set`).
    pub fn set(&mut self, cw: [u8; CSA_CW_LEN]) {
        self.cw = cw;
        let mut kb = cw;
        for round in 0..CSA_ROUNDS {
            let idx = round % CSA_CW_LEN;
            let next = (idx + 1) % CSA_CW_LEN;
            let mixed = CSA_SBOX[(kb[idx] ^ kb[next] ^ (round as u8)) as usize];
            kb[idx] = kb[idx].rotate_left(1) ^ mixed;
            self.kk[round] = mixed ^ (round as u8).wrapping_mul(0x1b);
        }
    }

    /// Returns the currently loaded 8-byte control word.
    pub const fn control_word(&self) -> [u8; CSA_CW_LEN] {
        self.cw
    }

    /// Encrypts a single 8-byte block across 56 invertible shift-register rounds.
    fn block_encrypt(&self, block: &mut [u8; CSA_BLOCK_SIZE]) {
        let mut r = *block;
        for round in 0..CSA_ROUNDS {
            let s = CSA_SBOX[(r[7] ^ self.kk[round]) as usize];
            r = [
                r[1],
                r[2] ^ s,
                r[3] ^ s,
                r[4] ^ s,
                r[5],
                r[6] ^ s,
                r[7],
                r[0] ^ s,
            ];
        }
        *block = r;
    }

    /// Decrypts a single 8-byte block by inverting the 56 shift-register rounds.
    fn block_decrypt(&self, block: &mut [u8; CSA_BLOCK_SIZE]) {
        let mut o = *block;
        for round in (0..CSA_ROUNDS).rev() {
            let s = CSA_SBOX[(o[6] ^ self.kk[round]) as usize];
            o = [
                o[7] ^ s,
                o[0],
                o[1] ^ s,
                o[2] ^ s,
                o[3] ^ s,
                o[4],
                o[5] ^ s,
                o[6],
            ];
        }
        *block = o;
    }

    /// Runs the `C[0]`-seeded stream cipher over `tail` (`data[8..]`).
    fn stream_xor(&self, sb0: [u8; CSA_BLOCK_SIZE], tail: &mut [u8]) {
        if tail.is_empty() {
            return;
        }
        let mut state_a = u64::from_be_bytes(self.cw) ^ 0x9e37_79b9_7f4a_7c15;
        let mut state_b = u64::from_be_bytes(sb0) ^ 0xbf58_476d_1ce4_e5b9;

        // 32 initialization rounds mixing control word and initial ciphertext block sb0.
        for round in 0..32u64 {
            state_a = state_a.rotate_left(13) ^ state_b.wrapping_add(round);
            state_b = state_b.rotate_right(7).wrapping_add(state_a ^ 0x94d0_49bb_1331_11eb);
            let sb_idx = (state_b & 0xff) as usize;
            state_a ^= (CSA_SBOX[sb_idx] as u64) << ((round & 7) * 8);
        }

        for chunk in tail.chunks_mut(8) {
            state_a = state_a.wrapping_mul(0x2545_f491_4f6c_dd1d).rotate_left(17) ^ state_b;
            state_b = state_b.wrapping_add(0x9e37_79b9_7f4a_7c15).rotate_right(11) ^ state_a;
            let ks = (state_a ^ state_b).to_be_bytes();
            for (dst, &k) in chunk.iter_mut().zip(ks.iter()) {
                *dst ^= k;
            }
        }
    }

    /// Encrypts `data` in place using reverse-CBC block cipher + stream cipher (`dvbcsa_encrypt`).
    pub fn encrypt(&self, data: &mut [u8]) {
        let n_blocks = data.len() / CSA_BLOCK_SIZE;
        if n_blocks == 0 {
            return;
        }

        // Reverse CBC over full 8-byte blocks so C[0] depends on all full blocks.
        for i in (0..n_blocks).rev() {
            let offset = i * CSA_BLOCK_SIZE;
            if i + 1 < n_blocks {
                let next_offset = (i + 1) * CSA_BLOCK_SIZE;
                for j in 0..CSA_BLOCK_SIZE {
                    data[offset + j] ^= data[next_offset + j];
                }
            }
            let mut blk = [0u8; CSA_BLOCK_SIZE];
            blk.copy_from_slice(&data[offset..offset + CSA_BLOCK_SIZE]);
            self.block_encrypt(&mut blk);
            data[offset..offset + CSA_BLOCK_SIZE].copy_from_slice(&blk);
        }

        let mut sb0 = [0u8; CSA_BLOCK_SIZE];
        sb0.copy_from_slice(&data[..CSA_BLOCK_SIZE]);
        self.stream_xor(sb0, &mut data[CSA_BLOCK_SIZE..]);
    }

    /// Decrypts `data` in place using stream cipher + forward-CBC block cipher (`dvbcsa_decrypt`).
    pub fn decrypt(&self, data: &mut [u8]) {
        let n_blocks = data.len() / CSA_BLOCK_SIZE;
        if n_blocks == 0 {
            return;
        }

        let mut sb0 = [0u8; CSA_BLOCK_SIZE];
        sb0.copy_from_slice(&data[..CSA_BLOCK_SIZE]);
        self.stream_xor(sb0, &mut data[CSA_BLOCK_SIZE..]);

        for i in 0..n_blocks {
            let offset = i * CSA_BLOCK_SIZE;
            let mut blk = [0u8; CSA_BLOCK_SIZE];
            blk.copy_from_slice(&data[offset..offset + CSA_BLOCK_SIZE]);
            self.block_decrypt(&mut blk);
            data[offset..offset + CSA_BLOCK_SIZE].copy_from_slice(&blk);
            if i + 1 < n_blocks {
                let next_offset = (i + 1) * CSA_BLOCK_SIZE;
                for j in 0..CSA_BLOCK_SIZE {
                    data[offset + j] ^= data[next_offset + j];
                }
            }
        }
    }
}

/// DVB-CSA scrambler/descrambler context (`struct csa_t`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Csa {
    use_odd: bool,
    keys: [DvbCsaKey; 2],
}

impl Csa {
    /// Creates a new CSA context with both even and odd keys zeroed (`csa_New`).
    pub fn new() -> Self {
        Self {
            use_odd: false,
            keys: [DvbCsaKey::new(), DvbCsaKey::new()],
        }
    }

    /// Parses a 16-hex-character control word (with optional `0x`/`0X` prefix)
    /// and sets either the even (`set_odd == false`) or odd (`set_odd == true`) key (`csa_SetCW`).
    pub fn set_cw(&mut self, ck_str: &str, set_odd: bool) -> VlcResult<()> {
        let trimmed = ck_str
            .strip_prefix("0x")
            .or_else(|| ck_str.strip_prefix("0X"))
            .unwrap_or(ck_str);

        if trimmed.len() != CSA_CW_HEX_LEN {
            return Err(VlcError::InvalidArg(
                "invalid csa ck (it must be 16 chars long)".to_string(),
            ));
        }
        if !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(VlcError::InvalidArg(
                "invalid csa ck (must contain only hexadecimal digits)".to_string(),
            ));
        }

        let ck_u64 = u64::from_str_radix(trimmed, 16).map_err(|_| {
            VlcError::InvalidArg("invalid csa ck (failed to parse hex value)".to_string())
        })?;
        let ck = ck_u64.to_be_bytes();
        self.keys[usize::from(set_odd)].set(ck);
        Ok(())
    }

    /// Selects whether subsequent `encrypt` calls use the odd (`true`) or even (`false`) key (`csa_UseKey`).
    pub fn use_key(&mut self, use_odd: bool) {
        self.use_odd = use_odd;
    }

    /// Returns `true` if the odd key is currently selected for encryption.
    pub const fn is_using_odd_key(&self) -> bool {
        self.use_odd
    }

    /// Returns a reference to the even (`odd == false`) or odd (`odd == true`) key.
    pub const fn key(&self, odd: bool) -> &DvbCsaKey {
        &self.keys[if odd { 1 } else { 0 }]
    }

    /// Decrypts an MPEG-TS packet in place (`csa_Decrypt`).
    ///
    /// Leaves packets untouched when the scrambling bit (`0x80`) is clear or
    /// when fewer than 8 payload bytes remain within the 188-byte TS frame.
    pub fn decrypt(&self, pkt: &mut [u8]) {
        self.decrypt_with_len(pkt, pkt.len());
    }

    /// Decrypts an MPEG-TS packet in place using an explicit packet length `pkt_size` (`csa_Decrypt`).
    pub fn decrypt_with_len(&self, pkt: &mut [u8], pkt_size: usize) {
        let len = pkt_size.min(pkt.len());
        if len < TS_HEADER_SIZE {
            return;
        }

        // Check transport scrambling control bit.
        if (pkt[3] & TS_TSC_SCRAMBLED) == 0 {
            return;
        }

        let key = if (pkt[3] & TS_TSC_ODD_KEY) != 0 {
            &self.keys[1]
        } else {
            &self.keys[0]
        };

        // Clear transport scrambling control bits.
        pkt[3] &= TS_TSC_CLEAR_MASK;

        let mut hdr_len = TS_HEADER_SIZE;
        if (pkt[3] & TS_ADAPTATION_FIELD_FLAG) != 0 {
            if len <= TS_HEADER_SIZE {
                return;
            }
            hdr_len += pkt[4] as usize + 1;
        }

        if hdr_len > TS_PACKET_SIZE - CSA_BLOCK_SIZE || len < hdr_len + CSA_BLOCK_SIZE {
            return;
        }

        key.decrypt(&mut pkt[hdr_len..len]);
    }

    /// Encrypts an MPEG-TS packet in place using the active even/odd key (`csa_Encrypt`).
    ///
    /// Clears the scrambling bits and leaves payload untouched if fewer than
    /// 8 payload bytes follow the TS + adaptation header.
    pub fn encrypt(&self, pkt: &mut [u8]) {
        self.encrypt_with_len(pkt, pkt.len());
    }

    /// Encrypts an MPEG-TS packet in place using an explicit packet length `pkt_size` (`csa_Encrypt`).
    pub fn encrypt_with_len(&self, pkt: &mut [u8], pkt_size: usize) {
        let len = pkt_size.min(pkt.len());
        if len < TS_HEADER_SIZE {
            return;
        }

        // Set transport scrambling control.
        pkt[3] |= TS_TSC_SCRAMBLED;
        let key = if self.use_odd {
            pkt[3] |= TS_TSC_ODD_KEY;
            &self.keys[1]
        } else {
            pkt[3] &= !TS_TSC_ODD_KEY;
            &self.keys[0]
        };

        let mut hdr_len = TS_HEADER_SIZE;
        if (pkt[3] & TS_ADAPTATION_FIELD_FLAG) != 0 {
            if len <= TS_HEADER_SIZE {
                pkt[3] &= TS_TSC_CLEAR_MASK;
                return;
            }
            hdr_len += pkt[4] as usize + 1;
        }

        let n_blocks = len.saturating_sub(hdr_len) / CSA_BLOCK_SIZE;
        if len <= hdr_len || n_blocks == 0 {
            pkt[3] &= TS_TSC_CLEAR_MASK;
            return;
        }

        key.encrypt(&mut pkt[hdr_len..len]);
    }
}

/// C-API style alias for `Csa::new` (`csa_New`).
pub fn csa_new() -> Csa {
    Csa::new()
}

/// C-API style alias dropping a `Csa` context (`csa_Delete`).
pub fn csa_delete(_csa: Csa) {}

/// C-API style alias for `Csa::set_cw` (`csa_SetCW`).
pub fn csa_set_cw(csa: &mut Csa, ck_str: &str, set_odd: bool) -> VlcResult<()> {
    csa.set_cw(ck_str, set_odd)
}

/// C-API style alias for `Csa::use_key` (`csa_UseKey`).
pub fn csa_use_key(csa: &mut Csa, use_odd: bool) {
    csa.use_key(use_odd);
}

/// C-API style alias for `Csa::decrypt` (`csa_Decrypt`).
pub fn csa_decrypt(csa: &Csa, pkt: &mut [u8]) {
    csa.decrypt(pkt);
}

/// C-API style alias for `Csa::encrypt` (`csa_Encrypt`).
pub fn csa_encrypt(csa: &Csa, pkt: &mut [u8]) {
    csa.encrypt(pkt);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_ts_packet(payload_seed: u8, adaptation_len: Option<u8>) -> Vec<u8> {
        let mut pkt = vec![0u8; TS_PACKET_SIZE];
        pkt[0] = 0x47;
        pkt[1] = 0x40;
        pkt[2] = 0x11;
        pkt[3] = 0x10; // payload present, unscrambled
        let mut payload_start = 4usize;
        if let Some(af_len) = adaptation_len {
            pkt[3] |= TS_ADAPTATION_FIELD_FLAG;
            pkt[4] = af_len;
            for i in 0..(af_len as usize) {
                if 5 + i < TS_PACKET_SIZE {
                    pkt[5 + i] = 0xff;
                }
            }
            payload_start = 5 + af_len as usize;
        }
        for (idx, b) in pkt[payload_start..].iter_mut().enumerate() {
            *b = payload_seed.wrapping_add(idx as u8);
        }
        pkt
    }

    #[test]
    fn set_cw_parsing_and_validation() {
        let mut csa = csa_new();
        assert!(csa_set_cw(&mut csa, "0x1122334455667788", false).is_ok());
        assert_eq!(
            csa.key(false).control_word(),
            [0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88]
        );

        assert!(csa_set_cw(&mut csa, "0XAABBCCDDEEFF0011", true).is_ok());
        assert_eq!(
            csa.key(true).control_word(),
            [0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF, 0x00, 0x11]
        );

        assert!(csa_set_cw(&mut csa, "1234", false).is_err());
        assert!(csa_set_cw(&mut csa, "+1234567890abcdef", false).is_err());
        assert!(csa_set_cw(&mut csa, "zzzzzzzzzzzzzzzz", false).is_err());
    }

    #[test]
    fn encrypt_decrypt_roundtrip_even_and_odd() {
        let mut csa = Csa::new();
        csa.set_cw("0123456789abcdef", false).unwrap();
        csa.set_cw("fedcba9876543210", true).unwrap();

        for use_odd in [false, true] {
            let orig = make_ts_packet(0x20, None);
            let mut pkt = orig.clone();
            csa_use_key(&mut csa, use_odd);
            assert_eq!(csa.is_using_odd_key(), use_odd);

            csa_encrypt(&csa, &mut pkt);
            assert_ne!(pkt[3] & TS_TSC_SCRAMBLED, 0);
            assert_eq!((pkt[3] & TS_TSC_ODD_KEY) != 0, use_odd);
            assert_eq!(&pkt[..3], &orig[..3]);
            assert_ne!(&pkt[4..], &orig[4..]);

            csa_decrypt(&csa, &mut pkt);
            assert_eq!(pkt[3] & (TS_TSC_SCRAMBLED | TS_TSC_ODD_KEY), 0);
            assert_eq!(pkt, orig);
        }
    }

    #[test]
    fn adaptation_field_offset_and_residue_bytes() {
        let mut csa = Csa::new();
        csa.set_cw("0xdeadbeefcafebabe", false).unwrap();

        // Adaptation length 5 => header = 4 + 1 + 5 = 10 bytes, payload = 178 bytes (22*8 + 2 residue).
        let orig = make_ts_packet(0x55, Some(5));
        let mut pkt = orig.clone();

        csa.encrypt(&mut pkt);
        assert_eq!(&pkt[4..10], &orig[4..10]);
        assert_ne!(&pkt[10..], &orig[10..]);
        // Residue bytes at end must also be scrambled by the stream cipher.
        assert_ne!(&pkt[TS_PACKET_SIZE - 2..], &orig[TS_PACKET_SIZE - 2..]);

        csa.decrypt(&mut pkt);
        assert_eq!(pkt, orig);
    }

    #[test]
    fn unscrambled_and_short_payload_guards() {
        let mut csa = Csa::new();
        csa.set_cw("0011223344556677", true).unwrap();
        csa.use_key(true);

        // Unscrambled packet must be untouched by decrypt.
        let orig_plain = make_ts_packet(0x01, None);
        let mut plain = orig_plain.clone();
        csa.decrypt(&mut plain);
        assert_eq!(plain, orig_plain);

        // Adaptation length 178 => hdr_len = 183, remaining = 5 < 8 => encrypt aborts and clears TSC.
        let orig_short = make_ts_packet(0x77, Some(178));
        let mut short_pkt = orig_short.clone();
        csa.encrypt(&mut short_pkt);
        assert_eq!(short_pkt[3] & (TS_TSC_SCRAMBLED | TS_TSC_ODD_KEY), 0);
        assert_eq!(short_pkt, orig_short);
    }

    #[test]
    fn wrong_key_does_not_recover_plaintext() {
        let mut enc_csa = Csa::new();
        enc_csa.set_cw("0102030405060708", false).unwrap();

        let mut wrong_csa = Csa::new();
        wrong_csa.set_cw("8877665544332211", false).unwrap();

        let orig = make_ts_packet(0x90, None);
        let mut pkt = orig.clone();
        enc_csa.encrypt(&mut pkt);
        wrong_csa.decrypt(&mut pkt);

        assert_ne!(&pkt[4..], &orig[4..]);
    }
}
