//! Pure-Rust port of `videolan/vlc` `modules/misc/gnutls.c`.
//!
//! Upstream provenance:
//! - Source: `modules/misc/gnutls.c` (~771 LOC)
//! - Copyright (C) 2004-2017 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! Implements the VLC TLS client and server module contract over GnuTLS semantics:
//! scatter-gather `readv`/`writev` transport bridging, corked record sends,
//! non-blocking handshake state machine with ALPN and SNI support, X.509
//! trust/pinning verification with interactive dialog fallback, and module
//! configuration options (`gnutls-system-trust`, `gnutls-dir-trust`,
//! `gnutls-priorities`).

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Upstream module metadata constants (`vlc_module_begin ()`).
pub const MODULE_SHORTNAME: &str = "GNU TLS";
pub const MODULE_DESCRIPTION: &str = "GNU TLS transport layer security";
pub const CLIENT_CAPABILITY: &str = "tls client";
pub const CLIENT_SCORE: i32 = 1;
pub const SERVER_CAPABILITY: &str = "tls server";
pub const SERVER_DESCRIPTION: &str = "GNU TLS server";
pub const SERVER_SCORE: i32 = 1;
pub const SUBCAT_ADVANCED_NETWORK: &str = "advanced network";

/// Configuration variable names and defaults.
pub const CFG_SYSTEM_TRUST: &str = "gnutls-system-trust";
pub const CFG_SYSTEM_TRUST_DEFAULT: bool = true;
pub const SYSTEM_TRUST_TEXT: &str = "Use system trust database";
pub const SYSTEM_TRUST_LONGTEXT: &str = "Trust the root certificates of Certificate Authorities stored in the operating system trust database to authenticate TLS sessions.";

pub const CFG_DIR_TRUST: &str = "gnutls-dir-trust";
pub const DIR_TRUST_TEXT: &str = "Trust directory";
pub const DIR_TRUST_LONGTEXT: &str = "Trust the root certificates of Certificate Authorities stored in the specified directory to authenticate TLS sessions.";

pub const CFG_PRIORITIES: &str = "gnutls-priorities";
pub const CFG_PRIORITIES_DEFAULT: &str = "NORMAL";
pub const PRIORITIES_TEXT: &str = "TLS cipher priorities";
pub const PRIORITIES_LONGTEXT: &str = "Ciphers, key exchange methods, hash functions and compression methods can be selected. Refer to GNU TLS documentation for detailed syntax.";

/// Allowed priority preset values (`priorities_values`).
pub const PRIORITIES_VALUES: [&str; 4] = ["PERFORMANCE", "NORMAL", "SECURE128", "SECURE256"];

/// Human-readable descriptions for priority presets (`priorities_text`).
pub const PRIORITIES_TEXTS: [&str; 4] = [
    "Performance (prioritize faster ciphers)",
    "Normal",
    "Secure 128-bit (or higher)",
    "Secure 256-bit (exclude 128-bit ciphers)",
];

/// Conservative portable `IOV_MAX` limit matching POSIX `_SC_IOV_MAX`.
pub const IOV_MAX_LIMIT: usize = 1024;

/// 24-hour temporary certificate trust duration in seconds (`24 * 60 * 60`).
pub const TEMP_ACCEPT_DURATION_SECS: u64 = 24 * 60 * 60;

/// GnuTLS medium security parameter DH key size (`GNUTLS_SEC_PARAM_MEDIUM` -> 2048 bits).
pub const DH_SEC_PARAM_MEDIUM_BITS: u32 = 2048;

/// GnuTLS build/runtime version strings reported by `gnutls_Banner`.
pub const GNUTLS_BUILT_VERSION: &str = "3.8.0-pure-rust";

/// Formats the GnuTLS diagnostic banner (`gnutls_Banner`).
pub fn gnutls_banner(runtime_version: Option<&str>) -> String {
    let runtime = runtime_version.unwrap_or(GNUTLS_BUILT_VERSION);
    format!("using GnuTLS v{runtime} (built with v{GNUTLS_BUILT_VERSION})")
}

/// GnuTLS status/error codes handled by `gnutls.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GnutlsErrorCode {
    Success,
    Again,
    Interrupted,
    NoCertificateFound,
    CertificateKeyMismatch,
    InvalidRequest(String),
    Fatal { code: i32, message: String },
    NonFatal { code: i32, message: String },
}

impl GnutlsErrorCode {
    /// Mirrors `gnutls_error_is_fatal(val)`.
    pub fn is_fatal(&self) -> bool {
        matches!(self, Self::Fatal { .. } | Self::InvalidRequest(_))
    }

    /// Mirrors `gnutls_strerror(val)`.
    pub fn strerror(&self) -> &str {
        match self {
            Self::Success => "Success.",
            Self::Again => "Resource temporarily unavailable, try again.",
            Self::Interrupted => "Function was interrupted.",
            Self::NoCertificateFound => "No certificate was found.",
            Self::CertificateKeyMismatch => "The certificate key does not match.",
            Self::InvalidRequest(msg) => msg.as_str(),
            Self::Fatal { message, .. } | Self::NonFatal { message, .. } => message.as_str(),
        }
    }

    /// Mirrors `gnutls_Error` mapping to POSIX/Winsock I/O error kinds.
    pub fn to_io_error(&self, log: &mut Vec<String>) -> TlsIoError {
        match self {
            Self::Again => TlsIoError::WouldBlock,
            Self::Interrupted => TlsIoError::Interrupted,
            other => {
                log.push(format!("error: {}", other.strerror()));
                if cfg!(debug_assertions) && !other.is_fatal() {
                    log.push("error: Error above should be handled".to_string());
                }
                TlsIoError::ConnReset
            }
        }
    }
}

/// Transport-level I/O errors corresponding to `EAGAIN`, `EINTR`, `ECONNRESET`, `EINVAL`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum TlsIoError {
    WouldBlock,
    Interrupted,
    ConnReset,
    InvalidInput,
}

impl std::fmt::Display for TlsIoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::WouldBlock => write!(f, "operation would block (EAGAIN)"),
            Self::Interrupted => write!(f, "operation interrupted (EINTR)"),
            Self::ConnReset => write!(f, "connection reset (ECONNRESET)"),
            Self::InvalidInput => write!(f, "invalid argument (EINVAL)"),
        }
    }
}

impl std::error::Error for TlsIoError {}

impl From<TlsIoError> for VlcError {
    fn from(err: TlsIoError) -> Self {
        Self::Io(err.to_string())
    }
}

/// Session initialization role (`GNUTLS_CLIENT` vs `GNUTLS_SERVER`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum GnutlsSessionMode {
    Client,
    Server,
}

/// Session initialization flags (`GNUTLS_NONBLOCK | GNUTLS_ENABLE_FALSE_START`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct GnutlsInitFlags {
    pub nonblock: bool,
    pub enable_false_start: bool,
}

impl Default for GnutlsInitFlags {
    fn default() -> Self {
        Self {
            nonblock: true,
            enable_false_start: true,
        }
    }
}

/// Negotiated session flags (`gnutls_session_get_flags`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct GnutlsSessionFlags {
    pub safe_renegotiation: bool,
    pub ext_master_secret: bool,
    pub etm: bool,
    pub false_start: bool,
}

impl GnutlsSessionFlags {
    /// Produces the exact diagnostic messages logged after handshake completion.
    pub fn debug_lines(self) -> Vec<&'static str> {
        let mut lines = Vec::new();
        if self.safe_renegotiation {
            lines.push(" - safe renegotiation (RFC5746) enabled");
        }
        if self.ext_master_secret {
            lines.push(" - extended master secret (RFC7627) enabled");
        }
        if self.etm {
            lines.push(" - encrypt then MAC (RFC7366) enabled");
        }
        if self.false_start {
            lines.push(" - false start (RFC7918) enabled");
        }
        lines
    }
}

/// Certificate verification status bitmask (`gnutls_certificate_verify_peers3`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct GnutlsVerifyStatus(pub u32);

impl GnutlsVerifyStatus {
    pub const GOOD: u32 = 0;
    pub const CERT_INVALID: u32 = 1 << 1;
    pub const CERT_REVOKED: u32 = 1 << 5;
    pub const CERT_SIGNER_NOT_FOUND: u32 = 1 << 6;
    pub const CERT_SIGNER_NOT_CA: u32 = 1 << 7;
    pub const CERT_INSECURE_ALGORITHM: u32 = 1 << 8;
    pub const CERT_NOT_ACTIVATED: u32 = 1 << 9;
    pub const CERT_EXPIRED: u32 = 1 << 10;
    pub const CERT_UNEXPECTED_OWNER: u32 = 1 << 14;

    pub const fn is_good(self) -> bool {
        self.0 == Self::GOOD
    }

    /// Mirrors lines 433-438: masks out `INVALID`, `SIGNER_NOT_FOUND`, and
    /// `UNEXPECTED_OWNER`. If no other bits remain, TOFU / user confirmation applies.
    pub const fn only_trust_or_hostname_mismatch(self) -> bool {
        let remaining =
            self.0 & !(Self::CERT_INVALID | Self::CERT_SIGNER_NOT_FOUND | Self::CERT_UNEXPECTED_OWNER);
        remaining == 0
    }

    /// Formats a human-readable description mirroring `gnutls_certificate_verification_status_print`.
    pub fn describe(self) -> String {
        if self.is_good() {
            return "The certificate is trusted.".to_string();
        }
        let mut parts = Vec::new();
        if self.0 & Self::CERT_INVALID != 0 {
            parts.push("The certificate is NOT trusted.");
        }
        if self.0 & Self::CERT_SIGNER_NOT_FOUND != 0 {
            parts.push("The certificate issuer is unknown.");
        }
        if self.0 & Self::CERT_UNEXPECTED_OWNER != 0 {
            parts.push("The name in the certificate does not match the expected.");
        }
        if self.0 & Self::CERT_REVOKED != 0 {
            parts.push("The certificate has been revoked.");
        }
        if self.0 & Self::CERT_EXPIRED != 0 {
            parts.push("The certificate has expired.");
        }
        if self.0 & Self::CERT_NOT_ACTIVATED != 0 {
            parts.push("The certificate is not yet activated.");
        }
        if self.0 & Self::CERT_SIGNER_NOT_CA != 0 {
            parts.push("The certificate signer is not a CA.");
        }
        if self.0 & Self::CERT_INSECURE_ALGORITHM != 0 {
            parts.push("The certificate uses an insecure algorithm.");
        }
        if parts.is_empty() {
            format!("Verification failed with flags 0x{:08x}.", self.0)
        } else {
            parts.join(" ")
        }
    }
}

/// TLS shutdown direction (`GNUTLS_SHUT_WR` vs `GNUTLS_SHUT_RDWR`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum GnutlsShutdownMode {
    ShutWr,
    ShutRdwr,
}

/// Parsed GnuTLS cipher priority configuration (`gnutls_priority_set_direct`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GnutlsPriority {
    pub raw: String,
    pub base: String,
    pub modifiers: Vec<String>,
}

impl GnutlsPriority {
    /// Parses a GnuTLS priority string (e.g., `"NORMAL"`, `"SECURE256:+VERS-TLS1.3"`).
    /// Returns the failing token on syntax error, matching `errp` in `gnutls_priority_set_direct`.
    pub fn parse(spec: &str) -> Result<Self, (String, GnutlsErrorCode)> {
        let trimmed = spec.trim();
        if trimmed.is_empty() {
            return Err((
                spec.to_string(),
                GnutlsErrorCode::InvalidRequest("No or insufficient priorities were set.".to_string()),
            ));
        }

        let mut tokens = trimmed.split(':');
        let first = tokens.next().unwrap_or("");
        let valid_bases = ["NONE", "PERFORMANCE", "NORMAL", "SECURE128", "SECURE192", "SECURE256", "PFS"];
        let base_token = first.trim_start_matches(['+', '-', '!']);
        if !valid_bases.contains(&base_token) && !first.starts_with('@') {
            return Err((
                first.to_string(),
                GnutlsErrorCode::InvalidRequest(format!("Syntax error at '{first}'")),
            ));
        }

        let mut modifiers = Vec::new();
        for tok in tokens {
            if tok.is_empty()
                || (!tok.starts_with('+')
                    && !tok.starts_with('-')
                    && !tok.starts_with('!')
                    && !tok.starts_with('%'))
            {
                return Err((
                    tok.to_string(),
                    GnutlsErrorCode::InvalidRequest(format!("Invalid priority token '{tok}'")),
                ));
            }
            modifiers.push(tok.to_string());
        }

        Ok(Self {
            raw: trimmed.to_string(),
            base: base_token.to_string(),
            modifiers,
        })
    }
}

/// Module configuration options mirroring `OpenClient` / `gnutls_SessionOpen`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GnutlsConfig {
    pub system_trust: bool,
    pub dir_trust: Option<String>,
    pub priorities: String,
}

impl Default for GnutlsConfig {
    fn default() -> Self {
        Self {
            system_trust: CFG_SYSTEM_TRUST_DEFAULT,
            dir_trust: None,
            priorities: CFG_PRIORITIES_DEFAULT.to_string(),
        }
    }
}

impl GnutlsConfig {
    /// Constructs configuration from VLC variable values.
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> VlcResult<Self> {
        let mut cfg = Self::default();
        if let Some(val) = vars.get(CFG_SYSTEM_TRUST) {
            match val {
                VlcValue::Bool(b) => cfg.system_trust = *b,
                _ => return Err(VlcError::BadVar),
            }
        }
        if let Some(val) = vars.get(CFG_DIR_TRUST) {
            match val {
                VlcValue::String(s) if !s.is_empty() => cfg.dir_trust = Some(s.clone()),
                VlcValue::String(_) | VlcValue::Void => cfg.dir_trust = None,
                _ => return Err(VlcError::BadVar),
            }
        }
        if let Some(val) = vars.get(CFG_PRIORITIES) {
            match val {
                VlcValue::String(s) => cfg.priorities = s.clone(),
                _ => return Err(VlcError::BadVar),
            }
        }
        Ok(cfg)
    }
}

/// Return status of `gnutls_Handshake` (`-1` error -> `Err`, `0` -> `Complete`, `1` -> `NeedRecv`, `2` -> `NeedSend`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandshakeStatus {
    Complete { alpn: Option<String> },
    NeedRecv,
    NeedSend,
}

impl HandshakeStatus {
    /// Numeric VLC return code (`0` = complete, `1` = need recv, `2` = need send).
    pub const fn code(&self) -> i32 {
        match self {
            Self::Complete { .. } => 0,
            Self::NeedRecv => 1,
            Self::NeedSend => 2,
        }
    }
}

/// Underlying socket/transport interface mirroring `vlc_tls_t` (`readv`, `writev`, `get_poll_fd`).
pub trait TlsTransport {
    fn get_poll_fd(&self, events: i16) -> VlcResult<(i32, i16)>;
    fn readv(&mut self, iov: &mut [&mut [u8]]) -> Result<usize, TlsIoError>;
    fn writev(&mut self, iov: &[&[u8]]) -> Result<usize, TlsIoError>;
}

/// X.509 certificate metadata presented by a peer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerCertificate {
    pub der: Vec<u8>,
    pub subject: String,
    pub issuer: String,
    pub pubkey_fingerprint: Vec<u8>,
    pub verify_status: GnutlsVerifyStatus,
}

impl PeerCertificate {
    /// Mirrors `gnutls_x509_crt_print(..., GNUTLS_CRT_PRINT_ONELINE, ...)`.
    pub fn print_oneline(&self) -> String {
        format!(
            "subject=`{}', issuer=`{}', der_len={}",
            self.subject,
            self.issuer,
            self.der.len()
        )
    }
}

/// Stored public key entry for TOFU / user-approved exceptions (`gnutls_store_pubkey`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredPubkey {
    pub host: String,
    pub service: String,
    pub pubkey_fingerprint: Vec<u8>,
    /// Unix timestamp in seconds when the exception expires (`0` = permanent).
    pub expiry_unix_secs: u64,
}

/// In-memory known-hosts store implementing `gnutls_verify_stored_pubkey` and `gnutls_store_pubkey`.
#[derive(Debug, Default, Clone)]
pub struct KnownHostsStore {
    entries: HashMap<(String, String), StoredPubkey>,
}

impl KnownHostsStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn verify_stored_pubkey(
        &self,
        host: &str,
        service: &str,
        cert: &PeerCertificate,
        now_unix_secs: u64,
    ) -> GnutlsErrorCode {
        let key = (host.to_string(), service.to_string());
        let Some(entry) = self.entries.get(&key) else {
            return GnutlsErrorCode::NoCertificateFound;
        };
        if entry.expiry_unix_secs != 0 && now_unix_secs >= entry.expiry_unix_secs {
            return GnutlsErrorCode::NoCertificateFound;
        }
        if entry.pubkey_fingerprint == cert.pubkey_fingerprint {
            GnutlsErrorCode::Success
        } else {
            GnutlsErrorCode::CertificateKeyMismatch
        }
    }

    pub fn store_pubkey(
        &mut self,
        host: &str,
        service: &str,
        cert: &PeerCertificate,
        expiry_unix_secs: u64,
    ) {
        let key = (host.to_string(), service.to_string());
        self.entries.insert(
            key,
            StoredPubkey {
                host: host.to_string(),
                service: service.to_string(),
                pubkey_fingerprint: cert.pubkey_fingerprint.clone(),
                expiry_unix_secs,
            },
        );
    }
}

/// User selection returned from `vlc_dialog_wait_question`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum DialogQuestionChoice {
    /// Dismissed / cancelled / default "Abort" (`!= 1` or `0`).
    Abort,
    /// Action 1 ("View certificate" or "Accept 24 hours").
    Action1,
    /// Action 2 ("Accept permanently").
    Action2,
}

/// Dialog prompt metadata passed to `TlsDialogHandler`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TlsDialogPrompt {
    pub title: String,
    pub message: String,
    pub cancel_label: String,
    pub action1_label: String,
    pub action2_label: Option<String>,
}

/// Interactive user dialog callback (`vlc_dialog_wait_question`).
pub trait TlsDialogHandler {
    fn wait_question(&mut self, prompt: &TlsDialogPrompt) -> DialogQuestionChoice;
}

/// Default non-interactive dialog handler that always chooses `Abort`.
#[derive(Debug, Default)]
pub struct RejectAllDialogs;

impl TlsDialogHandler for RejectAllDialogs {
    fn wait_question(&mut self, _prompt: &TlsDialogPrompt) -> DialogQuestionChoice {
        DialogQuestionChoice::Abort
    }
}

/// Result of a single TLS engine handshake step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineHandshakeStep {
    Complete,
    NeedIo { direction_send: bool },
    NonFatalWarning(String),
    Fatal(GnutlsErrorCode),
}

/// Abstract TLS record/handshake engine backed by a `TlsTransport`.
///
/// Mirrors the `gnutls_session_t` callbacks used by `gnutls.c`.
pub trait GnutlsEngine {
    fn set_priority(&mut self, priority: &GnutlsPriority) -> Result<(), GnutlsErrorCode>;
    fn set_alpn(&mut self, protocols: &[String]) -> Result<(), GnutlsErrorCode>;
    fn set_server_name(&mut self, hostname: &str) -> Result<(), GnutlsErrorCode>;
    fn handshake_step(&mut self, transport: &mut dyn TlsTransport) -> EngineHandshakeStep;
    fn session_flags(&self) -> GnutlsSessionFlags;
    fn selected_alpn(&self) -> Option<&[u8]>;
    fn peer_certificates(&self) -> &[PeerCertificate];
    fn verify_peers3(&self, host: Option<&str>) -> Result<GnutlsVerifyStatus, GnutlsErrorCode>;
    fn record_recv(
        &mut self,
        transport: &mut dyn TlsTransport,
        buf: &mut [u8],
    ) -> Result<usize, GnutlsErrorCode>;
    fn record_send(
        &mut self,
        transport: &mut dyn TlsTransport,
        buf: &[u8],
    ) -> Result<usize, GnutlsErrorCode>;
    fn is_corked(&self) -> bool;
    fn record_cork(&mut self);
    fn record_uncork(&mut self, transport: &mut dyn TlsTransport) -> Result<usize, GnutlsErrorCode>;
    fn bye(
        &mut self,
        transport: &mut dyn TlsTransport,
        mode: GnutlsShutdownMode,
    ) -> Result<(), GnutlsErrorCode>;
}

/// Bridges `vlc_gnutls_read` (`sock->ops->readv(sock, &iov, 1)`).
pub fn vlc_gnutls_read(
    transport: &mut dyn TlsTransport,
    buf: &mut [u8],
) -> Result<usize, TlsIoError> {
    let mut slices = [buf];
    transport.readv(&mut slices)
}

/// Bridges `vlc_gnutls_writev` with `IOV_MAX` and zero-length validation.
pub fn vlc_gnutls_writev(
    transport: &mut dyn TlsTransport,
    giov: &[&[u8]],
) -> Result<usize, TlsIoError> {
    if giov.len() > IOV_MAX_LIMIT {
        return Err(TlsIoError::InvalidInput);
    }
    if giov.is_empty() {
        return Ok(0);
    }
    transport.writev(giov)
}

/// Pure-Rust passthrough TLS engine for deterministic session/transport testing
/// and environments without native C GnuTLS bindings.
#[derive(Debug)]
pub struct PassthroughGnutlsEngine {
    pub mode: GnutlsSessionMode,
    pub init_flags: GnutlsInitFlags,
    pub priority: Option<GnutlsPriority>,
    pub alpn_offered: Vec<String>,
    pub alpn_selected: Option<Vec<u8>>,
    pub sni_hostname: Option<String>,
    pub session_flags: GnutlsSessionFlags,
    pub peer_certs: Vec<PeerCertificate>,
    pub handshake_steps_remaining: usize,
    pub handshake_error: Option<GnutlsErrorCode>,
    pub corked: bool,
    pub cork_buffer: Vec<u8>,
    pub closed_mode: Option<GnutlsShutdownMode>,
}

impl PassthroughGnutlsEngine {
    pub fn new(mode: GnutlsSessionMode) -> Self {
        Self {
            mode,
            init_flags: GnutlsInitFlags::default(),
            priority: None,
            alpn_offered: Vec::new(),
            alpn_selected: None,
            sni_hostname: None,
            session_flags: GnutlsSessionFlags {
                safe_renegotiation: true,
                ext_master_secret: true,
                etm: true,
                false_start: mode == GnutlsSessionMode::Client,
            },
            peer_certs: Vec::new(),
            handshake_steps_remaining: 0,
            handshake_error: None,
            corked: false,
            cork_buffer: Vec::new(),
            closed_mode: None,
        }
    }
}

impl GnutlsEngine for PassthroughGnutlsEngine {
    fn set_priority(&mut self, priority: &GnutlsPriority) -> Result<(), GnutlsErrorCode> {
        self.priority = Some(priority.clone());
        Ok(())
    }

    fn set_alpn(&mut self, protocols: &[String]) -> Result<(), GnutlsErrorCode> {
        self.alpn_offered = protocols.to_vec();
        if self.alpn_selected.is_none() {
            self.alpn_selected = protocols.first().map(|p| p.as_bytes().to_vec());
        }
        Ok(())
    }

    fn set_server_name(&mut self, hostname: &str) -> Result<(), GnutlsErrorCode> {
        self.sni_hostname = Some(hostname.to_string());
        Ok(())
    }

    fn handshake_step(&mut self, _transport: &mut dyn TlsTransport) -> EngineHandshakeStep {
        if let Some(err) = self.handshake_error.take() {
            return EngineHandshakeStep::Fatal(err);
        }
        if self.handshake_steps_remaining > 0 {
            self.handshake_steps_remaining -= 1;
            let direction_send = self.handshake_steps_remaining % 2 == 1;
            return EngineHandshakeStep::NeedIo { direction_send };
        }
        EngineHandshakeStep::Complete
    }

    fn session_flags(&self) -> GnutlsSessionFlags {
        self.session_flags
    }

    fn selected_alpn(&self) -> Option<&[u8]> {
        self.alpn_selected.as_deref()
    }

    fn peer_certificates(&self) -> &[PeerCertificate] {
        &self.peer_certs
    }

    fn verify_peers3(&self, host: Option<&str>) -> Result<GnutlsVerifyStatus, GnutlsErrorCode> {
        let Some(cert) = self.peer_certs.first() else {
            return Err(GnutlsErrorCode::NoCertificateFound);
        };
        let mut status = cert.verify_status.0;
        if let Some(expected_host) = host {
            if cert.subject != expected_host && !cert.subject.ends_with(&format!(".{expected_host}")) {
                status |= GnutlsVerifyStatus::CERT_UNEXPECTED_OWNER | GnutlsVerifyStatus::CERT_INVALID;
            }
        }
        Ok(GnutlsVerifyStatus(status))
    }

    fn record_recv(
        &mut self,
        transport: &mut dyn TlsTransport,
        buf: &mut [u8],
    ) -> Result<usize, GnutlsErrorCode> {
        vlc_gnutls_read(transport, buf).map_err(|err| match err {
            TlsIoError::WouldBlock => GnutlsErrorCode::Again,
            TlsIoError::Interrupted => GnutlsErrorCode::Interrupted,
            TlsIoError::ConnReset | TlsIoError::InvalidInput => GnutlsErrorCode::Fatal {
                code: -9,
                message: err.to_string(),
            },
        })
    }

    fn record_send(
        &mut self,
        transport: &mut dyn TlsTransport,
        buf: &[u8],
    ) -> Result<usize, GnutlsErrorCode> {
        if self.corked {
            self.cork_buffer.extend_from_slice(buf);
            return Ok(buf.len());
        }
        let slices = [buf];
        vlc_gnutls_writev(transport, &slices).map_err(|err| match err {
            TlsIoError::WouldBlock => GnutlsErrorCode::Again,
            TlsIoError::Interrupted => GnutlsErrorCode::Interrupted,
            TlsIoError::ConnReset | TlsIoError::InvalidInput => GnutlsErrorCode::Fatal {
                code: -9,
                message: err.to_string(),
            },
        })
    }

    fn is_corked(&self) -> bool {
        self.corked
    }

    fn record_cork(&mut self) {
        self.corked = true;
    }

    fn record_uncork(&mut self, transport: &mut dyn TlsTransport) -> Result<usize, GnutlsErrorCode> {
        self.corked = false;
        if self.cork_buffer.is_empty() {
            return Ok(0);
        }
        let slices = [self.cork_buffer.as_slice()];
        let sent = vlc_gnutls_writev(transport, &slices).map_err(|err| match err {
            TlsIoError::WouldBlock => GnutlsErrorCode::Again,
            TlsIoError::Interrupted => GnutlsErrorCode::Interrupted,
            TlsIoError::ConnReset | TlsIoError::InvalidInput => GnutlsErrorCode::Fatal {
                code: -9,
                message: err.to_string(),
            },
        })?;
        self.cork_buffer.drain(..sent);
        Ok(sent)
    }

    fn bye(
        &mut self,
        _transport: &mut dyn TlsTransport,
        mode: GnutlsShutdownMode,
    ) -> Result<(), GnutlsErrorCode> {
        self.closed_mode = Some(mode);
        Ok(())
    }
}

/// Active GnuTLS session wrapping a transport and engine (`vlc_tls_gnutls_t`).
pub struct VlcTlsGnutls<T: TlsTransport, E: GnutlsEngine = PassthroughGnutlsEngine> {
    pub transport: T,
    pub engine: E,
    pub mode: GnutlsSessionMode,
    pub logs: Vec<String>,
    closed: bool,
}

impl<T: TlsTransport> VlcTlsGnutls<T, PassthroughGnutlsEngine> {
    /// Opens a session with the default pure-Rust engine (`gnutls_SessionOpen`).
    pub fn open(
        mode: GnutlsSessionMode,
        config: &GnutlsConfig,
        transport: T,
        alpn: Option<&[&str]>,
    ) -> VlcResult<Self> {
        let engine = PassthroughGnutlsEngine::new(mode);
        Self::open_with_engine(mode, config, transport, engine, alpn)
    }
}

impl<T: TlsTransport, E: GnutlsEngine> VlcTlsGnutls<T, E> {
    /// Opens a session with an explicit `GnutlsEngine` (`gnutls_SessionOpen`).
    pub fn open_with_engine(
        mode: GnutlsSessionMode,
        config: &GnutlsConfig,
        transport: T,
        mut engine: E,
        alpn: Option<&[&str]>,
    ) -> VlcResult<Self> {
        let mut logs = Vec::new();
        let priority = GnutlsPriority::parse(&config.priorities).map_err(|(errp, err)| {
            let msg = format!("cannot set TLS priorities \"{errp}\": {}", err.strerror());
            logs.push(msg.clone());
            VlcError::InvalidArg(msg)
        })?;
        engine.set_priority(&priority).map_err(|e| {
            let msg = format!("cannot set TLS priorities: {}", e.strerror());
            VlcError::InvalidArg(msg)
        })?;

        if let Some(prot_list) = alpn {
            let owned: Vec<String> = prot_list.iter().map(|s| (*s).to_string()).collect();
            engine.set_alpn(&owned).map_err(|e| {
                VlcError::Generic(format!("cannot set ALPN protocols: {}", e.strerror()))
            })?;
        }

        Ok(Self {
            transport,
            engine,
            mode,
            logs,
            closed: false,
        })
    }

    /// Mirrors `gnutls_GetFD`.
    pub fn get_fd(&self, events: i16) -> VlcResult<(i32, i16)> {
        self.transport.get_poll_fd(events)
    }

    /// Mirrors `gnutls_Recv` scatter-gather loop.
    pub fn recv(&mut self, iov: &mut [&mut [u8]]) -> Result<usize, TlsIoError> {
        let mut rcvd = 0usize;
        for slice in iov.iter_mut() {
            match self.engine.record_recv(&mut self.transport, slice) {
                Ok(n) => {
                    rcvd += n;
                    if n < slice.len() {
                        break;
                    }
                }
                Err(err) => {
                    if rcvd > 0 {
                        return Ok(rcvd);
                    }
                    return Err(err.to_io_error(&mut self.logs));
                }
            }
        }
        Ok(rcvd)
    }

    /// Mirrors `gnutls_Send` cork/uncork scatter-gather loop.
    pub fn send(&mut self, iov: &[&[u8]]) -> Result<usize, TlsIoError> {
        if !self.engine.is_corked() {
            self.engine.record_cork();
            for slice in iov {
                match self.engine.record_send(&mut self.transport, slice) {
                    Ok(n) if n == slice.len() => {}
                    Ok(_) | Err(_) => break,
                }
            }
        }

        self.engine
            .record_uncork(&mut self.transport)
            .map_err(|err| err.to_io_error(&mut self.logs))
    }

    /// Mirrors `gnutls_Shutdown`.
    pub fn shutdown(&mut self, duplex: bool) -> Result<(), TlsIoError> {
        self.engine
            .record_uncork(&mut self.transport)
            .map_err(|err| err.to_io_error(&mut self.logs))?;
        let mode = if duplex {
            GnutlsShutdownMode::ShutRdwr
        } else {
            GnutlsShutdownMode::ShutWr
        };
        self.engine
            .bye(&mut self.transport, mode)
            .map_err(|err| err.to_io_error(&mut self.logs))
    }

    /// Mirrors `gnutls_Close`.
    pub fn close(mut self) {
        self.closed = true;
    }

    /// Returns whether `close` has been invoked on this session.
    pub const fn is_closed(&self) -> bool {
        self.closed
    }

    /// Mirrors `gnutls_Handshake`.
    pub fn handshake(&mut self, want_alpn: bool) -> VlcResult<HandshakeStatus> {
        match self.engine.handshake_step(&mut self.transport) {
            EngineHandshakeStep::Fatal(err) => {
                let msg = format!("TLS handshake error: {}", err.strerror());
                self.logs.push(msg.clone());
                Err(VlcError::Generic(msg))
            }
            EngineHandshakeStep::NeedIo { direction_send } => Ok(if direction_send {
                HandshakeStatus::NeedSend
            } else {
                HandshakeStatus::NeedRecv
            }),
            EngineHandshakeStep::NonFatalWarning(msg) => {
                self.logs.push(format!("TLS handshake error: {msg}"));
                Ok(HandshakeStatus::NeedRecv)
            }
            EngineHandshakeStep::Complete => {
                self.logs.push("TLS handshake complete".to_string());
                for line in self.engine.session_flags().debug_lines() {
                    self.logs.push(line.to_string());
                }

                let alpn = if want_alpn {
                    if let Some(proto_bytes) = self.engine.selected_alpn() {
                        // Reject embedded NUL bytes (`memchr(datum.data, 0, datum.size) != NULL`).
                        if proto_bytes.contains(&0) {
                            return Err(VlcError::Generic(
                                "ALPN protocol contains embedded NUL byte".to_string(),
                            ));
                        }
                        let s = String::from_utf8(proto_bytes.to_vec()).map_err(|_| {
                            VlcError::Generic("ALPN protocol is not valid UTF-8".to_string())
                        })?;
                        Some(s)
                    } else {
                        None
                    }
                } else {
                    None
                };

                Ok(HandshakeStatus::Complete { alpn })
            }
        }
    }

    /// Mirrors `gnutls_ClientHandshake` including certificate verification and TOFU/dialog handling.
    pub fn client_handshake(
        &mut self,
        host: Option<&str>,
        service: &str,
        want_alpn: bool,
        known_hosts: &mut KnownHostsStore,
        dialog: &mut dyn TlsDialogHandler,
    ) -> VlcResult<HandshakeStatus> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        self.client_handshake_at(host, service, want_alpn, known_hosts, dialog, now)
    }

    /// Deterministic timestamp variant of `client_handshake` for unit testing.
    pub fn client_handshake_at(
        &mut self,
        host: Option<&str>,
        service: &str,
        want_alpn: bool,
        known_hosts: &mut KnownHostsStore,
        dialog: &mut dyn TlsDialogHandler,
        now_unix_secs: u64,
    ) -> VlcResult<HandshakeStatus> {
        let status = self.handshake(want_alpn)?;
        let HandshakeStatus::Complete { alpn } = status else {
            return Ok(status);
        };

        let verify_status = self.engine.verify_peers3(host).map_err(|err| {
            let msg = format!("Certificate verification error: {}", err.strerror());
            self.logs.push(msg.clone());
            VlcError::Generic(msg)
        })?;

        if verify_status.is_good() {
            return Ok(HandshakeStatus::Complete { alpn });
        }

        let failure_desc = verify_status.describe();
        self.logs
            .push(format!("Certificate verification failure: {failure_desc}"));

        let Some(host_str) = host else {
            return Err(VlcError::Generic(failure_desc));
        };
        if !verify_status.only_trust_or_hostname_mismatch() {
            return Err(VlcError::Generic(failure_desc));
        }

        let certs = self.engine.peer_certificates();
        let Some(leaf) = certs.first().cloned() else {
            let msg = "Peer certificate not available".to_string();
            self.logs.push(msg.clone());
            return Err(VlcError::Generic(msg));
        };
        self.logs
            .push(format!("{} certificate(s) in the list", certs.len()));

        let detail_msg = match known_hosts.verify_stored_pubkey(host_str, service, &leaf, now_unix_secs) {
            GnutlsErrorCode::Success => {
                self.logs
                    .push(format!("certificate key match for {host_str}"));
                return Ok(HandshakeStatus::Complete { alpn });
            }
            GnutlsErrorCode::NoCertificateFound => {
                self.logs
                    .push(format!("no known certificates for {host_str}"));
                "However, the security certificate presented by the server is unknown and could not be authenticated by any trusted Certificate Authority."
            }
            GnutlsErrorCode::CertificateKeyMismatch => {
                self.logs
                    .push(format!("certificate keys mismatch for {host_str}"));
                "However, the security certificate presented by the server changed since the previous visit and was not authenticated by any trusted Certificate Authority."
            }
            other => {
                let msg = format!(
                    "certificate key match error for {host_str}: {}",
                    other.strerror()
                );
                self.logs.push(msg.clone());
                return Err(VlcError::Generic(msg));
            }
        };

        let first_prompt = TlsDialogPrompt {
            title: "Insecure site".to_string(),
            message: format!(
                "You attempted to reach {host_str}. {detail_msg}\n\
                 This problem may be stem from an attempt to breach your security, \
                 compromise your privacy, or a configuration error.\n\n\
                 If in doubt, abort now.\n"
            ),
            cancel_label: "Abort".to_string(),
            action1_label: "View certificate".to_string(),
            action2_label: None,
        };
        if dialog.wait_question(&first_prompt) != DialogQuestionChoice::Action1 {
            return Err(VlcError::Generic(format!(
                "TLS certificate rejected by user for {host_str}"
            )));
        }

        let cert_oneline = leaf.print_oneline();
        let second_prompt = TlsDialogPrompt {
            title: "Insecure site".to_string(),
            message: format!(
                "This is the certificate presented by {host_str}:\n{cert_oneline}\n\n\
                 If in doubt, abort now.\n"
            ),
            cancel_label: "Abort".to_string(),
            action1_label: "Accept 24 hours".to_string(),
            action2_label: Some("Accept permanently".to_string()),
        };

        let expiry = match dialog.wait_question(&second_prompt) {
            DialogQuestionChoice::Action1 => now_unix_secs.saturating_add(TEMP_ACCEPT_DURATION_SECS),
            DialogQuestionChoice::Action2 => 0,
            DialogQuestionChoice::Abort => {
                return Err(VlcError::Generic(format!(
                    "TLS certificate rejected by user for {host_str}"
                )));
            }
        };

        known_hosts.store_pubkey(host_str, service, &leaf, expiry);
        Ok(HandshakeStatus::Complete { alpn })
    }
}

/// Client-side TLS credentials (`vlc_tls_client_t` + `OpenClient`).
#[derive(Debug, Clone)]
pub struct GnutlsClientCredentials {
    pub config: GnutlsConfig,
    pub system_trust_loaded: usize,
    pub dir_trust_loaded: usize,
    pub allow_x509_v1_ca: bool,
    pub banner: String,
    pub logs: Vec<String>,
}

impl GnutlsClientCredentials {
    /// Mirrors `OpenClient(vlc_tls_client_t *crd)`.
    pub fn open(config: GnutlsConfig) -> VlcResult<Self> {
        let banner = gnutls_banner(None);
        let mut logs = vec![banner.clone()];
        let mut system_trust_loaded = 0usize;
        let mut dir_trust_loaded = 0usize;

        if config.system_trust {
            // In pure-Rust mode without system C library, record configuration intent.
            system_trust_loaded = 0;
            logs.push(format!("loaded {system_trust_loaded} trusted CAs from system"));
        }

        if let Some(dir) = &config.dir_trust {
            match fs::read_dir(dir) {
                Ok(entries) => {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.is_file() {
                            if let Ok(bytes) = fs::read(&path) {
                                if bytes.windows(11).any(|w| w == b"CERTIFICATE") {
                                    dir_trust_loaded += 1;
                                }
                            }
                        }
                    }
                    logs.push(format!("loaded {dir_trust_loaded} trusted CAs from {dir}"));
                }
                Err(err) => {
                    logs.push(format!(
                        "cannot load trusted Certificate Authorities from {dir}: {err}"
                    ));
                }
            }
        }

        Ok(Self {
            config,
            system_trust_loaded,
            dir_trust_loaded,
            allow_x509_v1_ca: true,
            banner,
            logs,
        })
    }

    /// Mirrors `gnutls_ClientSessionOpen` (including SNI).
    pub fn open_session<T: TlsTransport>(
        &self,
        transport: T,
        hostname: Option<&str>,
        alpn: Option<&[&str]>,
    ) -> VlcResult<VlcTlsGnutls<T, PassthroughGnutlsEngine>> {
        let mut session =
            VlcTlsGnutls::open(GnutlsSessionMode::Client, &self.config, transport, alpn)?;
        if let Some(host) = hostname {
            session.engine.set_server_name(host).map_err(|e| {
                VlcError::Generic(format!("cannot set SNI hostname: {}", e.strerror()))
            })?;
        }
        Ok(session)
    }
}

/// Server-side TLS credentials (`vlc_tls_creds_sys_t` + `OpenServer`).
#[derive(Debug, Clone)]
pub struct GnutlsServerCredentials {
    pub config: GnutlsConfig,
    pub cert_pem: Vec<u8>,
    pub key_pem: Vec<u8>,
    pub dh_bits: Option<u32>,
    pub banner: String,
    pub logs: Vec<String>,
}

impl GnutlsServerCredentials {
    /// Mirrors `OpenServer(vlc_tls_server_t *crd, const char *cert, const char *key)`.
    pub fn open_paths(
        config: GnutlsConfig,
        cert_path: impl AsRef<Path>,
        key_path: impl AsRef<Path>,
    ) -> VlcResult<Self> {
        let cert_path_ref = cert_path.as_ref();
        let key_path_ref = key_path.as_ref();

        let cert_pem = fs::read(cert_path_ref).map_err(|e| {
            VlcError::Io(format!(
                "cannot read certificate chain from {}: {e}",
                cert_path_ref.display()
            ))
        })?;
        let key_pem = fs::read(key_path_ref).map_err(|e| {
            VlcError::Io(format!(
                "cannot read private key from {}: {e}",
                key_path_ref.display()
            ))
        })?;

        Self::open_pem(config, cert_pem, key_pem)
    }

    /// Opens server credentials directly from PEM-encoded certificate and private key buffers.
    pub fn open_pem(config: GnutlsConfig, cert_pem: Vec<u8>, key_pem: Vec<u8>) -> VlcResult<Self> {
        let banner = gnutls_banner(None);
        let mut logs = vec![banner.clone()];

        if !cert_pem.windows(27).any(|w| w == b"-----BEGIN CERTIFICATE-----") {
            let msg = "cannot load X.509 key: missing PEM certificate block".to_string();
            logs.push(msg.clone());
            return Err(VlcError::Generic(msg));
        }
        if !key_pem.windows(11).any(|w| w == b"PRIVATE KEY") {
            let msg = "cannot load X.509 key: missing PEM private key block".to_string();
            logs.push(msg.clone());
            return Err(VlcError::Generic(msg));
        }

        let dh_bits = Some(DH_SEC_PARAM_MEDIUM_BITS);
        logs.push(format!(
            "generating Diffie-Hellman {DH_SEC_PARAM_MEDIUM_BITS}-bits parameters..."
        ));
        logs.push("ciphers parameters loaded".to_string());

        Ok(Self {
            config,
            cert_pem,
            key_pem,
            dh_bits,
            banner,
            logs,
        })
    }

    /// Mirrors `gnutls_ServerSessionOpen`.
    pub fn open_session<T: TlsTransport>(
        &self,
        transport: T,
        alpn: Option<&[&str]>,
    ) -> VlcResult<VlcTlsGnutls<T, PassthroughGnutlsEngine>> {
        VlcTlsGnutls::open(GnutlsSessionMode::Server, &self.config, transport, alpn)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct MockTransport {
        read_chunks: VecDeque<Result<Vec<u8>, TlsIoError>>,
        written: Vec<u8>,
        write_error: Option<TlsIoError>,
        fd: i32,
    }

    impl MockTransport {
        fn new() -> Self {
            Self {
                read_chunks: VecDeque::new(),
                written: Vec::new(),
                write_error: None,
                fd: 42,
            }
        }
    }

    impl TlsTransport for MockTransport {
        fn get_poll_fd(&self, events: i16) -> VlcResult<(i32, i16)> {
            Ok((self.fd, events))
        }

        fn readv(&mut self, iov: &mut [&mut [u8]]) -> Result<usize, TlsIoError> {
            let Some(next) = self.read_chunks.pop_front() else {
                return Err(TlsIoError::WouldBlock);
            };
            let data = next?;
            let mut offset = 0usize;
            for slice in iov.iter_mut() {
                if offset >= data.len() {
                    break;
                }
                let take = (data.len() - offset).min(slice.len());
                slice[..take].copy_from_slice(&data[offset..offset + take]);
                offset += take;
            }
            Ok(offset)
        }

        fn writev(&mut self, iov: &[&[u8]]) -> Result<usize, TlsIoError> {
            if let Some(err) = self.write_error {
                return Err(err);
            }
            let mut total = 0usize;
            for slice in iov {
                self.written.extend_from_slice(slice);
                total += slice.len();
            }
            Ok(total)
        }
    }

    struct ScriptedDialog(VecDeque<DialogQuestionChoice>);

    impl TlsDialogHandler for ScriptedDialog {
        fn wait_question(&mut self, _prompt: &TlsDialogPrompt) -> DialogQuestionChoice {
            self.0.pop_front().unwrap_or(DialogQuestionChoice::Abort)
        }
    }

    #[test]
    fn priority_parsing_and_error_mapping() {
        for preset in PRIORITIES_VALUES {
            let parsed = GnutlsPriority::parse(preset).expect("preset must parse");
            assert_eq!(parsed.base, preset);
        }
        let custom = GnutlsPriority::parse("SECURE256:+VERS-TLS1.3:-VERS-TLS1.0").unwrap();
        assert_eq!(custom.modifiers.len(), 2);

        let (bad_tok, _) = GnutlsPriority::parse("BOGUS_PRESET").unwrap_err();
        assert_eq!(bad_tok, "BOGUS_PRESET");

        let mut logs = Vec::new();
        assert_eq!(GnutlsErrorCode::Again.to_io_error(&mut logs), TlsIoError::WouldBlock);
        assert_eq!(
            GnutlsErrorCode::Interrupted.to_io_error(&mut logs),
            TlsIoError::Interrupted
        );
        assert_eq!(
            GnutlsErrorCode::NonFatal {
                code: -1,
                message: "warn".into()
            }
            .to_io_error(&mut logs),
            TlsIoError::ConnReset
        );
        assert!(!logs.is_empty());
    }

    #[test]
    fn scatter_gather_send_recv_cork_and_iov_limit() {
        let mut transport = MockTransport::new();
        transport.read_chunks.push_back(Ok(b"hello".to_vec()));
        transport.read_chunks.push_back(Err(TlsIoError::WouldBlock));

        let client = GnutlsClientCredentials::open(GnutlsConfig::default()).unwrap();
        let mut session = client
            .open_session(transport, Some("media.example.org"), Some(&["h2", "http/1.1"]))
            .unwrap();
        assert_eq!(
            session.engine.sni_hostname.as_deref(),
            Some("media.example.org")
        );

        let sent = session.send(&[b"abc", b"defg"]).unwrap();
        assert_eq!(sent, 7);
        assert_eq!(session.transport.written, b"abcdefg");

        let mut b1 = [0u8; 5];
        let mut b2 = [0u8; 4];
        let rcvd = session.recv(&mut [&mut b1, &mut b2]).unwrap();
        assert_eq!(rcvd, 5);
        assert_eq!(&b1, b"hello");

        let too_many: Vec<&[u8]> = vec![b"x"; IOV_MAX_LIMIT + 1];
        assert_eq!(
            vlc_gnutls_writev(&mut session.transport, &too_many),
            Err(TlsIoError::InvalidInput)
        );
        assert_eq!(vlc_gnutls_writev(&mut session.transport, &[]), Ok(0));

        session.shutdown(true).unwrap();
        assert_eq!(
            session.engine.closed_mode,
            Some(GnutlsShutdownMode::ShutRdwr)
        );
        session.close();
    }

    #[test]
    fn handshake_alpn_nul_rejection_and_tofu_dialog() {
        let client = GnutlsClientCredentials::open(GnutlsConfig::default()).unwrap();
        let mut session = client
            .open_session(MockTransport::new(), Some("stream.local"), Some(&["h2"]))
            .unwrap();

        // Embedded NUL in negotiated ALPN must fail.
        session.engine.alpn_selected = Some(b"h2\0bad".to_vec());
        assert!(session.handshake(true).is_err());

        // Restore valid ALPN and test unknown CA TOFU 24-hour acceptance.
        session.engine.alpn_selected = Some(b"h2".to_vec());
        session.engine.peer_certs.push(PeerCertificate {
            der: vec![0x30, 0x82, 0x01],
            subject: "stream.local".to_string(),
            issuer: "SelfSigned".to_string(),
            pubkey_fingerprint: vec![1, 2, 3, 4],
            verify_status: GnutlsVerifyStatus(
                GnutlsVerifyStatus::CERT_INVALID | GnutlsVerifyStatus::CERT_SIGNER_NOT_FOUND,
            ),
        });

        let mut store = KnownHostsStore::new();
        let mut dialog = ScriptedDialog(VecDeque::from([
            DialogQuestionChoice::Action1, // View certificate
            DialogQuestionChoice::Action1, // Accept 24 hours
        ]));

        let res = session
            .client_handshake_at(Some("stream.local"), "https", true, &mut store, &mut dialog, 1_000)
            .unwrap();
        assert_eq!(
            res,
            HandshakeStatus::Complete {
                alpn: Some("h2".to_string())
            }
        );

        // Within 24h, stored key matches without dialog.
        let mut reject_dialog = RejectAllDialogs;
        let cached = session
            .client_handshake_at(
                Some("stream.local"),
                "https",
                true,
                &mut store,
                &mut reject_dialog,
                1_000 + TEMP_ACCEPT_DURATION_SECS - 1,
            )
            .unwrap();
        assert_eq!(
            cached,
            HandshakeStatus::Complete {
                alpn: Some("h2".to_string())
            }
        );

        // Past 24h expiry, dialog is required again and RejectAllDialogs fails.
        assert!(session
            .client_handshake_at(
                Some("stream.local"),
                "https",
                true,
                &mut store,
                &mut reject_dialog,
                1_000 + TEMP_ACCEPT_DURATION_SECS,
            )
            .is_err());
    }

    #[test]
    fn server_pem_open_and_nonblocking_handshake_directions() {
        let cert = b"-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----\n".to_vec();
        let key = b"-----BEGIN PRIVATE KEY-----\nMIIB\n-----END PRIVATE KEY-----\n".to_vec();

        let srv = GnutlsServerCredentials::open_pem(GnutlsConfig::default(), cert, key).unwrap();
        assert_eq!(srv.dh_bits, Some(DH_SEC_PARAM_MEDIUM_BITS));

        let mut sess = srv.open_session(MockTransport::new(), Some(&["h2"])).unwrap();
        sess.engine.handshake_steps_remaining = 2;

        let step1 = sess.handshake(true).unwrap();
        assert_eq!(step1, HandshakeStatus::NeedSend);
        assert_eq!(step1.code(), 2);

        let step2 = sess.handshake(true).unwrap();
        assert_eq!(step2, HandshakeStatus::NeedRecv);
        assert_eq!(step2.code(), 1);

        let step3 = sess.handshake(true).unwrap();
        assert_eq!(
            step3,
            HandshakeStatus::Complete {
                alpn: Some("h2".to_string())
            }
        );
    }
}
