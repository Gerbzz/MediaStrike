//! Pure-Rust port of `videolan/vlc` `src/network/http_auth.c` and `include/vlc_http.h`
//! (HTTP Basic and Digest Access Authentication as per RFC 2617).
//!
//! Upstream provenance:
//! - Source: `src/network/http_auth.c` (~484 LOC)
//! - Copyright (C) 2001-2008 VLC authors and VideoLAN
//! - Authors: Laurent Aimar, Christophe Massiot, Rémi Denis-Courmont, Antoine Cellerier
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with GPL-2.0-or-later.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::{VlcError, VlcResult};

/// Length in characters of an MD5 hex digest (excluding any C NUL terminator).
pub const VLC_HASH_MD5_DIGEST_HEX_LEN: usize = 32;

/// HTTP authentication state (`vlc_http_auth_t` from `include/vlc_http.h`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcHttpAuth {
    pub realm: Option<String>,
    pub domain: Option<String>,
    pub nonce: Option<String>,
    pub opaque: Option<String>,
    pub stale: Option<String>,
    pub algorithm: Option<String>,
    pub qop: Option<String>,
    pub i_nonce: i32,
    pub cnonce: Option<String>,
    /// Stored `H(A1)` value when `algorithm = "MD5-sess"`.
    pub ha1: Option<String>,
}

impl VlcHttpAuth {
    /// Creates a zero-initialized `VlcHttpAuth`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets all authentication state (`vlc_http_auth_Init`).
    pub fn init(&mut self) {
        *self = Self::default();
    }

    /// Releases and clears all authentication state (`vlc_http_auth_Deinit`).
    pub fn deinit(&mut self) {
        *self = Self::default();
    }

    /// Parses a `WWW-Authenticate` response header (`vlc_http_auth_ParseWwwAuthenticateHeader`).
    pub fn parse_www_authenticate_header(&mut self, header: &str) {
        vlc_http_auth_parse_www_authenticate_header(self, header);
    }

    /// Parses and validates an `Authentication-Info` response header
    /// (`vlc_http_auth_ParseAuthenticationInfoHeader`).
    pub fn parse_authentication_info_header(
        &mut self,
        header: &str,
        method: &str,
        path: Option<&str>,
        username: &str,
        password: &str,
    ) -> VlcResult<()> {
        vlc_http_auth_parse_authentication_info_header(
            self, header, method, path, username, password,
        )
    }

    /// Formats an `Authorization` request header (`vlc_http_auth_FormatAuthorizationHeader`).
    pub fn format_authorization_header(
        &mut self,
        method: &str,
        path: Option<&str>,
        username: &str,
        password: &str,
    ) -> VlcResult<String> {
        vlc_http_auth_format_authorization_header(self, method, path, username, password)
    }
}

/// Initializes `auth` to empty/default state (`vlc_http_auth_Init`).
pub fn vlc_http_auth_init(auth: &mut VlcHttpAuth) {
    auth.init();
}

/// Deinitializes and clears `auth` (`vlc_http_auth_Deinit`).
pub fn vlc_http_auth_deinit(auth: &mut VlcHttpAuth) {
    auth.deinit();
}

/// Extracts a quoted header parameter `PARAM="value"` (`AuthGetParam`).
///
/// If the parameter prefix is present without a closing quote, returns the
/// remainder of the header string to match upstream VLC's `AuthGetParamConcat`.
pub fn auth_get_param(header: &str, param: &str) -> Option<String> {
    let what = format!("{param}=\"");
    auth_get_param_concat(header, &what)
}

fn auth_get_param_concat(header: &str, what: &str) -> Option<String> {
    let idx = header.find(what)?;
    let rest = &header[idx + what.len()..];
    match rest.find('"') {
        Some(end) => Some(rest[..end].to_owned()),
        None => Some(rest.to_owned()),
    }
}

/// Extracts an unquoted header parameter `PARAM=value` up to `,` or end of string
/// (`AuthGetParamNoQuotes`).
pub fn auth_get_param_no_quotes(header: &str, param: &str) -> Option<String> {
    let what = format!("{param}=");
    auth_get_param_no_quotes_concat(header, &what)
}

fn auth_get_param_no_quotes_concat(header: &str, what: &str) -> Option<String> {
    let idx = header.find(what)?;
    let rest = &header[idx + what.len()..];
    match rest.find(',') {
        Some(end) => Some(rest[..end].to_owned()),
        None => Some(rest.to_owned()),
    }
}

static CNONCE_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Generates a 32-character lowercase hex MD5 cnonce (`GenerateCnonce`).
fn generate_cnonce() -> String {
    let mut seed = [0u8; 32];
    let seq = CNONCE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let now_nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id() as u64;
    let stack_addr = (&seed as *const [u8; 32]) as usize as u64;

    for chunk in seed.chunks_exact_mut(8) {
        let mut hasher = RandomState::new().build_hasher();
        hasher.write_u64(seq);
        hasher.write_u128(now_nanos);
        hasher.write_u64(pid);
        hasher.write_u64(stack_addr);
        let word = hasher.finish().to_le_bytes();
        chunk.copy_from_slice(&word);
    }

    Md5::digest_hex(&seed)
}

/// Computes an RFC 2617 Digest response hex string (`AuthDigest`).
fn auth_digest(
    auth: &mut VlcHttpAuth,
    method: &str,
    path: Option<&str>,
    username: &str,
    password: &str,
) -> VlcResult<String> {
    let realm = auth.realm.as_deref().ok_or_else(|| {
        VlcError::InvalidArg("Digest Authentication: Mandatory 'realm' value not available".into())
    })?;

    // H(A1)
    let ha1 = if let Some(ref cached_ha1) = auth.ha1 {
        cached_ha1.clone()
    } else {
        let mut md5 = Md5::new();
        md5.update(username.as_bytes());
        md5.update(b":");
        md5.update(realm.as_bytes());
        md5.update(b":");
        md5.update(password.as_bytes());
        let base_ha1 = md5.finalize_hex();

        if auth.algorithm.as_deref() == Some("MD5-sess") {
            let nonce = auth.nonce.as_deref().unwrap_or("");
            let cnonce = auth.cnonce.as_deref().unwrap_or("");
            let mut sess = Md5::new();
            sess.update(base_ha1.as_bytes());
            sess.update(b":");
            sess.update(nonce.as_bytes());
            sess.update(b":");
            sess.update(cnonce.as_bytes());
            let sess_ha1 = sess.finalize_hex();
            auth.ha1 = Some(sess_ha1.clone());
            sess_ha1
        } else {
            base_ha1
        }
    };

    // H(A2)
    let mut md5_a2 = Md5::new();
    if !method.is_empty() {
        md5_a2.update(method.as_bytes());
    }
    md5_a2.update(b":");
    match path {
        Some(p) => md5_a2.update(p.as_bytes()),
        None => md5_a2.update(b"/"),
    }
    if auth.qop.as_deref() == Some("auth-int") {
        // Upstream parity: TODO: Support for "qop=auth-int" hashes empty entity body.
        let ent = Md5::digest_hex(b"");
        md5_a2.update(b":");
        md5_a2.update(ent.as_bytes());
    }
    let ha2 = md5_a2.finalize_hex();

    // Request digest
    let nonce = auth.nonce.as_deref().unwrap_or("");
    let mut md5_req = Md5::new();
    md5_req.update(ha1.as_bytes());
    md5_req.update(b":");
    md5_req.update(nonce.as_bytes());
    md5_req.update(b":");

    if let Some(qop) = auth.qop.as_deref() {
        if qop == "auth" || qop == "auth-int" {
            let inonce = format!("{:08x}", auth.i_nonce as u32);
            let cnonce = auth.cnonce.as_deref().unwrap_or("");
            md5_req.update(inonce.as_bytes());
            md5_req.update(b":");
            md5_req.update(cnonce.as_bytes());
            md5_req.update(b":");
            md5_req.update(qop.as_bytes());
            md5_req.update(b":");
        }
    }

    md5_req.update(ha2.as_bytes());
    Ok(md5_req.finalize_hex())
}

fn strip_ascii_prefix_ignore_case<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let bytes = s.as_bytes();
    let pbytes = prefix.as_bytes();
    if bytes.len() >= pbytes.len() && bytes[..pbytes.len()].eq_ignore_ascii_case(pbytes) {
        Some(&s[pbytes.len()..])
    } else {
        None
    }
}

/// Parses an RFC 2617 `WWW-Authenticate` header (`vlc_http_auth_ParseWwwAuthenticateHeader`).
pub fn vlc_http_auth_parse_www_authenticate_header(auth: &mut VlcHttpAuth, header: &str) {
    const BASIC_PREFIX: &str = "Basic ";
    const DIGEST_PREFIX: &str = "Digest ";

    // FIXME (upstream): multiple auth methods can be listed (comma separated)
    if let Some(rest) = strip_ascii_prefix_ignore_case(header, BASIC_PREFIX) {
        // Basic Authentication Scheme
        auth.realm = auth_get_param(rest, "realm");
    } else if let Some(rest) = strip_ascii_prefix_ignore_case(header, DIGEST_PREFIX) {
        // Digest Access Authentication Scheme
        if auth.nonce.is_some() {
            // FIXME (upstream): already initialized with a nonce
            return;
        }

        auth.realm = auth_get_param(rest, "realm");
        auth.domain = auth_get_param(rest, "domain");
        auth.nonce = auth_get_param(rest, "nonce");
        auth.opaque = auth_get_param(rest, "opaque");
        auth.stale = auth_get_param_no_quotes(rest, "stale");
        auth.algorithm = auth_get_param_no_quotes(rest, "algorithm");
        auth.qop = auth_get_param(rest, "qop");
        auth.i_nonce = 0;

        // FIXME (upstream): parse the qop list; keep only first option
        if let Some(ref mut qop) = auth.qop {
            if let Some(comma_idx) = qop.find(',') {
                qop.truncate(comma_idx);
            }
        }
    }
}

/// Parses a hexadecimal integer matching C `strtol(s, NULL, 16)` semantics.
fn parse_hex_strtol(s: &str) -> i32 {
    let mut trimmed = s.trim_start();
    let mut negative = false;
    if let Some(rest) = trimmed.strip_prefix('-') {
        negative = true;
        trimmed = rest;
    } else if let Some(rest) = trimmed.strip_prefix('+') {
        trimmed = rest;
    }

    if let Some(rest) = trimmed.strip_prefix("0x").or_else(|| trimmed.strip_prefix("0X")) {
        trimmed = rest;
    }

    let mut acc: i64 = 0;
    for b in trimmed.bytes() {
        let digit = match b {
            b'0'..=b'9' => (b - b'0') as i64,
            b'a'..=b'f' => (b - b'a' + 10) as i64,
            b'A'..=b'F' => (b - b'A' + 10) as i64,
            _ => break,
        };
        acc = acc.saturating_mul(16).saturating_add(digit);
    }

    if negative {
        acc.wrapping_neg() as i32
    } else {
        acc as i32
    }
}

/// Parses an RFC 2617 `Authentication-Info` response header
/// (`vlc_http_auth_ParseAuthenticationInfoHeader`).
pub fn vlc_http_auth_parse_authentication_info_header(
    auth: &mut VlcHttpAuth,
    header: &str,
    method: &str,
    path: Option<&str>,
    username: &str,
    password: &str,
) -> VlcResult<()> {
    let nextnonce = auth_get_param(header, "nextnonce");
    let _qop = auth_get_param_no_quotes(header, "qop");
    let rspauth = auth_get_param(header, "rspauth");
    let cnonce = auth_get_param(header, "cnonce");
    let nc = auth_get_param_no_quotes(header, "nc");

    if let Some(ref cnonce_val) = cnonce {
        if auth.cnonce.as_deref() != Some(cnonce_val.as_str()) {
            return Err(VlcError::Generic(
                "HTTP Digest Access Authentication: server replied with a different client nonce value.".into(),
            ));
        }

        if let Some(ref nc_val) = nc {
            let parsed_nonce = parse_hex_strtol(nc_val);
            if parsed_nonce != auth.i_nonce {
                return Err(VlcError::Generic(
                    "HTTP Digest Access Authentication: server replied with a different nonce count value.".into(),
                ));
            }
        }

        let digest = auth_digest(auth, method, path, username, password)?;
        if rspauth.as_deref() != Some(digest.as_str()) {
            return Err(VlcError::Generic(format!(
                "HTTP Digest Access Authentication: server replied with an invalid response digest (expected value: {digest})."
            )));
        }
    }

    if let Some(new_nonce) = nextnonce {
        auth.nonce = Some(new_nonce);
    }

    Ok(())
}

/// Formats an HTTP `Authorization` header value (`vlc_http_auth_FormatAuthorizationHeader`).
pub fn vlc_http_auth_format_authorization_header(
    auth: &mut VlcHttpAuth,
    method: &str,
    path: Option<&str>,
    username: &str,
    password: &str,
) -> VlcResult<String> {
    if auth.nonce.is_some() {
        // Digest Access Authentication
        if let Some(ref alg) = auth.algorithm {
            if alg != "MD5" && alg != "MD5-sess" {
                return Err(VlcError::Generic(format!(
                    "Digest Access Authentication: Unknown algorithm '{alg}'"
                )));
            }
        }

        if auth.qop.is_some() || auth.cnonce.is_none() {
            auth.cnonce = Some(generate_cnonce());
        }

        auth.i_nonce = auth.i_nonce.wrapping_add(1);

        let response = auth_digest(auth, method, path, username, password)?;
        let realm = auth.realm.as_deref().unwrap_or("");
        let nonce = auth.nonce.as_deref().unwrap_or("");
        let uri = path.unwrap_or("/");

        let mut out = format!(
            "Digest username=\"{username}\", realm=\"{realm}\", nonce=\"{nonce}\", uri=\"{uri}\", response=\"{response}\", "
        );

        if let Some(ref alg) = auth.algorithm {
            out.push_str(&format!("algorithm=\"{alg}\", "));
        }
        if let Some(ref cnonce) = auth.cnonce {
            out.push_str(&format!("cnonce=\"{cnonce}\", "));
        }
        if let Some(ref opaque) = auth.opaque {
            out.push_str(&format!("opaque=\"{opaque}\", "));
        }
        if let Some(ref qop) = auth.qop {
            out.push_str(&format!("qop=\"{qop}\", "));
        }

        // "uglyhack" will be parsed as an unhandled extension
        let nc_key = if auth.i_nonce != 0 { "nc" } else { "uglyhack" };
        out.push_str(&format!("{nc_key}=\"{:08x}\"", auth.i_nonce as u32));
        Ok(out)
    } else {
        // Basic Access Authentication
        let creds = format!("{username}:{password}");
        let encoded = vlc_b64_encode(creds.as_bytes());
        Ok(format!("Basic {encoded}"))
    }
}

/// Standard RFC 4648 Base64 encoder (`vlc_b64_encode`).
pub fn vlc_b64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    let out_len = input.len().div_ceil(3) * 4;
    let mut out = String::with_capacity(out_len);

    for chunk in input.chunks(3) {
        let b0 = chunk[0];
        let b1 = if chunk.len() > 1 { chunk[1] } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] } else { 0 };

        out.push(TABLE[(b0 >> 2) as usize] as char);
        out.push(TABLE[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);

        if chunk.len() > 1 {
            out.push(TABLE[(((b1 & 0x0f) << 2) | (b2 >> 6)) as usize] as char);
        } else {
            out.push('=');
        }

        if chunk.len() > 2 {
            out.push(TABLE[(b2 & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }

    out
}

/// Pure-Rust RFC 1321 MD5 hasher replacing `vlc_hash_md5_t`.
#[derive(Clone, Debug)]
pub struct Md5 {
    state: [u32; 4],
    total_len: u64,
    buffer: [u8; 64],
    buf_len: usize,
}

impl Default for Md5 {
    fn default() -> Self {
        Self::new()
    }
}

impl Md5 {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
        5,  9, 14, 20, 5,  9, 14, 20, 5,  9, 14, 20, 5,  9, 14, 20,
        4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
        6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];

    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee,
        0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
        0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be,
        0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
        0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa,
        0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
        0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
        0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c,
        0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
        0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05,
        0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
        0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039,
        0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1,
        0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
    ];

    /// Initializes a new MD5 state (`vlc_hash_md5_Init`).
    pub fn new() -> Self {
        Self {
            state: [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476],
            total_len: 0,
            buffer: [0u8; 64],
            buf_len: 0,
        }
    }

    /// Absorbs input bytes (`vlc_hash_md5_Update`).
    pub fn update(&mut self, data: &[u8]) {
        self.total_len = self.total_len.wrapping_add(data.len() as u64);
        let mut offset = 0;

        if self.buf_len > 0 {
            let take = (64 - self.buf_len).min(data.len());
            self.buffer[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            offset += take;

            if self.buf_len == 64 {
                let block = self.buffer;
                Self::compress(&mut self.state, &block);
                self.buf_len = 0;
            }
        }

        while offset + 64 <= data.len() {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[offset..offset + 64]);
            Self::compress(&mut self.state, &block);
            offset += 64;
        }

        if offset < data.len() {
            let rem = data.len() - offset;
            self.buffer[..rem].copy_from_slice(&data[offset..]);
            self.buf_len = rem;
        }
    }

    /// Finalizes the MD5 digest as 16 raw bytes.
    pub fn finalize(mut self) -> [u8; 16] {
        let bit_len = self.total_len.wrapping_mul(8);
        self.update(&[0x80]);

        let pad_len = if self.buf_len <= 56 {
            56 - self.buf_len
        } else {
            64 - self.buf_len + 56
        };
        if pad_len > 0 {
            let zeros = [0u8; 64];
            self.update(&zeros[..pad_len]);
        }

        self.buffer[56..64].copy_from_slice(&bit_len.to_le_bytes());
        let block = self.buffer;
        Self::compress(&mut self.state, &block);

        let mut out = [0u8; 16];
        for (i, word) in self.state.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&word.to_le_bytes());
        }
        out
    }

    /// Finalizes the MD5 digest as a 32-character lowercase hex string (`vlc_hash_FinishHex`).
    pub fn finalize_hex(self) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let digest = self.finalize();
        let mut s = String::with_capacity(VLC_HASH_MD5_DIGEST_HEX_LEN);
        for b in digest {
            s.push(HEX[(b >> 4) as usize] as char);
            s.push(HEX[(b & 0x0f) as usize] as char);
        }
        s
    }

    /// One-shot MD5 hex digest convenience helper.
    pub fn digest_hex(data: &[u8]) -> String {
        let mut md5 = Self::new();
        md5.update(data);
        md5.finalize_hex()
    }

    fn compress(state: &mut [u32; 4], block: &[u8; 64]) {
        let mut m = [0u32; 16];
        for (i, chunk) in block.chunks_exact(4).enumerate() {
            m[i] = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_md5_and_base64_vectors() {
        // RFC 1321 MD5 test vectors
        assert_eq!(Md5::digest_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(Md5::digest_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            Md5::digest_hex(b"message digest"),
            "f96b697d7cb7938d525a2f31aaf161d0"
        );

        // RFC 4648 Base64 vectors + RFC 2617 Basic example
        assert_eq!(vlc_b64_encode(b""), "");
        assert_eq!(vlc_b64_encode(b"f"), "Zg==");
        assert_eq!(vlc_b64_encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(
            vlc_b64_encode(b"Aladdin:open sesame"),
            "QWxhZGRpbjpvcGVuIHNlc2FtZQ=="
        );
    }

    #[test]
    fn test_basic_auth_parse_and_format() {
        let mut auth = VlcHttpAuth::new();
        vlc_http_auth_parse_www_authenticate_header(&mut auth, "Basic realm=\"WallyWorld\"");
        assert_eq!(auth.realm.as_deref(), Some("WallyWorld"));
        assert!(auth.nonce.is_none());

        let header = vlc_http_auth_format_authorization_header(
            &mut auth,
            "GET",
            Some("/"),
            "Aladdin",
            "open sesame",
        )
        .expect("basic format succeeds");
        assert_eq!(header, "Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ==");

        vlc_http_auth_deinit(&mut auth);
        assert_eq!(auth, VlcHttpAuth::default());
    }

    #[test]
    fn test_digest_rfc2617_vector_and_header_parsing() {
        let mut auth = VlcHttpAuth::new();
        let www_auth = concat!(
            "Digest realm=\"testrealm@host.com\", ",
            "qop=\"auth,auth-int\", ",
            "nonce=\"dcd98b7102dd2f0e8b11d0f600bfb0c093\", ",
            "opaque=\"5ccc069c403ebaf9f0171e9517f40e41\""
        );
        auth.parse_www_authenticate_header(www_auth);
        assert_eq!(auth.realm.as_deref(), Some("testrealm@host.com"));
        // Upstream truncates qop list at first comma
        assert_eq!(auth.qop.as_deref(), Some("auth"));
        assert_eq!(
            auth.nonce.as_deref(),
            Some("dcd98b7102dd2f0e8b11d0f600bfb0c093")
        );
        assert_eq!(
            auth.opaque.as_deref(),
            Some("5ccc069c403ebaf9f0171e9517f40e41")
        );

        // RFC 2617 Section 3.5 canonical test vector
        auth.cnonce = Some("0a4f113b".into());
        auth.i_nonce = 1;
        let response = auth_digest(
            &mut auth,
            "GET",
            Some("/dir/index.html"),
            "Mufasa",
            "Circle Of Life",
        )
        .expect("digest computation succeeds");
        assert_eq!(response, "6629fae49393a05397450978507c4ef1");

        // Validate Authentication-Info with matching cnonce, nc, rspauth, and nextnonce
        let auth_info = format!(
            "nextnonce=\"next123\", qop=auth, rspauth=\"{response}\", cnonce=\"0a4f113b\", nc=00000001"
        );
        auth.parse_authentication_info_header(
            &auth_info,
            "GET",
            Some("/dir/index.html"),
            "Mufasa",
            "Circle Of Life",
        )
        .expect("Authentication-Info should validate");
        assert_eq!(auth.nonce.as_deref(), Some("next123"));
    }

    #[test]
    fn test_digest_format_md5_sess_and_error_cases() {
        let mut auth = VlcHttpAuth::new();
        auth.parse_www_authenticate_header(
            "Digest realm=\"example.com\", nonce=\"n1\", algorithm=MD5-sess, qop=\"auth\"",
        );
        let hdr = auth
            .format_authorization_header("GET", None, "user", "pass")
            .expect("MD5-sess format succeeds");
        assert!(hdr.starts_with("Digest username=\"user\", realm=\"example.com\", nonce=\"n1\", uri=\"/\", response=\""));
        assert!(hdr.contains("algorithm=\"MD5-sess\""));
        assert!(hdr.contains("nc=\"00000001\""));
        assert!(auth.ha1.is_some());
        assert_eq!(auth.cnonce.as_deref().map(str::len), Some(32));

        // Mismatched cnonce in Authentication-Info must error
        let err = auth
            .parse_authentication_info_header(
                "cnonce=\"wrong\", nc=00000001, rspauth=\"0000\"",
                "GET",
                None,
                "user",
                "pass",
            )
            .unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));

        // Unsupported algorithm must error
        let mut bad_auth = VlcHttpAuth::new();
        bad_auth.parse_www_authenticate_header(
            "Digest realm=\"example.com\", nonce=\"n1\", algorithm=SHA-256",
        );
        assert!(bad_auth
            .format_authorization_header("GET", Some("/"), "u", "p")
            .is_err());
    }
}
