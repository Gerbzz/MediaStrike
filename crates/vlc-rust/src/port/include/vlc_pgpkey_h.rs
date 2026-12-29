//! Pure-Rust port of `videolan/vlc` `include/vlc_pgpkey.h`:
//! VideoLAN PGP public key used to verify release signatures.
//!
//! Upstream provenance: `videolan/vlc` `include/vlc_pgpkey.h`,
//! licensed under LGPL-2.1-or-later / GPL-2.0-or-later.
//!
//! We trust this public key, and by extension, also keys signed by it.
//! The embedded key is an OpenPGP v4 RSA-4096 primary key
//! ("VideoLAN Release Signing Key (2026)", created on 2026-09-14).

use crate::prelude::*;
use std::fmt::Write as _;

/// OpenPGP v4 64-bit long key ID for the VideoLAN Release Signing Key (2026).
pub const VIDEOLAN_PUBLIC_KEY_LONGID: [u8; 8] = [
    0x1D, 0x77, 0xC0, 0xAE, 0x83, 0x5B, 0x91, 0x1E,
];

/// Upstream C symbol alias for [`VIDEOLAN_PUBLIC_KEY_LONGID`].
#[allow(non_upper_case_globals)]
pub const videolan_public_key_longid: [u8; 8] = VIDEOLAN_PUBLIC_KEY_LONGID;

/// Key creation date recorded in `include/vlc_pgpkey.h`.
pub const VIDEOLAN_PUBLIC_KEY_CREATED: &str = "2026-09-14";

/// Public key distribution URL noted in `include/vlc_pgpkey.h`.
pub const VIDEOLAN_PUBLIC_KEY_URL: &str = "http://download.videolan.org/pub/keys/";

/// ASCII-armored OpenPGP v4 RSA-4096 public key block (`videolan_public_key`).
pub const VIDEOLAN_PUBLIC_KEY_ARMOR: &str = concat!(
    "-----BEGIN PGP PUBLIC KEY BLOCK-----\n",
    "\n",
    "mQINBGqngYUBEADETQiomfQGsYJXlYynUZ0hrzgH5YlYq1qhXAIRrhcupN2eNUPl\n",
    "+Yx0usbWhe4+a0jizrK1Gukc8rtVq7MpgapQSfj/39Q/rjzoR/UDcE//WNAs1DhO\n",
    "A7TNkWeDCwINjKOKhypHMuqMxAo6Ax35VDc2rHW3Q0XPJJF9Pxl+SyRz4gCR43a4\n",
    "ZZZHRveJElC8aq+hyu0rirdA5VpTc4Ha2avbgBKI3cu7xUvuRH4i4yF3dJH+C4Qn\n",
    "Gf/4XqsI26FfT9OgcEh4lfhUQLAucJwXwPtfTsv6+QmwU+JyzMhfy8mYc46r3OSX\n",
    "DHr+jU39cBWMChDgNSPiTUqFU+d7fUVtUgold6orV8iB9NhqpP4yQ+b0UszDqyak\n",
    "rZsOgxedWbL6B67D804FgUUWyHjG8oNYahgLhLGDymTtmw4J7J3GE5eQV1u0K3sL\n",
    "6NaXZAnT44Knhq/iaA2rmgGwH1a58p3v7Q33n8tCcu0DI//8ytiWmJdTPooXVOCD\n",
    "txJsYht4HARQR+GiKPBl25p4Nolh4xCX3PtVJKeHWYOglEs8BCCLNcrUfky/zExa\n",
    "rT6eE/oXQ++kUC30XiW8oRquCkCfVsRr+gWuRQLbXFhDGbLdeDWuL2Z0dam/L+lr\n",
    "kJbel8m4BwMLZhrKskLiyGmLfbX72LfvrM917OOd4SKIZP4whlxfb/KJTwARAQAB\n",
    "tDlWaWRlb0xBTiBSZWxlYXNlIFNpZ25pbmcgS2V5IDIwMjYgPHZpZGVvbGFuQHZp\n",
    "ZGVvbGFuLm9yZz6JAlcEEwEKAEECGwMFCRLMAwAFCwkIBwIGFQoJCAsCBBYCAwEC\n",
    "HgECF4AWIQSjQf12hNvB/9abwlodd8Cug1uRHgUCaqkwaQIZAQAKCRAdd8Cug1uR\n",
    "HvOKD/wIHt7eerEmEda5tevwgrVRc3SpfIcNQXPVw3F66sX0YseToFz/ov8FsrK2\n",
    "WKiM4EGKsvrzySspUyvkukCUJ+J6A5ZjaFPGdFu6DXkx7opxIaSSgMESkxUgT6/F\n",
    "c0cVprnpnXU0hugjVQFpkvFE2+wivAiyNliOOWaGiCAl0adrM7k0Q+BJZ38LIgYR\n",
    "ZYRD7g7zjWRHBvosboPGLsmjPvz3SmG/h+dgPgK1ABvHDRUgTfsoRCDfrmhCYpsv\n",
    "lxAo+070OIiI6yyi1+lVKdtdqidzsjsel+L9InvsEvmvPj7b0eeMwx4niXOWqLHM\n",
    "9KFG8NLIZ9kCr3XtQ8CA2WYqNzjlvJhetcOzOE+ZdNsbvWMKrRVhYCxWV9+7Ez8u\n",
    "IS35xcDhWyOdxmYLzfzxHDA0QOOQC+BJGVdUlnOyzA2XcZ0/0Ajqxl7ToPcvR3ga\n",
    "+tGqywHjetATbQBfZg8Sro2AxJtq/UKfjTAi9MeAER52Pz7SuTVNvMkjSjlTpdgd\n",
    "1pCFQh8afEJ0ZZAKo63GxE4PtmUCuGH04zr1xD91sQHTLgjJOqL+2gVdzs+Li2xZ\n",
    "JXim5XH2g3tcQb2bCdNSp78b216nqa9S9DfQsIHez2dp+cJ+vot6bKglD/sqsPNm\n",
    "gtlZ8hRR13f++XgRyJW8CWEqOuyU5thd1QKpaQkjhJQwogBMTw==\n",
    "=e7qD\n",
    "-----END PGP PUBLIC KEY BLOCK-----\n",
);

/// Raw ASCII bytes of [`VIDEOLAN_PUBLIC_KEY_ARMOR`].
pub const VIDEOLAN_PUBLIC_KEY: &[u8] = VIDEOLAN_PUBLIC_KEY_ARMOR.as_bytes();

/// Upstream C symbol alias for [`VIDEOLAN_PUBLIC_KEY`].
#[allow(non_upper_case_globals)]
pub const videolan_public_key: &[u8] = VIDEOLAN_PUBLIC_KEY;

/// RFC 4880 Section 6.1 CRC-24 initial seed.
pub const OPENPGP_CRC24_INIT: u32 = 0xB7_04CE;

/// RFC 4880 Section 6.1 CRC-24 generator polynomial.
pub const OPENPGP_CRC24_POLY: u32 = 0x186_4CFB;

const ARMOR_BEGIN: &str = "-----BEGIN PGP PUBLIC KEY BLOCK-----";
const ARMOR_END: &str = "-----END PGP PUBLIC KEY BLOCK-----";

/// Formats [`VIDEOLAN_PUBLIC_KEY_LONGID`] as a 16-character uppercase hexadecimal string.
pub fn videolan_public_key_longid_hex() -> String {
    let mut out = String::with_capacity(VIDEOLAN_PUBLIC_KEY_LONGID.len() * 2);
    for byte in VIDEOLAN_PUBLIC_KEY_LONGID {
        let _ = write!(&mut out, "{byte:02X}");
    }
    out
}

/// Computes the 24-bit OpenPGP ASCII-armor checksum defined in RFC 4880 Section 6.1.
pub fn openpgp_crc24(data: &[u8]) -> u32 {
    let mut crc = OPENPGP_CRC24_INIT;
    for &byte in data {
        crc ^= (byte as u32) << 16;
        for _ in 0..8 {
            crc <<= 1;
            if (crc & 0x100_0000) != 0 {
                crc ^= OPENPGP_CRC24_POLY;
            }
        }
    }
    crc & 0xFF_FFFF
}

fn decode_b64_char(b: u8) -> VlcResult<u8> {
    match b {
        b'A'..=b'Z' => Ok(b - b'A'),
        b'a'..=b'z' => Ok(b - b'a' + 26),
        b'0'..=b'9' => Ok(b - b'0' + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        _ => Err(VlcError::InvalidArg(format!(
            "invalid base64 byte 0x{b:02X} in PGP armor"
        ))),
    }
}

fn decode_b64(input: &[u8]) -> VlcResult<Vec<u8>> {
    if input.len() % 4 != 0 {
        return Err(VlcError::InvalidArg(
            "base64 payload length is not a multiple of 4".to_string(),
        ));
    }
    let mut out = Vec::with_capacity((input.len() / 4) * 3);
    let num_chunks = input.len() / 4;
    for (idx, chunk) in input.chunks_exact(4).enumerate() {
        let is_last = idx + 1 == num_chunks;
        let a = decode_b64_char(chunk[0])?;
        let b = decode_b64_char(chunk[1])?;
        let pad_c = chunk[2] == b'=';
        let pad_d = chunk[3] == b'=';

        if (pad_c || pad_d) && !is_last {
            return Err(VlcError::InvalidArg(
                "unexpected base64 padding before final quartet".to_string(),
            ));
        }
        if pad_c && !pad_d {
            return Err(VlcError::InvalidArg(
                "malformed base64 padding in final quartet".to_string(),
            ));
        }

        let c = if pad_c { 0 } else { decode_b64_char(chunk[2])? };
        let d = if pad_d { 0 } else { decode_b64_char(chunk[3])? };
        let packed = ((a as u32) << 18) | ((b as u32) << 12) | ((c as u32) << 6) | (d as u32);

        out.push(((packed >> 16) & 0xFF) as u8);
        if !pad_c {
            out.push(((packed >> 8) & 0xFF) as u8);
        }
        if !pad_d {
            out.push((packed & 0xFF) as u8);
        }
    }
    Ok(out)
}

/// Parses an RFC 4880 ASCII-armored `PGP PUBLIC KEY BLOCK`, verifies its `=XXXX` CRC-24
/// checksum when present, and returns the decoded OpenPGP binary packet bytes.
pub fn decode_armored_public_key(armor: &str) -> VlcResult<Vec<u8>> {
    let mut lines = armor.lines().map(|l| l.trim_end_matches('\r'));

    let begin_found = lines.by_ref().any(|line| line == ARMOR_BEGIN);
    if !begin_found {
        return Err(VlcError::InvalidArg(
            "missing OpenPGP public key armor begin header".to_string(),
        ));
    }

    let mut in_headers = true;
    let mut b64_body = Vec::new();
    let mut expected_crc: Option<u32> = None;
    let mut end_found = false;

    for line in lines {
        if line == ARMOR_END {
            end_found = true;
            break;
        }
        if in_headers {
            if line.is_empty() {
                in_headers = false;
            }
            continue;
        }
        if let Some(crc_str) = line.strip_prefix('=') {
            let crc_bytes = decode_b64(crc_str.trim().as_bytes())?;
            if crc_bytes.len() != 3 {
                return Err(VlcError::InvalidArg(
                    "OpenPGP armor CRC-24 line must decode to 3 bytes".to_string(),
                ));
            }
            expected_crc = Some(
                ((crc_bytes[0] as u32) << 16)
                    | ((crc_bytes[1] as u32) << 8)
                    | (crc_bytes[2] as u32),
            );
            continue;
        }
        for b in line.bytes() {
            if !b.is_ascii_whitespace() {
                b64_body.push(b);
            }
        }
    }

    if !end_found {
        return Err(VlcError::InvalidArg(
            "missing OpenPGP public key armor end footer".to_string(),
        ));
    }
    if b64_body.is_empty() {
        return Err(VlcError::InvalidArg(
            "empty OpenPGP public key armor payload".to_string(),
        ));
    }

    let decoded = decode_b64(&b64_body)?;
    if let Some(expected) = expected_crc {
        let actual = openpgp_crc24(&decoded);
        if actual != expected {
            return Err(VlcError::Generic(format!(
                "OpenPGP armor CRC-24 mismatch: expected 0x{expected:06X}, got 0x{actual:06X}"
            )));
        }
    }

    Ok(decoded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_videolan_public_key_longid() {
        assert_eq!(
            VIDEOLAN_PUBLIC_KEY_LONGID,
            [0x1D, 0x77, 0xC0, 0xAE, 0x83, 0x5B, 0x91, 0x1E]
        );
        assert_eq!(videolan_public_key_longid, VIDEOLAN_PUBLIC_KEY_LONGID);
        assert_eq!(videolan_public_key_longid_hex(), "1D77C0AE835B911E");
    }

    #[test]
    fn test_videolan_public_key_armor_markers() {
        assert!(VIDEOLAN_PUBLIC_KEY_ARMOR.starts_with("-----BEGIN PGP PUBLIC KEY BLOCK-----\n\n"));
        assert!(VIDEOLAN_PUBLIC_KEY_ARMOR.ends_with("-----END PGP PUBLIC KEY BLOCK-----\n"));
        assert!(VIDEOLAN_PUBLIC_KEY_ARMOR.contains("\n=e7qD\n"));
        assert_eq!(videolan_public_key, VIDEOLAN_PUBLIC_KEY_ARMOR.as_bytes());
        assert_eq!(VIDEOLAN_PUBLIC_KEY_CREATED, "2026-09-14");
    }

    #[test]
    fn test_decode_embedded_videolan_public_key_and_crc24() {
        let packets = decode_armored_public_key(VIDEOLAN_PUBLIC_KEY_ARMOR)
            .expect("embedded VideoLAN PGP public key must decode and pass CRC-24");
        assert!(packets.len() > 500);
        // First packet is an old-format OpenPGP Tag 6 (Public-Key) packet with 2-octet length.
        assert_eq!(packets[0], 0x99);
        // OpenPGP v4 primary key version octet.
        assert_eq!(packets[3], 4);
    }

    #[test]
    fn test_decode_armored_public_key_rejects_corrupt_crc_and_missing_headers() {
        let corrupted = VIDEOLAN_PUBLIC_KEY_ARMOR.replace("=e7qD", "=AAAA");
        let err = decode_armored_public_key(&corrupted).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));

        let missing_header = "mQINBGqngYUB\n-----END PGP PUBLIC KEY BLOCK-----\n";
        assert!(matches!(
            decode_armored_public_key(missing_header),
            Err(VlcError::InvalidArg(_))
        ));

        let bad_b64 = concat!(
            "-----BEGIN PGP PUBLIC KEY BLOCK-----\n",
            "\n",
            "!!!!\n",
            "-----END PGP PUBLIC KEY BLOCK-----\n",
        );
        assert!(matches!(
            decode_armored_public_key(bad_b64),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
