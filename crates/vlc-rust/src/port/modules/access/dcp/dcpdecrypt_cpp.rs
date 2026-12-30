//! Pure-Rust port of `videolan/vlc` `modules/access/dcp/dcpdecrypt.cpp`.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/access/dcp/dcpdecrypt.cpp` (and companion declarations in
//!   `modules/access/dcp/dcpparser.h`)
//! - Copyright (C) 2013 VLC authors and VideoLAN
//! - Author: Simona-Marinela Prodea
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//! - Notes: DER private-key parsing (`RsaKey::parse_tag` / `RsaKey::read_der`) mirrors
//!   libgcrypt `tests/fipsdrv.c` as used in upstream VLC.
//!
//! Handles encrypted Digital Cinema Package (DCP) Key Delivery Messages (KDMs):
//! - Parsing `<DCinemaSecurityMessage>` / `<AuthenticatedPrivate>` / `<EncryptedKey>` /
//!   `<CipherValue>` XML structures
//! - Loading unencrypted PKCS#1 PEM/DER RSA private keys (`priv.key`)
//! - RSA-OAEP (SHA-1, MGF1-SHA1) decryption of KDM `CipherValue` payloads
//! - Extracting SMPTE (138-byte, SMPTE 430-1-2006 Section 6.1.2) and Interop (134-byte)
//!   AES-128 key UUIDs and key material

use std::cmp::Ordering;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::prelude::*;

/// Expected 16-byte RSA plaintext Structure ID (hex) for KDM-encrypted AES keys
/// (SMPTE 430-1-2006, Section 6.1.2).
pub const RSA_STRUCTURE_ID_HEX: &str = "f1dc124460169a0e85bc300642f866ab";

/// Expected 16-byte RSA plaintext Structure ID bytes for KDM-encrypted AES keys.
pub const RSA_STRUCTURE_ID: [u8; 16] = [
    0xf1, 0xdc, 0x12, 0x44, 0x60, 0x16, 0x9a, 0x0e,
    0x85, 0xbc, 0x30, 0x06, 0x42, 0xf8, 0x66, 0xab,
];

/// Decrypted KDM `CipherValue` plaintext length for SMPTE DCPs.
pub const KDM_PLAINTEXT_LEN_SMPTE: usize = 138;

/// Decrypted KDM `CipherValue` plaintext length for Interop DCPs.
pub const KDM_PLAINTEXT_LEN_INTEROP: usize = 134;

/// Length of an AES-128 content key in bytes.
pub const AES_KEY_LEN: usize = 16;

/// PEM header tag for unencrypted PKCS#1 RSA private keys.
pub const PEM_RSA_HEADER: &str = "-----BEGIN RSA PRIVATE KEY-----";

/// PEM footer tag for unencrypted PKCS#1 RSA private keys.
pub const PEM_RSA_FOOTER: &str = "-----END RSA PRIVATE KEY-----";

/// Default private key filename inside the VLC user configuration directory.
pub const PRIV_KEY_FILENAME: &str = "priv.key";

/// ASN.1 DER tag number for INTEGER (`RSAKey::TAG_INTEGER`).
pub const TAG_INTEGER: u64 = 2;

/// ASN.1 DER tag number for SEQUENCE (`RSAKey::TAG_SEQUENCE`).
pub const TAG_SEQUENCE: u64 = 16;

/// SHA-1 digest size in bytes (used by RSA-OAEP in KDM / XML-Enc).
const SHA1_LEN: usize = 20;

/// Creates a printable, RFC 4122-conforming `urn:uuid:...` string from 16 bytes.
///
/// Mirrors `createUUID()` in `dcpdecrypt.cpp`.
pub fn create_uuid(bytes: &[u8]) -> VlcResult<String> {
    if bytes.len() < 16 {
        return Err(VlcError::InvalidArg(format!(
            "UUID requires 16 bytes, got {}",
            bytes.len()
        )));
    }
    let mut uuid = String::with_capacity(9 + 36);
    uuid.push_str("urn:uuid:");
    for (i, &b) in bytes[..16].iter().enumerate() {
        use std::fmt::Write as _;
        let _ = write!(uuid, "{b:02x}");
        if matches!(i, 3 | 5 | 7 | 9) {
            uuid.push('-');
        }
    }
    Ok(uuid)
}

/// XML token type emitted by [`KdmXmlReader`], mirroring VLC `XML_READER_*` constants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XmlNodeType {
    /// Opening XML element (`XML_READER_STARTELEM`).
    StartElem,
    /// Closing XML element (`XML_READER_ENDELEM`).
    EndElem,
    /// Character data node (`XML_READER_TEXT`).
    Text,
}

/// Minimal XML node reader abstraction mirroring VLC's `XmlFile::ReadNextNode` /
/// `XmlFile::ReadEndNode`.
pub trait KdmXmlReader {
    /// Advances to the next significant XML node, returning `None` at EOF.
    fn read_next_node(&mut self) -> VlcResult<Option<(XmlNodeType, String)>>;

    /// Reads text content up to the matching closing element `tag_name`.
    fn read_end_node(&mut self, tag_name: &str) -> VlcResult<String>;
}

/// Self-contained, zero-dependency XML tokenizer for KDM XML documents.
#[derive(Debug, Clone)]
pub struct SliceXmlReader<'a> {
    input: &'a str,
    pos: usize,
    pending_end: Option<String>,
}

impl<'a> SliceXmlReader<'a> {
    /// Creates a new XML reader over `input`.
    pub fn new(input: &'a str) -> Self {
        Self {
            input,
            pos: 0,
            pending_end: None,
        }
    }

    fn rest(&self) -> &'a str {
        &self.input[self.pos..]
    }

    fn local_name(raw: &str) -> String {
        let trimmed = raw.trim();
        trimmed
            .rsplit_once(':')
            .map(|(_, local)| local)
            .unwrap_or(trimmed)
            .to_string()
    }

    fn unescape_xml(raw: &str) -> String {
        if !raw.contains('&') {
            return raw.to_string();
        }
        let mut out = String::with_capacity(raw.len());
        let mut i = 0;
        let bytes = raw.as_bytes();
        while i < bytes.len() {
            if bytes[i] == b'&' {
                let tail = &raw[i..];
                if tail.starts_with("&amp;") {
                    out.push('&');
                    i += 5;
                    continue;
                } else if tail.starts_with("&lt;") {
                    out.push('<');
                    i += 4;
                    continue;
                } else if tail.starts_with("&gt;") {
                    out.push('>');
                    i += 4;
                    continue;
                } else if tail.starts_with("&quot;") {
                    out.push('"');
                    i += 6;
                    continue;
                } else if tail.starts_with("&apos;") {
                    out.push('\'');
                    i += 6;
                    continue;
                }
            }
            if let Some(ch) = raw[i..].chars().next() {
                out.push(ch);
                i += ch.len_utf8();
            } else {
                break;
            }
        }
        out
    }
}

impl KdmXmlReader for SliceXmlReader<'_> {
    fn read_next_node(&mut self) -> VlcResult<Option<(XmlNodeType, String)>> {
        if let Some(end_tag) = self.pending_end.take() {
            return Ok(Some((XmlNodeType::EndElem, end_tag)));
        }

        loop {
            let rest = self.rest();
            if rest.is_empty() {
                return Ok(None);
            }

            if rest.starts_with("<!--") {
                let Some(end) = rest.find("-->") else {
                    return Err(VlcError::InvalidArg("unterminated XML comment".into()));
                };
                self.pos += end + 3;
                continue;
            }

            if rest.starts_with("<?") {
                let Some(end) = rest.find("?>") else {
                    return Err(VlcError::InvalidArg(
                        "unterminated XML processing instruction".into(),
                    ));
                };
                self.pos += end + 2;
                continue;
            }

            if rest.starts_with("<![CDATA[") {
                let Some(end) = rest.find("]]>") else {
                    return Err(VlcError::InvalidArg("unterminated CDATA section".into()));
                };
                let text = &rest[9..end];
                self.pos += end + 3;
                if !text.trim().is_empty() {
                    return Ok(Some((XmlNodeType::Text, text.to_string())));
                }
                continue;
            }

            if rest.starts_with("<!") {
                let Some(end) = rest.find('>') else {
                    return Err(VlcError::InvalidArg("unterminated XML declaration".into()));
                };
                self.pos += end + 1;
                continue;
            }

            if rest.starts_with("</") {
                let Some(end) = rest.find('>') else {
                    return Err(VlcError::InvalidArg("unterminated XML end tag".into()));
                };
                let raw_name = rest[2..end].trim();
                self.pos += end + 1;
                if raw_name.is_empty() {
                    return Err(VlcError::InvalidArg("empty XML end tag".into()));
                }
                return Ok(Some((XmlNodeType::EndElem, Self::local_name(raw_name))));
            }

            if rest.starts_with('<') {
                let Some(end) = rest.find('>') else {
                    return Err(VlcError::InvalidArg("unterminated XML start tag".into()));
                };
                let inner = rest[1..end].trim();
                self.pos += end + 1;
                let (self_closing, body) = if let Some(stripped) = inner.strip_suffix('/') {
                    (true, stripped.trim())
                } else {
                    (false, inner)
                };
                let raw_name = body
                    .split(|c: char| c.is_ascii_whitespace())
                    .next()
                    .unwrap_or("");
                if raw_name.is_empty() {
                    return Err(VlcError::InvalidArg("empty XML start tag".into()));
                }
                let local = Self::local_name(raw_name);
                if self_closing {
                    self.pending_end = Some(local.clone());
                }
                return Ok(Some((XmlNodeType::StartElem, local)));
            }

            let next_lt = rest.find('<').unwrap_or(rest.len());
            let text = &rest[..next_lt];
            self.pos += next_lt;
            if text.trim().is_empty() {
                continue;
            }
            return Ok(Some((XmlNodeType::Text, Self::unescape_xml(text))));
        }
    }

    fn read_end_node(&mut self, tag_name: &str) -> VlcResult<String> {
        let mut value = String::new();
        while let Some((node_type, node_text)) = self.read_next_node()? {
            match node_type {
                XmlNodeType::Text => value.push_str(&node_text),
                XmlNodeType::EndElem if node_text == tag_name => return Ok(value),
                _ => {
                    return Err(VlcError::Generic(format!(
                        "unexpected node while reading end of <{tag_name}>"
                    )));
                }
            }
        }
        Err(VlcError::Generic(format!(
            "unexpected EOF while reading end of <{tag_name}>"
        )))
    }
}

/// ASN.1 DER TLV header information, mirroring `RSAKey::tag_info`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TagInfo {
    /// ASN.1 object class (0 = Universal, 1 = Application, 2 = Context-specific, 3 = Private).
    pub class_: u8,
    /// Decoded ASN.1 tag number.
    pub tag: u64,
    /// Value length in octets.
    pub length: usize,
    /// Header length in octets (tag + length bytes).
    pub nhdr: usize,
    /// Whether indefinite length encoding (`0x80`) was used.
    pub ndef: bool,
    /// Whether the constructed bit (`0x20`) is set.
    pub cons: bool,
}

/// Decrypted KDM container holding parsed [`AesKey`] entries, mirroring `KDM` in `dcpdecrypt.cpp`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Kdm {
    /// Extracted AES-128 content keys from `<AuthenticatedPrivate>`.
    pub keys: Vec<AesKey>,
}

impl Kdm {
    /// Creates an empty `Kdm`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the parsed AES keys.
    pub fn keys(&self) -> &[AesKey] {
        &self.keys
    }

    /// Parses a KDM XML string using either an explicit [`RsaKey`] or the default `priv.key`.
    pub fn parse_str(&mut self, xml: &str, rsa_key: Option<&RsaKey>) -> VlcResult<()> {
        let mut reader = SliceXmlReader::new(xml);
        self.parse(&mut reader, rsa_key)
    }

    /// Reads and parses a KDM XML file from disk.
    pub fn parse_file(&mut self, path: &Path, rsa_key: Option<&RsaKey>) -> VlcResult<()> {
        let xml = fs::read_to_string(path).map_err(|e| {
            VlcError::Io(format!(
                "failed to open KDM XML file {}: {e}",
                path.display()
            ))
        })?;
        self.parse_str(&xml, rsa_key)
    }

    /// Parses a KDM from any [`KdmXmlReader`], mirroring `KDM::Parse`.
    pub fn parse<R: KdmXmlReader>(
        &mut self,
        reader: &mut R,
        rsa_key: Option<&RsaKey>,
    ) -> VlcResult<()> {
        self.keys.clear();

        let Some((first_type, first_node)) = reader.read_next_node()? else {
            return Err(VlcError::Generic("not a valid XML KDM".into()));
        };
        if first_type != XmlNodeType::StartElem || first_node != "DCinemaSecurityMessage" {
            return Err(VlcError::Generic("not a valid XML KDM".into()));
        }

        while let Some((node_type, node_name)) = reader.read_next_node()? {
            if node_type == XmlNodeType::StartElem && node_name == "AuthenticatedPrivate" {
                self.parse_private(reader, &node_name, node_type, rsa_key)?;
                break;
            }
        }

        if self.keys.is_empty() {
            return Err(VlcError::Generic("Key list empty".into()));
        }

        Ok(())
    }

    /// Parses `<AuthenticatedPrivate>`, mirroring `KDM::ParsePrivate`.
    fn parse_private<R: KdmXmlReader>(
        &mut self,
        reader: &mut R,
        expected_node: &str,
        expected_type: XmlNodeType,
        rsa_key: Option<&RsaKey>,
    ) -> VlcResult<()> {
        if expected_type != XmlNodeType::StartElem || expected_node != "AuthenticatedPrivate" {
            return Err(VlcError::Generic(
                "error while parsing AuthenticatedPrivate portion of KDM".into(),
            ));
        }

        while let Some((node_type, node_name)) = reader.read_next_node()? {
            match node_type {
                XmlNodeType::StartElem => {
                    if node_name != "EncryptedKey" {
                        return Err(VlcError::Generic(
                            "error while parsing AuthenticatedPrivate portion of KDM".into(),
                        ));
                    }
                    let mut key = AesKey::new();
                    key.parse(reader, &node_name, node_type, rsa_key)?;
                    self.keys.push(key);
                }
                XmlNodeType::EndElem => {
                    if node_name == expected_node {
                        return Ok(());
                    }
                }
                XmlNodeType::Text => {
                    return Err(VlcError::Generic(
                        "error while parsing AuthenticatedPrivate portion of KDM".into(),
                    ));
                }
            }
        }

        Err(VlcError::Generic(
            "error while parsing AuthenticatedPrivate portion of KDM".into(),
        ))
    }
}

/// Decrypted AES-128 key entry from a KDM, mirroring `AESKey` in `dcpdecrypt.cpp`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AesKey {
    /// Key UUID formatted as `"urn:uuid:..."` (`s_key_id`).
    pub key_id: String,
    /// Raw 16-byte AES-128 key (`ps_key`).
    pub key: [u8; AES_KEY_LEN],
}

impl AesKey {
    /// Creates an empty `AesKey`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the extracted Key UUID (`getKeyId()`).
    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    /// Returns the 16-byte AES key (`getKey()`).
    pub fn key(&self) -> &[u8; AES_KEY_LEN] {
        &self.key
    }

    /// Parses an `<EncryptedKey>` XML subtree, mirroring `AESKey::Parse`.
    pub fn parse<R: KdmXmlReader>(
        &mut self,
        reader: &mut R,
        expected_node: &str,
        expected_type: XmlNodeType,
        rsa_key: Option<&RsaKey>,
    ) -> VlcResult<()> {
        if expected_type != XmlNodeType::StartElem || expected_node != "EncryptedKey" {
            return Err(VlcError::Generic("error while parsing EncryptedKey".into()));
        }

        while let Some((node_type, node_name)) = reader.read_next_node()? {
            match node_type {
                XmlNodeType::StartElem => {
                    if node_name == "CipherValue" {
                        let cipher_value = reader.read_end_node(&node_name)?;
                        match rsa_key {
                            Some(key) => self.decrypt_rsa_with_key(&cipher_value, key)?,
                            None => self.decrypt_rsa(&cipher_value)?,
                        }
                    }
                }
                XmlNodeType::EndElem => {
                    if node_name == expected_node {
                        return Ok(());
                    }
                }
                XmlNodeType::Text => {
                    return Err(VlcError::Generic("error while parsing EncryptedKey".into()));
                }
            }
        }

        Err(VlcError::Generic("error while parsing EncryptedKey".into()))
    }

    /// Decrypts a Base64-encoded RSA-OAEP `CipherValue` using the default `priv.key`,
    /// mirroring `AESKey::decryptRSA`.
    pub fn decrypt_rsa(&mut self, cipher_text_b64: &str) -> VlcResult<()> {
        let mut rsa_key = RsaKey::new();
        rsa_key.set_path()?;
        rsa_key.read_pem()?;
        self.decrypt_rsa_with_key(cipher_text_b64, &rsa_key)
    }

    /// Decrypts a Base64-encoded RSA-OAEP `CipherValue` using the provided [`RsaKey`].
    pub fn decrypt_rsa_with_key(&mut self, cipher_text_b64: &str, rsa_key: &RsaKey) -> VlcResult<()> {
        let cleaned: String = cipher_text_b64
            .chars()
            .filter(|c| !c.is_ascii_whitespace())
            .collect();

        let cipher_text = b64_decode(&cleaned)
            .map_err(|e| VlcError::Generic(format!("could not decode cipher from Base64: {e}")))?;

        let plain_text = rsa_key.decrypt_oaep_sha1(&cipher_text)?;

        match plain_text.len() {
            KDM_PLAINTEXT_LEN_SMPTE => self.extract_info(&plain_text, true),
            KDM_PLAINTEXT_LEN_INTEROP => self.extract_info(&plain_text, false),
            _ => Err(VlcError::Generic(
                "CipherValue field length does not match SMPTE nor Interop standards".into(),
            )),
        }
    }

    /// Extracts and saves the AES key UUID and 16-byte key from decrypted plaintext,
    /// mirroring `AESKey::extractInfo` (SMPTE 430-1-2006, Section 6.1.2).
    pub fn extract_info(&mut self, plain_text: &[u8], smpte: bool) -> VlcResult<()> {
        let expected_len = if smpte {
            KDM_PLAINTEXT_LEN_SMPTE
        } else {
            KDM_PLAINTEXT_LEN_INTEROP
        };
        if plain_text.len() < expected_len {
            return Err(VlcError::InvalidArg(format!(
                "decrypted plaintext too short: expected at least {expected_len}, got {}",
                plain_text.len()
            )));
        }

        let mut pos = 0usize;

        // Check 16-byte Structure ID ("f1dc124460169a0e85bc300642f866ab")
        let mut struct_id_hex = String::with_capacity(32);
        for &b in &plain_text[pos..pos + 16] {
            use std::fmt::Write as _;
            let _ = write!(struct_id_hex, "{b:02x}");
        }
        if struct_id_hex != RSA_STRUCTURE_ID_HEX {
            return Err(VlcError::Generic(
                "incorrect RSA structure ID: KDM may be broken".into(),
            ));
        }
        pos += 16;

        // Skip thumbprint + CPL ID (36 bytes)
        pos += 36;

        // Only SMPTE DCPs include the 4-byte "KeyType" field
        if smpte {
            pos += 4;
        }

        // Extract the 16-byte AES key UUID
        self.key_id = create_uuid(&plain_text[pos..pos + 16]).map_err(|_| {
            VlcError::Generic("error while extracting AES Key UUID".into())
        })?;
        pos += 16;

        // Skip KeyEpoch / validity window fields (50 bytes)
        pos += 50;

        // Extract the 16-byte AES key
        self.key.copy_from_slice(&plain_text[pos..pos + AES_KEY_LEN]);
        Ok(())
    }
}

/// PKCS#1 RSA private key loader and RSA-OAEP (SHA-1) decryptor,
/// mirroring `RSAKey` in `dcpdecrypt.cpp`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RsaKey {
    path: Option<PathBuf>,
    n: BigUint,
    e: BigUint,
    d: BigUint,
    p: BigUint,
    q: BigUint,
    dmp1: BigUint,
    dmq1: BigUint,
    u: BigUint,
    loaded: bool,
}

impl RsaKey {
    /// Creates an uninitialized `RsaKey`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Resolves the default `priv.key` path inside the VLC user configuration directory,
    /// mirroring `RSAKey::setPath`.
    pub fn set_path(&mut self) -> VlcResult<()> {
        let config_dir = vlc_user_config_dir()?;
        self.path = Some(config_dir.join(PRIV_KEY_FILENAME));
        Ok(())
    }

    /// Sets an explicit private key file path.
    pub fn set_path_explicit(&mut self, path: impl Into<PathBuf>) {
        self.path = Some(path.into());
    }

    /// Returns the configured private key path, if set.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Returns `true` if a valid RSA private key has been parsed.
    pub fn is_loaded(&self) -> bool {
        self.loaded
    }

    /// Returns the RSA modulus size in bytes.
    pub fn modulus_bytes(&self) -> usize {
        self.n.byte_len()
    }

    /// Reads an unencrypted PKCS#1 PEM-encoded RSA private key from `self.path`,
    /// mirroring `RSAKey::readPEM`.
    pub fn read_pem(&mut self) -> VlcResult<()> {
        let path = self
            .path
            .as_ref()
            .ok_or_else(|| VlcError::NotFound("private key path not set".into()))?;
        let contents = fs::read_to_string(path).map_err(|e| {
            VlcError::Io(format!(
                "could not open private key file {}: {e}",
                path.display()
            ))
        })?;
        self.read_pem_str(&contents)
    }

    /// Parses an unencrypted PKCS#1 PEM-encoded RSA private key from a string.
    pub fn read_pem_str(&mut self, pem: &str) -> VlcResult<()> {
        let mut lines = pem.lines();

        let first_line = lines
            .next()
            .ok_or_else(|| VlcError::Generic("could not read private key file".into()))?
            .trim_end_matches('\r');
        if first_line != PEM_RSA_HEADER {
            return Err(VlcError::Generic(
                "unexpected header tag found in private key file".into(),
            ));
        }

        let mut data_b64 = String::new();
        let mut found_footer = false;
        for line in lines {
            let trimmed = line.trim_end_matches('\r');
            if trimmed == PEM_RSA_FOOTER {
                found_footer = true;
                break;
            }
            data_b64.push_str(trimmed.trim());
        }

        if !found_footer {
            return Err(VlcError::Generic(
                "error while reading private key file; footer tag may be missing".into(),
            ));
        }

        let data_der = b64_decode(&data_b64)
            .map_err(|e| VlcError::Generic(format!("could not decode from Base64: {e}")))?;

        self.read_der(&data_der)
    }

    /// Parses PKCS#1 DER-encoded RSA private key bytes, mirroring `RSAKey::readDER`.
    pub fn read_der(&mut self, der: &[u8]) -> VlcResult<()> {
        let mut cursor = der;

        let seq_tag = Self::parse_tag(&mut cursor)?;
        if seq_tag.tag != TAG_SEQUENCE || seq_tag.class_ != 0 || !seq_tag.cons || seq_tag.ndef {
            return Err(VlcError::Generic(
                "could not parse ASN1 structure; key might be corrupted".into(),
            ));
        }

        let ver_tag = Self::parse_tag(&mut cursor)?;
        if ver_tag.tag != TAG_INTEGER || ver_tag.class_ != 0 || ver_tag.cons || ver_tag.ndef {
            return Err(VlcError::Generic(
                "could not parse ASN1 structure; key might be corrupted".into(),
            ));
        }
        if ver_tag.length != 1 || cursor.first().copied() != Some(0) {
            return Err(VlcError::Generic(
                "could not parse ASN1 structure; key might be corrupted".into(),
            ));
        }
        cursor = &cursor[ver_tag.length..];

        let mut key_params: [BigUint; 8] = Default::default();
        for (i, slot) in key_params.iter_mut().enumerate() {
            let int_tag = Self::parse_tag(&mut cursor)?;
            if int_tag.tag != TAG_INTEGER || int_tag.class_ != 0 || int_tag.cons || int_tag.ndef {
                return Err(VlcError::Generic(
                    "could not parse ASN1 structure; key might be corrupted".into(),
                ));
            }
            if cursor.len() < int_tag.length {
                return Err(VlcError::Generic(format!(
                    "error scanning RSA parameter {i}: truncated DER integer"
                )));
            }
            *slot = BigUint::from_be_bytes(&cursor[..int_tag.length]);
            cursor = &cursor[int_tag.length..];
        }

        let [n, e, d, mut p, mut q, mut dmp1, mut dmq1, mut u] = key_params;

        // Convert from OpenSSL parameter ordering to OpenPGP order:
        // check that p < q; if not swap p and q and recompute u = p^-1 mod q.
        if p > q {
            std::mem::swap(&mut p, &mut q);
            std::mem::swap(&mut dmp1, &mut dmq1);
            u = p.mod_inv(&q)?;
        }

        if n.is_zero() || d.is_zero() {
            return Err(VlcError::Generic(
                "invalid RSA private key: zero modulus or exponent".into(),
            ));
        }

        self.n = n;
        self.e = e;
        self.d = d;
        self.p = p;
        self.q = q;
        self.dmp1 = dmp1;
        self.dmq1 = dmq1;
        self.u = u;
        self.loaded = true;
        Ok(())
    }

    /// Parses one ASN.1 DER TLV header from `buffer`, advancing `buffer` past the header.
    ///
    /// Mirrors `RSAKey::parseTag` (from libgcrypt `tests/fipsdrv.c`).
    pub fn parse_tag(buffer: &mut &[u8]) -> VlcResult<TagInfo> {
        let mut buf = *buffer;
        let mut ti = TagInfo::default();

        let Some((&first, rest)) = buf.split_first() else {
            return Err(VlcError::Generic("premature EOF parsing ASN.1 tag".into()));
        };
        buf = rest;
        ti.nhdr += 1;

        ti.class_ = (first & 0xc0) >> 6;
        ti.cons = (first & 0x20) != 0;
        let mut tag = u64::from(first & 0x1f);

        if tag == 0x1f {
            tag = 0;
            loop {
                let Some((&b, rest)) = buf.split_first() else {
                    return Err(VlcError::Generic("premature EOF parsing long ASN.1 tag".into()));
                };
                buf = rest;
                ti.nhdr += 1;
                tag = tag
                    .checked_shl(7)
                    .ok_or_else(|| VlcError::Generic("ASN.1 tag overflow".into()))?
                    | u64::from(b & 0x7f);
                if (b & 0x80) == 0 {
                    break;
                }
            }
        }
        ti.tag = tag;

        let Some((&len_byte, rest)) = buf.split_first() else {
            return Err(VlcError::Generic(
                "premature EOF parsing ASN.1 length".into(),
            ));
        };
        buf = rest;
        ti.nhdr += 1;

        if (len_byte & 0x80) == 0 {
            ti.length = usize::from(len_byte);
        } else if len_byte == 0x80 {
            ti.ndef = true;
        } else if len_byte == 0xff {
            return Err(VlcError::Generic("forbidden ASN.1 length value 0xff".into()));
        } else {
            let count = usize::from(len_byte & 0x7f);
            let mut len: usize = 0;
            for _ in 0..count {
                let Some((&b, rest)) = buf.split_first() else {
                    return Err(VlcError::Generic(
                        "premature EOF parsing multi-byte ASN.1 length".into(),
                    ));
                };
                buf = rest;
                ti.nhdr += 1;
                len = len
                    .checked_shl(8)
                    .ok_or_else(|| VlcError::Generic("ASN.1 length overflow".into()))?
                    | usize::from(b);
            }
            ti.length = len;
        }

        if ti.class_ == 0 && ti.tag == 0 {
            ti.length = 0;
        }

        if ti.length > buf.len() {
            return Err(VlcError::Generic(
                "ASN.1 value length exceeds remaining buffer".into(),
            ));
        }

        *buffer = buf;
        Ok(ti)
    }

    /// Performs RSA-OAEP (SHA-1, MGF1-SHA1, empty label) decryption on `ciphertext`.
    pub fn decrypt_oaep_sha1(&self, ciphertext: &[u8]) -> VlcResult<Vec<u8>> {
        if !self.loaded {
            return Err(VlcError::Generic("RSA private key not loaded".into()));
        }
        let k = self.modulus_bytes();
        if k < 2 * SHA1_LEN + 2 {
            return Err(VlcError::Generic(
                "RSA modulus too small for OAEP-SHA1".into(),
            ));
        }
        if ciphertext.is_empty() || ciphertext.len() > k {
            return Err(VlcError::Generic(format!(
                "invalid ciphertext length {} for {k}-byte RSA modulus",
                ciphertext.len()
            )));
        }

        let c = BigUint::from_be_bytes(ciphertext);
        if c >= self.n {
            return Err(VlcError::Generic(
                "ciphertext integer representative out of range".into(),
            ));
        }

        let m = self.rsadp(&c)?;
        let em = m.to_be_bytes_padded(k)?;
        oaep_sha1_decode(&em, b"")
    }

    fn rsadp(&self, c: &BigUint) -> VlcResult<BigUint> {
        if !self.p.is_zero()
            && !self.q.is_zero()
            && !self.dmp1.is_zero()
            && !self.dmq1.is_zero()
        {
            // CRT decryption: compute m1 = c^dmp1 mod p, m2 = c^dmq1 mod q,
            // h = (m1 - m2) * q^-1 mod p, m = m2 + q * h.
            let m1 = c.mod_pow(&self.dmp1, &self.p)?;
            let m2 = c.mod_pow(&self.dmq1, &self.q)?;
            if let Ok(q_inv) = self.q.mod_inv(&self.p) {
                let m2_mod_p = m2.rem(&self.p)?;
                let diff = if m1 >= m2_mod_p {
                    m1.sub(&m2_mod_p)
                } else {
                    m1.add(&self.p).sub(&m2_mod_p)
                };
                let h = diff.mul(&q_inv).rem(&self.p)?;
                return Ok(m2.add(&self.q.mul(&h)));
            }
        }
        c.mod_pow(&self.d, &self.n)
    }
}

/// Resolves the VLC user configuration directory (portable pure-Rust equivalent of
/// `config_GetUserDir(VLC_CONFIG_DIR)`).
fn vlc_user_config_dir() -> VlcResult<PathBuf> {
    if let Ok(dir) = env::var("VLC_CONFIG_DIR") {
        if !dir.is_empty() {
            return Ok(PathBuf::from(dir));
        }
    }
    if let Ok(dir) = env::var("XDG_CONFIG_HOME") {
        if !dir.is_empty() {
            return Ok(PathBuf::from(dir).join("vlc"));
        }
    }
    if let Ok(dir) = env::var("APPDATA") {
        if !dir.is_empty() {
            return Ok(PathBuf::from(dir).join("vlc"));
        }
    }
    if let Ok(home) = env::var("HOME") {
        if !home.is_empty() {
            return Ok(PathBuf::from(home).join(".config").join("vlc"));
        }
    }
    Err(VlcError::NotFound("could not read user config dir".into()))
}

/// Decodes an RFC 4648 Base64 string into raw bytes, mirroring `vlc_b64_decode_binary`.
pub fn b64_decode(input: &str) -> VlcResult<Vec<u8>> {
    let clean: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if clean.is_empty() || clean.len() % 4 != 0 {
        return Err(VlcError::InvalidArg("invalid Base64 length".into()));
    }

    let decode_char = |b: u8| -> VlcResult<u8> {
        match b {
            b'A'..=b'Z' => Ok(b - b'A'),
            b'a'..=b'z' => Ok(b - b'a' + 26),
            b'0'..=b'9' => Ok(b - b'0' + 52),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid Base64 byte 0x{b:02x}"
            ))),
        }
    };

    let mut out = Vec::with_capacity((clean.len() / 4) * 3);
    let num_chunks = clean.len() / 4;
    for (idx, chunk) in clean.chunks_exact(4).enumerate() {
        let is_last = idx + 1 == num_chunks;
        let a = decode_char(chunk[0])?;
        let b = decode_char(chunk[1])?;
        match (chunk[2], chunk[3]) {
            (b'=', b'=') if is_last => {
                out.push((a << 2) | (b >> 4));
            }
            (c3, b'=') if is_last => {
                let c = decode_char(c3)?;
                out.push((a << 2) | (b >> 4));
                out.push((b << 4) | (c >> 2));
            }
            (c3, c4) => {
                let c = decode_char(c3)?;
                let d = decode_char(c4)?;
                out.push((a << 2) | (b >> 4));
                out.push((b << 4) | (c >> 2));
                out.push((c << 6) | d);
            }
        }
    }
    Ok(out)
}

/// Computes SHA-1 digest per RFC 3174.
fn sha1(data: &[u8]) -> [u8; SHA1_LEN] {
    let mut h: [u32; 5] = [
        0x6745_2301,
        0xefcd_ab89,
        0x98ba_dcfe,
        0x1032_5476,
        0xc3d2_e1f0,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 80];
    for block in padded.chunks_exact(64) {
        for (i, word) in w[..16].iter_mut().enumerate() {
            let off = i * 4;
            *word = u32::from_be_bytes([
                block[off],
                block[off + 1],
                block[off + 2],
                block[off + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }

        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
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
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }

    let mut out = [0u8; SHA1_LEN];
    for (i, &word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

/// MGF1 mask generation function using SHA-1 (RFC 8017 Appendix B.2.1).
fn mgf1_sha1(seed: &[u8], mask_len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(mask_len + SHA1_LEN);
    let mut input = Vec::with_capacity(seed.len() + 4);
    input.extend_from_slice(seed);
    input.extend_from_slice(&[0u8; 4]);

    let mut counter: u32 = 0;
    while out.len() < mask_len {
        let len = input.len();
        input[len - 4..len].copy_from_slice(&counter.to_be_bytes());
        out.extend_from_slice(&sha1(&input));
        counter = counter.wrapping_add(1);
    }
    out.truncate(mask_len);
    out
}

/// EME-OAEP decoding using SHA-1 and MGF1-SHA1 (RFC 8017 Section 7.1.2).
fn oaep_sha1_decode(em: &[u8], label: &[u8]) -> VlcResult<Vec<u8>> {
    if em.len() < 2 * SHA1_LEN + 2 {
        return Err(VlcError::Generic("OAEP encoded message too short".into()));
    }

    let y = em[0];
    let masked_seed = &em[1..1 + SHA1_LEN];
    let masked_db = &em[1 + SHA1_LEN..];

    let seed_mask = mgf1_sha1(masked_db, SHA1_LEN);
    let mut seed = [0u8; SHA1_LEN];
    for i in 0..SHA1_LEN {
        seed[i] = masked_seed[i] ^ seed_mask[i];
    }

    let db_mask = mgf1_sha1(&seed, masked_db.len());
    let mut db = Vec::with_capacity(masked_db.len());
    for i in 0..masked_db.len() {
        db.push(masked_db[i] ^ db_mask[i]);
    }

    let l_hash = sha1(label);
    let mut valid = y == 0 && db[..SHA1_LEN] == l_hash[..];

    let mut sep_idx = None;
    for (idx, &b) in db[SHA1_LEN..].iter().enumerate() {
        if b == 0x01 {
            sep_idx = Some(SHA1_LEN + idx);
            break;
        } else if b != 0x00 {
            valid = false;
            break;
        }
    }

    let Some(sep) = sep_idx else {
        return Err(VlcError::Generic(
            "decrypted text is in an unexpected form; decryption may have failed".into(),
        ));
    };
    if !valid {
        return Err(VlcError::Generic(
            "decrypted text is in an unexpected form; decryption may have failed".into(),
        ));
    }

    Ok(db[sep + 1..].to_vec())
}

/// Arbitrary-precision unsigned integer (`u64` little-endian limbs) for PKCS#1 RSA math.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct BigUint {
    limbs: Vec<u64>,
}

impl Ord for BigUint {
    fn cmp(&self, other: &Self) -> Ordering {
        match self.limbs.len().cmp(&other.limbs.len()) {
            Ordering::Equal => {
                for (&a, &b) in self.limbs.iter().rev().zip(other.limbs.iter().rev()) {
                    match a.cmp(&b) {
                        Ordering::Equal => continue,
                        ord => return ord,
                    }
                }
                Ordering::Equal
            }
            ord => ord,
        }
    }
}

impl PartialOrd for BigUint {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl BigUint {
    fn zero() -> Self {
        Self { limbs: Vec::new() }
    }

    fn one() -> Self {
        Self { limbs: vec![1] }
    }

    fn is_zero(&self) -> bool {
        self.limbs.is_empty()
    }

    fn trim(&mut self) {
        while self.limbs.last() == Some(&0) {
            self.limbs.pop();
        }
    }

    fn from_be_bytes(bytes: &[u8]) -> Self {
        let first_nz = bytes.iter().position(|&b| b != 0).unwrap_or(bytes.len());
        let sig = &bytes[first_nz..];
        if sig.is_empty() {
            return Self::zero();
        }
        let mut limbs = Vec::with_capacity(sig.len().div_ceil(8));
        for chunk in sig.rchunks(8) {
            let mut buf = [0u8; 8];
            let start = 8 - chunk.len();
            buf[start..].copy_from_slice(chunk);
            limbs.push(u64::from_be_bytes(buf));
        }
        let mut val = Self { limbs };
        val.trim();
        val
    }

    fn to_be_bytes_padded(&self, len: usize) -> VlcResult<Vec<u8>> {
        let actual = self.byte_len();
        if actual > len {
            return Err(VlcError::Generic("integer exceeds target byte length".into()));
        }
        let mut out = vec![0u8; len];
        let mut pos = len;
        for &limb in &self.limbs {
            let bytes = limb.to_be_bytes();
            for &b in bytes.iter().rev() {
                if pos == 0 {
                    break;
                }
                pos -= 1;
                out[pos] = b;
            }
        }
        Ok(out)
    }

    fn byte_len(&self) -> usize {
        match self.limbs.last() {
            None => 0,
            Some(&top) => {
                let top_bytes = ((64 - top.leading_zeros()) as usize).div_ceil(8);
                (self.limbs.len() - 1) * 8 + top_bytes
            }
        }
    }

    fn bit_len(&self) -> usize {
        match self.limbs.last() {
            None => 0,
            Some(&top) => (self.limbs.len() - 1) * 64 + (64 - top.leading_zeros() as usize),
        }
    }

    fn bit(&self, idx: usize) -> bool {
        let limb_idx = idx / 64;
        let bit_idx = idx % 64;
        limb_idx < self.limbs.len() && ((self.limbs[limb_idx] >> bit_idx) & 1) != 0
    }

    fn shl_bits(&self, shift: u32) -> Self {
        if self.is_zero() || shift == 0 {
            return self.clone();
        }
        let word_shift = (shift / 64) as usize;
        let bit_shift = shift % 64;
        let mut limbs = vec![0u64; word_shift];
        let mut carry = 0u64;
        for &limb in &self.limbs {
            if bit_shift == 0 {
                limbs.push(limb);
            } else {
                limbs.push((limb << bit_shift) | carry);
                carry = limb >> (64 - bit_shift);
            }
        }
        if carry != 0 {
            limbs.push(carry);
        }
        let mut out = Self { limbs };
        out.trim();
        out
    }

    fn shr_bits(&self, shift: u32) -> Self {
        if self.is_zero() || shift == 0 {
            return self.clone();
        }
        let word_shift = (shift / 64) as usize;
        let bit_shift = shift % 64;
        if word_shift >= self.limbs.len() {
            return Self::zero();
        }
        let mut limbs = Vec::with_capacity(self.limbs.len() - word_shift);
        for i in word_shift..self.limbs.len() {
            let cur = self.limbs[i] >> bit_shift;
            let next = if bit_shift != 0 && i + 1 < self.limbs.len() {
                self.limbs[i + 1] << (64 - bit_shift)
            } else {
                0
            };
            limbs.push(cur | next);
        }
        let mut out = Self { limbs };
        out.trim();
        out
    }

    fn add(&self, other: &Self) -> Self {
        let max_len = self.limbs.len().max(other.limbs.len());
        let mut limbs = Vec::with_capacity(max_len + 1);
        let mut carry: u128 = 0;
        for i in 0..max_len {
            let a = self.limbs.get(i).copied().unwrap_or(0) as u128;
            let b = other.limbs.get(i).copied().unwrap_or(0) as u128;
            let sum = a + b + carry;
            limbs.push(sum as u64);
            carry = sum >> 64;
        }
        if carry != 0 {
            limbs.push(carry as u64);
        }
        let mut out = Self { limbs };
        out.trim();
        out
    }

    fn sub(&self, other: &Self) -> Self {
        debug_assert!(self >= other);
        let mut limbs = Vec::with_capacity(self.limbs.len());
        let mut borrow: u64 = 0;
        for i in 0..self.limbs.len() {
            let a = self.limbs[i];
            let b = other.limbs.get(i).copied().unwrap_or(0);
            let (d1, o1) = a.overflowing_sub(b);
            let (d2, o2) = d1.overflowing_sub(borrow);
            limbs.push(d2);
            borrow = u64::from(o1 || o2);
        }
        let mut out = Self { limbs };
        out.trim();
        out
    }

    fn mul(&self, other: &Self) -> Self {
        if self.is_zero() || other.is_zero() {
            return Self::zero();
        }
        let mut limbs = vec![0u64; self.limbs.len() + other.limbs.len()];
        for (i, &a) in self.limbs.iter().enumerate() {
            let mut carry: u128 = 0;
            for (j, &b) in other.limbs.iter().enumerate() {
                let acc = (limbs[i + j] as u128) + (a as u128) * (b as u128) + carry;
                limbs[i + j] = acc as u64;
                carry = acc >> 64;
            }
            limbs[i + other.limbs.len()] = limbs[i + other.limbs.len()].wrapping_add(carry as u64);
        }
        let mut out = Self { limbs };
        out.trim();
        out
    }

    fn div_rem(&self, divisor: &Self) -> VlcResult<(Self, Self)> {
        if divisor.is_zero() {
            return Err(VlcError::InvalidArg("division by zero".into()));
        }
        if self < divisor {
            return Ok((Self::zero(), self.clone()));
        }
        if divisor.limbs.len() == 1 {
            let d = divisor.limbs[0] as u128;
            let mut q = vec![0u64; self.limbs.len()];
            let mut r: u128 = 0;
            for i in (0..self.limbs.len()).rev() {
                let num = (r << 64) | (self.limbs[i] as u128);
                q[i] = (num / d) as u64;
                r = num % d;
            }
            let mut quot = Self { limbs: q };
            quot.trim();
            let rem = if r == 0 {
                Self::zero()
            } else {
                Self { limbs: vec![r as u64] }
            };
            return Ok((quot, rem));
        }

        // Knuth Algorithm D (base 2^64).
        let n = divisor.limbs.len();
        let m = self.limbs.len();
        let shift = divisor.limbs[n - 1].leading_zeros();
        let d = divisor.shl_bits(shift).limbs;
        let mut u = self.shl_bits(shift).limbs;
        while u.len() <= m {
            u.push(0);
        }

        let mut q = vec![0u64; m - n + 1];
        for j in (0..=(m - n)).rev() {
            let u2 = u[j + n];
            let u1 = u[j + n - 1];
            let u0 = u[j + n - 2];

            let (mut qhat, mut rhat, mut rhat_overflow) = if u2 >= d[n - 1] {
                let (r, ov) = u1.overflowing_add(d[n - 1]);
                (u64::MAX, r, ov)
            } else {
                let num = ((u2 as u128) << 64) | (u1 as u128);
                let d1 = d[n - 1] as u128;
                ((num / d1) as u64, (num % d1) as u64, false)
            };

            while !rhat_overflow {
                let lhs = (qhat as u128) * (d[n - 2] as u128);
                let rhs = ((rhat as u128) << 64) | (u0 as u128);
                if lhs <= rhs {
                    break;
                }
                qhat -= 1;
                let (new_rhat, ov) = rhat.overflowing_add(d[n - 1]);
                rhat = new_rhat;
                rhat_overflow = ov;
            }

            let mut borrow: u128 = 0;
            for i in 0..n {
                let prod = (qhat as u128) * (d[i] as u128) + borrow;
                let sub_lo = prod as u64;
                borrow = prod >> 64;
                let (diff, b1) = u[j + i].overflowing_sub(sub_lo);
                u[j + i] = diff;
                if b1 {
                    borrow += 1;
                }
            }
            let (diff, b_top) = u[j + n].overflowing_sub(borrow as u64);
            u[j + n] = diff;

            if b_top {
                qhat -= 1;
                let mut carry: u128 = 0;
                for i in 0..n {
                    let sum = (u[j + i] as u128) + (d[i] as u128) + carry;
                    u[j + i] = sum as u64;
                    carry = sum >> 64;
                }
                u[j + n] = u[j + n].wrapping_add(carry as u64);
            }

            q[j] = qhat;
        }

        let mut quot = Self { limbs: q };
        quot.trim();
        let mut rem_shifted = Self {
            limbs: u[..n].to_vec(),
        };
        rem_shifted.trim();
        let rem = rem_shifted.shr_bits(shift);
        Ok((quot, rem))
    }

    fn rem(&self, modulus: &Self) -> VlcResult<Self> {
        Ok(self.div_rem(modulus)?.1)
    }

    fn mod_pow(&self, exp: &Self, modulus: &Self) -> VlcResult<Self> {
        if modulus.is_zero() {
            return Err(VlcError::InvalidArg("zero modulus in mod_pow".into()));
        }
        if modulus == &Self::one() {
            return Ok(Self::zero());
        }
        let mut res = Self::one();
        let base = self.rem(modulus)?;
        for i in (0..exp.bit_len()).rev() {
            res = res.mul(&res).rem(modulus)?;
            if exp.bit(i) {
                res = res.mul(&base).rem(modulus)?;
            }
        }
        Ok(res)
    }

    fn mod_inv(&self, modulus: &Self) -> VlcResult<Self> {
        if modulus.is_zero() || modulus == &Self::one() {
            return Err(VlcError::InvalidArg("invalid modulus in mod_inv".into()));
        }
        // Extended Euclidean algorithm tracking signs via booleans.
        let mut r0 = modulus.clone();
        let mut r1 = self.rem(modulus)?;
        let mut t0 = Self::zero();
        let mut t0_neg = false;
        let mut t1 = Self::one();
        let mut t1_neg = false;

        while !r1.is_zero() {
            let (q, r2) = r0.div_rem(&r1)?;
            let qt1 = q.mul(&t1);
            // Compute t2 = t0 - q * t1 with explicit signs.
            let (t2, t2_neg) = signed_sub(t0, t0_neg, qt1, t1_neg);
            r0 = r1;
            r1 = r2;
            t0 = t1;
            t0_neg = t1_neg;
            t1 = t2;
            t1_neg = t2_neg;
        }

        if r0 != Self::one() {
            return Err(VlcError::Generic("modular inverse does not exist".into()));
        }

        if t0_neg {
            let (_, rem) = t0.div_rem(modulus)?;
            if rem.is_zero() {
                Ok(Self::zero())
            } else {
                Ok(modulus.sub(&rem))
            }
        } else {
            t0.rem(modulus)
        }
    }
}

fn signed_sub(a: BigUint, a_neg: bool, b: BigUint, b_neg: bool) -> (BigUint, bool) {
    // Computes (a_signed) - (b_signed) = (a_signed) + ((-b)_signed)
    let neg_b = !b_neg && !b.is_zero();
    if a.is_zero() {
        return (b, neg_b);
    }
    if b.is_zero() {
        return (a, a_neg);
    }
    if a_neg == neg_b {
        (a.add(&b), a_neg)
    } else if a >= b {
        let diff = a.sub(&b);
        let neg = if diff.is_zero() { false } else { a_neg };
        (diff, neg)
    } else {
        (b.sub(&a), neg_b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b64_encode(input: &[u8]) -> String {
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
        for chunk in input.chunks(3) {
            let b0 = chunk[0] as usize;
            let b1 = chunk.get(1).copied().unwrap_or(0) as usize;
            let b2 = chunk.get(2).copied().unwrap_or(0) as usize;
            out.push(TABLE[b0 >> 2] as char);
            out.push(TABLE[((b0 & 0x03) << 4) | (b1 >> 4)] as char);
            if chunk.len() > 1 {
                out.push(TABLE[((b1 & 0x0f) << 2) | (b2 >> 6)] as char);
            } else {
                out.push('=');
            }
            if chunk.len() > 2 {
                out.push(TABLE[b2 & 0x3f] as char);
            } else {
                out.push('=');
            }
        }
        out
    }

    fn der_len(len: usize) -> Vec<u8> {
        if len < 0x80 {
            vec![len as u8]
        } else if len <= 0xff {
            vec![0x81, len as u8]
        } else {
            vec![0x82, (len >> 8) as u8, (len & 0xff) as u8]
        }
    }

    fn der_tlv(tag: u8, val: &[u8]) -> Vec<u8> {
        let mut out = vec![tag];
        out.extend_from_slice(&der_len(val.len()));
        out.extend_from_slice(val);
        out
    }

    fn der_integer_from_biguint(v: &BigUint) -> Vec<u8> {
        let mut bytes = if v.is_zero() {
            vec![0]
        } else {
            v.to_be_bytes_padded(v.byte_len()).unwrap()
        };
        if bytes[0] & 0x80 != 0 {
            bytes.insert(0, 0x00);
        }
        der_tlv(0x02, &bytes)
    }

    fn oaep_sha1_encode(msg: &[u8], k: usize, seed: &[u8; SHA1_LEN]) -> Vec<u8> {
        let l_hash = sha1(b"");
        let ps_len = k - msg.len() - 2 * SHA1_LEN - 2;
        let mut db = Vec::with_capacity(k - SHA1_LEN - 1);
        db.extend_from_slice(&l_hash);
        db.extend(std::iter::repeat_n(0u8, ps_len));
        db.push(0x01);
        db.extend_from_slice(msg);

        let db_mask = mgf1_sha1(seed, db.len());
        let masked_db: Vec<u8> = db.iter().zip(db_mask.iter()).map(|(a, b)| a ^ b).collect();
        let seed_mask = mgf1_sha1(&masked_db, SHA1_LEN);
        let masked_seed: Vec<u8> = seed
            .iter()
            .zip(seed_mask.iter())
            .map(|(a, b)| a ^ b)
            .collect();

        let mut em = Vec::with_capacity(k);
        em.push(0x00);
        em.extend_from_slice(&masked_seed);
        em.extend_from_slice(&masked_db);
        em
    }

    #[test]
    fn test_create_uuid_and_extract_info_smpte_interop() {
        let raw_uuid = [
            0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef,
            0x10, 0x32, 0x54, 0x76, 0x98, 0xba, 0xdc, 0xfe,
        ];
        assert_eq!(
            create_uuid(&raw_uuid).unwrap(),
            "urn:uuid:01234567-89ab-cdef-1032-547698badcfe"
        );
        assert!(create_uuid(&raw_uuid[..15]).is_err());

        // Build valid 138-byte SMPTE plaintext
        let expected_key = [0xaa; 16];
        let mut smpte_pt = vec![0u8; KDM_PLAINTEXT_LEN_SMPTE];
        smpte_pt[..16].copy_from_slice(&RSA_STRUCTURE_ID);
        smpte_pt[56..72].copy_from_slice(&raw_uuid);
        smpte_pt[122..138].copy_from_slice(&expected_key);

        let mut k_smpte = AesKey::new();
        k_smpte.extract_info(&smpte_pt, true).unwrap();
        assert_eq!(
            k_smpte.key_id(),
            "urn:uuid:01234567-89ab-cdef-1032-547698badcfe"
        );
        assert_eq!(k_smpte.key(), &expected_key);

        // Build valid 134-byte Interop plaintext
        let mut interop_pt = vec![0u8; KDM_PLAINTEXT_LEN_INTEROP];
        interop_pt[..16].copy_from_slice(&RSA_STRUCTURE_ID);
        interop_pt[52..68].copy_from_slice(&raw_uuid);
        interop_pt[118..134].copy_from_slice(&expected_key);

        let mut k_interop = AesKey::new();
        k_interop.extract_info(&interop_pt, false).unwrap();
        assert_eq!(k_interop.key_id(), k_smpte.key_id());
        assert_eq!(k_interop.key(), &expected_key);

        // Corrupt structure ID must fail
        smpte_pt[0] ^= 0xff;
        assert!(k_smpte.extract_info(&smpte_pt, true).is_err());
    }

    #[test]
    fn test_parse_tag_and_pem_validation() {
        // Multi-byte tag + long-form length + trailing value check
        let sample = [0x30u8, 0x81, 0x03, 0x02, 0x01, 0x00];
        let mut slice: &[u8] = &sample;
        let seq = RsaKey::parse_tag(&mut slice).unwrap();
        assert_eq!(seq.tag, TAG_SEQUENCE);
        assert!(seq.cons);
        assert_eq!(seq.length, 3);
        assert_eq!(seq.nhdr, 3);
        let ver = RsaKey::parse_tag(&mut slice).unwrap();
        assert_eq!(ver.tag, TAG_INTEGER);
        assert!(!ver.cons);
        assert_eq!(ver.length, 1);
        assert_eq!(slice, &[0x00]);

        // Forbidden 0xff length and bad PEM headers must fail
        let mut bad_len: &[u8] = &[0x02, 0xff, 0x00];
        assert!(RsaKey::parse_tag(&mut bad_len).is_err());

        let mut rsa = RsaKey::new();
        assert!(rsa.read_pem_str("-----BEGIN PRIVATE KEY-----\n").is_err());
        assert!(
            rsa.read_pem_str("-----BEGIN RSA PRIVATE KEY-----\nAAAA\n")
                .is_err()
        );
    }

    #[test]
    fn test_biguint_div_rem_and_mod_inv() {
        let a = BigUint::from_be_bytes(&[
            0xde, 0xad, 0xbe, 0xef, 0xca, 0xfe, 0xba, 0xbe,
            0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef,
            0xfe, 0xdc, 0xba, 0x98, 0x76, 0x54, 0x32, 0x10,
        ]);
        let b = BigUint::from_be_bytes(&[
            0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88,
            0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff, 0x01,
        ]);
        let (q, r) = a.div_rem(&b).unwrap();
        assert!(r < b);
        assert_eq!(q.mul(&b).add(&r), a);

        // Proven Mersenne prime M607 = 2^607 - 1 (coprime to 65537)
        let mut p_bytes = vec![0xffu8; 76];
        p_bytes[0] = 0x7f; // 7 + 75*8 = 607 bits all 1
        let p = BigUint::from_be_bytes(&p_bytes);
        let m = BigUint::from_be_bytes(&[0x01, 0x00, 0x01]);
        let inv = m.mod_inv(&p).unwrap();
        assert_eq!(m.mul(&inv).rem(&p).unwrap(), BigUint::one());
    }

    #[test]
    fn test_kdm_end_to_end_xml_rsa_oaep_decryption() {
        // Use proven Mersenne primes p = M1279 = 2^1279 - 1 and q = M607 = 2^607 - 1
        // (p > q, so read_der also exercises the OpenSSL->OpenPGP swap;
        // n = p * q is 1886 bits / 236 bytes >= 180 bytes required for 138-byte OAEP-SHA1;
        // e = 65537 is coprime to both p-1 and q-1 since 1278 % 32 != 0 and 606 % 32 != 0).
        let mut p_bytes = vec![0xffu8; 160];
        p_bytes[0] = 0x7f; // 7 + 159*8 = 1279 bits
        let mut q_bytes = vec![0xffu8; 76];
        q_bytes[0] = 0x7f; // 7 + 75*8 = 607 bits

        let p = BigUint::from_be_bytes(&p_bytes);
        let q = BigUint::from_be_bytes(&q_bytes);
        let n = p.mul(&q);
        let e = BigUint::from_be_bytes(&[0x01, 0x00, 0x01]); // 65537
        let p1 = p.sub(&BigUint::one());
        let q1 = q.sub(&BigUint::one());
        let phi = p1.mul(&q1);
        let d = e.mod_inv(&phi).unwrap();
        let dmp1 = d.rem(&p1).unwrap();
        let dmq1 = d.rem(&q1).unwrap();
        let iqmp = q.mod_inv(&p).unwrap();

        // Verify e * d == 1 mod phi
        assert_eq!(e.mul(&d).rem(&phi).unwrap(), BigUint::one());

        // Encode as PKCS#1 RSAPrivateKey DER -> PEM
        let mut seq_body = Vec::new();
        seq_body.extend_from_slice(&der_integer_from_biguint(&BigUint::zero()));
        for param in [&n, &e, &d, &p, &q, &dmp1, &dmq1, &iqmp] {
            seq_body.extend_from_slice(&der_integer_from_biguint(param));
        }
        let der = der_tlv(0x30, &seq_body);
        let pem = format!(
            "{PEM_RSA_HEADER}\n{}\n{PEM_RSA_FOOTER}\n",
            b64_encode(&der)
        );

        let mut rsa_key = RsaKey::new();
        rsa_key.read_pem_str(&pem).unwrap();
        assert!(rsa_key.is_loaded());
        let k = rsa_key.modulus_bytes();
        assert!(k >= KDM_PLAINTEXT_LEN_SMPTE + 2 * SHA1_LEN + 2);

        // Build 138-byte SMPTE KDM plaintext, OAEP-SHA1 encode, and RSA-encrypt with (n, e)
        let uuid_bytes = [
            0xaa, 0xbb, 0xcc, 0xdd, 0x11, 0x22, 0x33, 0x44,
            0x55, 0x66, 0x77, 0x88, 0x99, 0x00, 0xab, 0xcd,
        ];
        let aes_bytes = [
            0x10, 0x20, 0x30, 0x40, 0x50, 0x60, 0x70, 0x80,
            0x90, 0xa0, 0xb0, 0xc0, 0xd0, 0xe0, 0xf0, 0x01,
        ];
        let mut pt = vec![0u8; KDM_PLAINTEXT_LEN_SMPTE];
        pt[..16].copy_from_slice(&RSA_STRUCTURE_ID);
        pt[56..72].copy_from_slice(&uuid_bytes);
        pt[122..138].copy_from_slice(&aes_bytes);

        let seed = [0x42u8; SHA1_LEN];
        let em = oaep_sha1_encode(&pt, k, &seed);
        let m = BigUint::from_be_bytes(&em);
        let c = m.mod_pow(&e, &n).unwrap();
        let ct_bytes = c.to_be_bytes_padded(k).unwrap();
        let ct_b64 = b64_encode(&ct_bytes);

        // Wrap in a real SMPTE-style KDM XML document with namespace prefixes & whitespace
        let kdm_xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<DCinemaSecurityMessage xmlns:enc="http://www.w3.org/2001/04/xmlenc#">
  <AuthenticatedPublic>
    <MessageId>urn:uuid:00000000-0000-0000-0000-000000000000</MessageId>
  </AuthenticatedPublic>
  <AuthenticatedPrivate>
    <enc:EncryptedKey>
      <enc:EncryptionMethod Algorithm="http://www.w3.org/2001/04/xmlenc#rsa-oaep-mgf1p"/>
      <enc:CipherData>
        <enc:CipherValue>
          {}
        </enc:CipherValue>
      </enc:CipherData>
    </enc:EncryptedKey>
  </AuthenticatedPrivate>
</DCinemaSecurityMessage>"#,
            ct_b64
        );

        let mut kdm = Kdm::new();
        kdm.parse_str(&kdm_xml, Some(&rsa_key)).unwrap();
        assert_eq!(kdm.keys().len(), 1);
        assert_eq!(
            kdm.keys()[0].key_id(),
            "urn:uuid:aabbccdd-1122-3344-5566-77889900abcd"
        );
        assert_eq!(kdm.keys()[0].key(), &aes_bytes);
    }
}
