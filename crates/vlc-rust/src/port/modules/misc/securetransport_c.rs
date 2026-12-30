//! Pure-Rust port of `videolan/vlc` `modules/misc/securetransport.c`.
//!
//! Upstream provenance:
//! - Source file: `modules/misc/securetransport.c` (~982 LOC)
//! - Copyright (C) 2013 David Fuhrmann
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!
//! This module implements VLC's Apple SecureTransport TLS client and server
//! backend state machine, socket I/O bridge (`readv`/`writev` <-> `OSStatus`),
//! ALPN protocol list marshaling, buffered partial-write tracking for
//! `errSSLWouldBlock`, peer certificate trust evaluation with interactive
//! temporary whitelist acceptance, and keychain-backed server identity/chain
//! loading — all in 100% safe, self-contained pure Rust.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// From MacErrors.h (not present on iOS in upstream C): `ioErr = -36`.
pub const IO_ERR: i32 = -36;

/// Dictionary key for accepted hostnames in the client certificate whitelist.
pub const CF_KEY_HOST: &str = "host";
/// Dictionary key for accepted leaf certificates in the client certificate whitelist.
pub const CF_KEY_CERTIFICATE: &str = "certificate";

/// VLC module metadata constants mirrored from `vlc_module_begin ()`.
pub const MODULE_DESCRIPTION_CLIENT: &str = "TLS support for OS X and iOS";
pub const MODULE_CAPABILITY_CLIENT: &str = "tls client";
pub const MODULE_DESCRIPTION_SERVER: &str = "TLS server support for OS X";
pub const MODULE_CAPABILITY_SERVER: &str = "tls server";
pub const MODULE_PRIORITY: i32 = 2;
pub const SUBCAT_ADVANCED_NETWORK: u32 = 304;

/// Exact warning prompt template presented to the user when peer certificate
/// trust evaluation fails and the leaf certificate is not yet whitelisted.
pub const INSECURE_SITE_MESSAGE_TEMPLATE: &str = concat!(
    "You attempted to reach {host}. ",
    "However the security certificate presented by the server ",
    "is unknown and could not be authenticated by any trusted ",
    "Certification Authority. ",
    "This problem may be caused by a configuration error ",
    "or an attempt to breach your security or your privacy.\n\n",
    "If in doubt, abort now.\n"
);

/// Apple SecureTransport / CoreFoundation `OSStatus` codes used by `securetransport.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum OsStatus {
    NoErr,
    IoErr,
    SslProtocol,
    SslNegotiation,
    SslFatalAlert,
    SslWouldBlock,
    SslSessionNotFound,
    SslClosedGraceful,
    SslClosedAbort,
    SslXCertChainInvalid,
    SslBadCert,
    SslCrypto,
    SslInternal,
    SslClosedNoNotify,
    SslServerAuthCompleted,
    SslConnectionRefused,
    Other(i32),
}

impl OsStatus {
    /// Convert from raw Apple `OSStatus` integer code.
    pub const fn from_code(code: i32) -> Self {
        match code {
            0 => Self::NoErr,
            IO_ERR => Self::IoErr,
            -9800 => Self::SslProtocol,
            -9801 => Self::SslNegotiation,
            -9802 => Self::SslFatalAlert,
            -9803 => Self::SslWouldBlock,
            -9804 => Self::SslSessionNotFound,
            -9805 => Self::SslClosedGraceful,
            -9806 => Self::SslClosedAbort,
            -9807 => Self::SslXCertChainInvalid,
            -9808 => Self::SslBadCert,
            -9809 => Self::SslCrypto,
            -9810 => Self::SslInternal,
            -9816 => Self::SslClosedNoNotify,
            -9841 => Self::SslServerAuthCompleted,
            -9844 => Self::SslConnectionRefused,
            other => Self::Other(other),
        }
    }

    /// Convert to raw Apple `OSStatus` integer code.
    pub const fn to_code(self) -> i32 {
        match self {
            Self::NoErr => 0,
            Self::IoErr => IO_ERR,
            Self::SslProtocol => -9800,
            Self::SslNegotiation => -9801,
            Self::SslFatalAlert => -9802,
            Self::SslWouldBlock => -9803,
            Self::SslSessionNotFound => -9804,
            Self::SslClosedGraceful => -9805,
            Self::SslClosedAbort => -9806,
            Self::SslXCertChainInvalid => -9807,
            Self::SslBadCert => -9808,
            Self::SslCrypto => -9809,
            Self::SslInternal => -9810,
            Self::SslClosedNoNotify => -9816,
            Self::SslServerAuthCompleted => -9841,
            Self::SslConnectionRefused => -9844,
            Self::Other(code) => code,
        }
    }
}

/// `SecTrustResultType` values evaluated by `SecTrustEvaluate`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum SecTrustResultType {
    Invalid = 0,
    Proceed = 1,
    Deny = 3,
    Unspecified = 4,
    RecoverableTrustFailure = 5,
    FatalTrustFailure = 6,
    OtherError = 7,
}

/// `SSLProtocolSide` passed to `SSLCreateContext`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SslProtocolSide {
    ServerSide,
    ClientSide,
}

/// `SSLConnectionType` passed to `SSLCreateContext`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SslConnectionType {
    StreamType,
}

/// `SSLSessionOption` flags configured via `SSLSetSessionOption`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SslSessionOption {
    BreakOnServerAuth,
    BreakOnCertRequested,
    BreakOnClientAuth,
}

/// Handshake return contract matching `st_Handshake` in `securetransport.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum HandshakeResult {
    /// Handshake completed successfully (`0`).
    Completed = 0,
    /// More would-be blocking receive is needed (`1`).
    NeedRecv = 1,
    /// More would-be blocking send is needed (`2`).
    NeedSend = 2,
}

/// POSIX `errno` subset mapped by `st_Error`, `st_SocketReadFunc`, `st_SocketWriteFunc`, and `st_Send`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum IoErrno {
    Again,
    Intr,
    ConnReset,
    Pipe,
    NoEnt,
    Other(i32),
}

impl IoErrno {
    pub fn into_vlc_error(self, context: &str) -> VlcError {
        match self {
            Self::Again => VlcError::Io(format!("{context}: EAGAIN")),
            Self::Intr => VlcError::Io(format!("{context}: EINTR")),
            Self::ConnReset => VlcError::Io(format!("{context}: ECONNRESET")),
            Self::Pipe => VlcError::Io(format!("{context}: EPIPE")),
            Self::NoEnt => VlcError::Io(format!("{context}: ENOENT")),
            Self::Other(code) => VlcError::Io(format!("{context}: errno {code}")),
        }
    }
}

/// Log severity levels mirroring `msg_Dbg`, `msg_Warn`, `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LogLevel {
    Debug,
    Warn,
    Error,
}

/// Captured diagnostic log entry.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TlsLogEntry {
    pub level: LogLevel,
    pub message: String,
}

/// Converts the VLC ALPN string slice to an ASCII-validated `Vec<String>`,
/// mirroring `alpnToCFArray(const char *const *alpn)`.
///
/// Upstream converts each entry with `kCFStringEncodingASCII` and returns `NULL`
/// (error) if any entry fails ASCII conversion.
pub fn alpn_to_cf_array(alpn: &[&str]) -> VlcResult<Vec<String>> {
    let mut alpn_values = Vec::with_capacity(alpn.len());
    for &entry in alpn {
        if !entry.is_ascii() {
            return Err(VlcError::InvalidArg(format!(
                "ALPN protocol entry is not valid ASCII: {entry:?}"
            )));
        }
        alpn_values.push(entry.to_owned());
    }
    Ok(alpn_values)
}

/// Returns a copy of the first entry of the ALPN array, or `None` if empty,
/// mirroring `CFArrayALPNCopyFirst(CFArrayRef alpnArray)`.
pub fn cf_array_alpn_copy_first(alpn_array: &[String]) -> Option<String> {
    alpn_array.first().cloned()
}

/// Formats the insecure-certificate prompt for `hostname`.
pub fn format_insecure_site_message(hostname: &str) -> String {
    INSECURE_SITE_MESSAGE_TEMPLATE.replace("{host}", hostname)
}

/// Representation of an X.509 certificate (`SecCertificateRef`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct SecCertificate {
    pub der: Vec<u8>,
    pub subject_summary: String,
}

impl SecCertificate {
    pub fn new(der: impl Into<Vec<u8>>, subject_summary: impl Into<String>) -> Self {
        Self {
            der: der.into(),
            subject_summary: subject_summary.into(),
        }
    }
}

/// Representation of a certificate + private key identity (`SecIdentityRef`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SecIdentity {
    pub certificate: SecCertificate,
    pub label: String,
}

/// Entry stored in `server_cert_chain` (`SecIdentity` leaf followed by CA `SecCertificate`s).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ServerCertChainItem {
    Identity(SecIdentity),
    Certificate(SecCertificate),
}

/// Representation of a Security.framework `SecTrustRef`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SecTrust {
    pub chain: Vec<SecCertificate>,
    pub anchor_certificates_enabled: bool,
    pub eval_result: SecTrustResultType,
}

impl SecTrust {
    pub fn new(chain: Vec<SecCertificate>, eval_result: SecTrustResultType) -> Self {
        Self {
            chain,
            anchor_certificates_enabled: false,
            eval_result,
        }
    }

    /// Mirrors `SecTrustSetAnchorCertificates(trust, NULL)`.
    pub fn set_anchor_certificates(&mut self, custom_anchors: Option<&[SecCertificate]>) -> OsStatus {
        self.anchor_certificates_enabled = custom_anchors.is_none();
        OsStatus::NoErr
    }

    /// Mirrors `SecTrustEvaluate(trust, &trust_eval_result)`.
    pub fn evaluate(&self) -> Result<SecTrustResultType, OsStatus> {
        Ok(self.eval_result)
    }

    /// Mirrors `SecTrustGetCertificateCount(trust)`.
    pub fn certificate_count(&self) -> usize {
        self.chain.len()
    }

    /// Mirrors `SecTrustGetCertificateAtIndex(trust, 0)`.
    pub fn certificate_at(&self, index: usize) -> Option<&SecCertificate> {
        self.chain.get(index)
    }
}

/// Entry in `vlc_tls_creds_sys_t::whitelist` (`host` + leaf `certificate`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WhitelistEntry {
    pub host: String,
    pub certificate: SecCertificate,
}

/// Credentials state mirrored from `vlc_tls_creds_sys_t`.
#[derive(Debug, Clone, Default)]
pub struct VlcTlsCredsSys {
    pub whitelist: Vec<WhitelistEntry>,
    pub server_cert_chain: Option<Vec<ServerCertChainItem>>,
}

impl VlcTlsCredsSys {
    pub fn new_client() -> Self {
        Self {
            whitelist: Vec::new(),
            server_cert_chain: None,
        }
    }

    pub fn new_server(server_cert_chain: Vec<ServerCertChainItem>) -> Self {
        Self {
            whitelist: Vec::new(),
            server_cert_chain: Some(server_cert_chain),
        }
    }

    pub fn is_whitelisted(&self, host: &str, leaf_cert: &SecCertificate) -> bool {
        self.whitelist
            .iter()
            .any(|entry| entry.host == host && &entry.certificate == leaf_cert)
    }

    pub fn add_to_whitelist(&mut self, host: impl Into<String>, leaf_cert: SecCertificate) {
        let host = host.into();
        if !self.is_whitelisted(&host, &leaf_cert) {
            self.whitelist.push(WhitelistEntry {
                host,
                certificate: leaf_cert,
            });
        }
    }
}

/// Underlying socket abstraction corresponding to `vlc_tls_t *sock`.
pub trait VlcTlsSocket {
    /// Reads up to `buf.len()` bytes (`readv` equivalent).
    /// Returns `Ok(0)` on EOF.
    fn read(&mut self, buf: &mut [u8]) -> Result<usize, IoErrno>;

    /// Writes up to `buf.len()` bytes (`writev` equivalent).
    fn write(&mut self, buf: &[u8]) -> Result<usize, IoErrno>;

    /// Returns poll file descriptor / events (`vlc_tls_GetPollFD` equivalent).
    fn get_poll_fd(&self, events: &mut i16) -> i32;
}

/// Dialog callback matching `vlc_dialog_wait_question`.
///
/// Returns `1` when the user accepts the certificate temporarily, `0` (or anything else) to abort.
pub trait CertificatePromptHandler {
    fn prompt_insecure_site(&mut self, title: &str, text: &str, cancel: &str, action1: &str) -> i32;
}

/// Default non-interactive prompt handler that rejects untrusted certificates (`0`).
#[derive(Debug, Default, Copy, Clone)]
pub struct RejectUntrustedPrompt;

impl CertificatePromptHandler for RejectUntrustedPrompt {
    fn prompt_insecure_site(
        &mut self,
        _title: &str,
        _text: &str,
        _cancel: &str,
        _action1: &str,
    ) -> i32 {
        0
    }
}

/// Keychain store abstraction for `OpenServer` (`SecKeychainSearch*`, `SecIdentityCreateWithCertificate`).
pub trait KeychainProvider {
    fn find_identity_and_chain_by_label(
        &self,
        cert_label: &str,
    ) -> VlcResult<(SecIdentity, Vec<SecCertificate>)>;
}

/// Simple in-memory keychain provider for pure-Rust server credential initialization.
#[derive(Debug, Default, Clone)]
pub struct InMemoryKeychain {
    entries: Vec<(SecIdentity, Vec<SecCertificate>)>,
}

impl InMemoryKeychain {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, identity: SecIdentity, full_chain: Vec<SecCertificate>) {
        self.entries.push((identity, full_chain));
    }
}

impl KeychainProvider for InMemoryKeychain {
    fn find_identity_and_chain_by_label(
        &self,
        cert_label: &str,
    ) -> VlcResult<(SecIdentity, Vec<SecCertificate>)> {
        self.entries
            .iter()
            .find(|(id, _)| id.label == cert_label)
            .cloned()
            .ok_or_else(|| {
                VlcError::NotFound(format!(
                    "Cannot find certificate with alias {cert_label}"
                ))
            })
    }
}

/// I/O callback functions passed to `SSLSetIOFuncs`, bridging `SSLContextRef` to `VlcTlsSocket`.
pub struct SslIoCallbacks<'a> {
    pub read_fn: &'a mut dyn FnMut(&mut [u8]) -> (OsStatus, usize),
    pub write_fn: &'a mut dyn FnMut(&[u8]) -> (OsStatus, usize),
}

/// Abstraction over Apple SecureTransport's `SSLContextRef`.
pub trait SslContextBackend {
    fn set_peer_domain_name(&mut self, hostname: &str) -> OsStatus;
    fn set_alpn_protocols(&mut self, protocols: &[String]) -> OsStatus;
    fn copy_alpn_protocols(&self) -> Result<Option<Vec<String>>, OsStatus>;
    fn set_session_option(&mut self, option: SslSessionOption, value: bool) -> OsStatus;
    fn set_enable_cert_verify(&mut self, enabled: bool) -> OsStatus;
    fn set_certificate(&mut self, cert_chain: &[ServerCertChainItem]) -> OsStatus;
    fn copy_peer_trust(&self) -> Result<Option<SecTrust>, OsStatus>;
    fn handshake(&mut self, io: &mut SslIoCallbacks<'_>) -> OsStatus;
    fn write(&mut self, data: &[u8], io: &mut SslIoCallbacks<'_>) -> (OsStatus, usize);
    fn read(&mut self, buf: &mut [u8], io: &mut SslIoCallbacks<'_>) -> (OsStatus, usize);
    fn close(&mut self, io: &mut SslIoCallbacks<'_>) -> OsStatus;
}

/// Pure-Rust deterministic in-memory `SSLContextRef` state machine suitable for
/// protocol state testing, buffered write retry verification, and ALPN/trust handling.
#[derive(Debug, Clone)]
pub struct InMemorySslContext {
    pub side: SslProtocolSide,
    pub connection_type: SslConnectionType,
    pub peer_domain: Option<String>,
    pub configured_alpn: Option<Vec<String>>,
    pub negotiated_alpn: Option<Vec<String>>,
    pub break_on_server_auth: bool,
    pub cert_verify_enabled: bool,
    pub server_cert_chain: Option<Vec<ServerCertChainItem>>,
    pub peer_trust: Option<SecTrust>,
    pub handshake_script: VecDeque<OsStatus>,
    pub write_would_block_once: bool,
    pub buffered_write_data: Vec<u8>,
    pub read_partial_then_would_block: bool,
    pub close_status: OsStatus,
    pub handshake_done: bool,
    pub closed: bool,
}

impl InMemorySslContext {
    pub fn new(side: SslProtocolSide, connection_type: SslConnectionType) -> Self {
        Self {
            side,
            connection_type,
            peer_domain: None,
            configured_alpn: None,
            negotiated_alpn: None,
            break_on_server_auth: false,
            cert_verify_enabled: true,
            server_cert_chain: None,
            peer_trust: None,
            handshake_script: VecDeque::new(),
            write_would_block_once: false,
            buffered_write_data: Vec::new(),
            read_partial_then_would_block: false,
            close_status: OsStatus::NoErr,
            handshake_done: false,
            closed: false,
        }
    }
}

impl SslContextBackend for InMemorySslContext {
    fn set_peer_domain_name(&mut self, hostname: &str) -> OsStatus {
        self.peer_domain = Some(hostname.to_owned());
        OsStatus::NoErr
    }

    fn set_alpn_protocols(&mut self, protocols: &[String]) -> OsStatus {
        self.configured_alpn = Some(protocols.to_vec());
        if self.negotiated_alpn.is_none() && !protocols.is_empty() {
            self.negotiated_alpn = Some(vec![protocols[0].clone()]);
        }
        OsStatus::NoErr
    }

    fn copy_alpn_protocols(&self) -> Result<Option<Vec<String>>, OsStatus> {
        Ok(self.negotiated_alpn.clone())
    }

    fn set_session_option(&mut self, option: SslSessionOption, value: bool) -> OsStatus {
        if option == SslSessionOption::BreakOnServerAuth {
            self.break_on_server_auth = value;
        }
        OsStatus::NoErr
    }

    fn set_enable_cert_verify(&mut self, enabled: bool) -> OsStatus {
        self.cert_verify_enabled = enabled;
        OsStatus::NoErr
    }

    fn set_certificate(&mut self, cert_chain: &[ServerCertChainItem]) -> OsStatus {
        self.server_cert_chain = Some(cert_chain.to_vec());
        OsStatus::NoErr
    }

    fn copy_peer_trust(&self) -> Result<Option<SecTrust>, OsStatus> {
        Ok(self.peer_trust.clone())
    }

    fn handshake(&mut self, io: &mut SslIoCallbacks<'_>) -> OsStatus {
        if let Some(next_status) = self.handshake_script.pop_front() {
            if next_status == OsStatus::SslWouldBlock {
                // Exercise socket I/O callback to update b_blocking_send / recv state.
                let mut probe = [0u8; 1];
                let (r_status, _) = (io.read_fn)(&mut probe);
                if r_status == OsStatus::SslWouldBlock {
                    return OsStatus::SslWouldBlock;
                }
            }
            if next_status == OsStatus::NoErr {
                self.handshake_done = true;
            }
            return next_status;
        }
        self.handshake_done = true;
        OsStatus::NoErr
    }

    fn write(&mut self, data: &[u8], io: &mut SslIoCallbacks<'_>) -> (OsStatus, usize) {
        if self.write_would_block_once {
            self.write_would_block_once = false;
            self.buffered_write_data.extend_from_slice(data);
            return (OsStatus::SslWouldBlock, 0);
        }

        let to_send: Vec<u8> = if !self.buffered_write_data.is_empty() && data.is_empty() {
            std::mem::take(&mut self.buffered_write_data)
        } else {
            data.to_vec()
        };

        if to_send.is_empty() {
            return (OsStatus::NoErr, 0);
        }

        let (status, written) = (io.write_fn)(&to_send);
        if status == OsStatus::SslWouldBlock && written < to_send.len() {
            self.buffered_write_data = to_send[written..].to_vec();
        }
        (status, if data.is_empty() { 0 } else { written })
    }

    fn read(&mut self, buf: &mut [u8], io: &mut SslIoCallbacks<'_>) -> (OsStatus, usize) {
        let (status, read_len) = (io.read_fn)(buf);
        if self.read_partial_then_would_block && read_len > 0 {
            self.read_partial_then_would_block = false;
            return (OsStatus::SslWouldBlock, read_len);
        }
        (status, read_len)
    }

    fn close(&mut self, _io: &mut SslIoCallbacks<'_>) -> OsStatus {
        self.closed = true;
        self.close_status
    }
}

/// Core TLS session structure mirroring `vlc_tls_st_t` in `modules/misc/securetransport.c`.
pub struct VlcTlsSt<S: VlcTlsSocket, C: SslContextBackend> {
    pub context: C,
    pub cred: Arc<Mutex<VlcTlsCredsSys>>,
    pub send_buffered_bytes: usize,
    pub sock: S,
    pub blocking_send: bool,
    pub handshaked: bool,
    pub server_mode: bool,
    pub io_lock: Mutex<()>,
    pub last_errno: Option<IoErrno>,
    pub logs: Vec<TlsLogEntry>,
}

impl<S: VlcTlsSocket, C: SslContextBackend> VlcTlsSt<S, C> {
    fn log(&mut self, level: LogLevel, message: impl Into<String>) {
        self.logs.push(TlsLogEntry {
            level,
            message: message.into(),
        });
    }

    /// Maps a SecureTransport `OSStatus` error to `errno` and `-1` (`VlcError`),
    /// mirroring `st_Error(vlc_tls_t *obj, int val)`.
    pub fn st_error(&mut self, val: OsStatus) -> VlcError {
        let err = match val {
            OsStatus::SslWouldBlock => IoErrno::Again,
            OsStatus::SslClosedGraceful | OsStatus::SslClosedAbort => {
                self.log(
                    LogLevel::Debug,
                    format!("Connection closed with code {}", val.to_code()),
                );
                IoErrno::ConnReset
            }
            other => {
                self.log(
                    LogLevel::Error,
                    format!("Found error {}", other.to_code()),
                );
                IoErrno::ConnReset
            }
        };
        self.last_errno = Some(err);
        err.into_vlc_error("securetransport")
    }

    /// Socket read callback passed to SecureTransport (`st_SocketReadFunc`).
    pub fn socket_read_func(
        sock: &mut S,
        blocking_send: &mut bool,
        logs: &mut Vec<TlsLogEntry>,
        data: &mut [u8],
    ) -> (OsStatus, usize) {
        let mut offset = 0usize;
        let mut ret_value = OsStatus::NoErr;

        while offset < data.len() {
            match sock.read(&mut data[offset..]) {
                Ok(0) => {
                    logs.push(TlsLogEntry {
                        level: LogLevel::Debug,
                        message: "found eof".to_owned(),
                    });
                    ret_value = OsStatus::SslClosedGraceful;
                    break;
                }
                Ok(n) => {
                    offset += n;
                }
                Err(IoErrno::NoEnt) => {
                    ret_value = OsStatus::SslClosedGraceful;
                    break;
                }
                Err(IoErrno::ConnReset) => {
                    ret_value = OsStatus::SslClosedAbort;
                    break;
                }
                Err(IoErrno::Again) => {
                    ret_value = OsStatus::SslWouldBlock;
                    *blocking_send = false;
                    break;
                }
                Err(other) => {
                    let remaining = data.len() - offset;
                    logs.push(TlsLogEntry {
                        level: LogLevel::Error,
                        message: format!(
                            "try to read {remaining} bytes, got error {other:?}"
                        ),
                    });
                    ret_value = OsStatus::IoErr;
                    break;
                }
            }
        }

        (ret_value, offset)
    }

    /// Socket write callback passed to SecureTransport (`st_SocketWriteFunc`).
    pub fn socket_write_func(
        sock: &mut S,
        blocking_send: &mut bool,
        logs: &mut Vec<TlsLogEntry>,
        data: &[u8],
    ) -> (OsStatus, usize) {
        let mut offset = 0usize;
        let mut ret_value = OsStatus::NoErr;

        while offset < data.len() {
            match sock.write(&data[offset..]) {
                Ok(n) => {
                    offset += n;
                }
                Err(IoErrno::Again) => {
                    ret_value = OsStatus::SslWouldBlock;
                    *blocking_send = true;
                    break;
                }
                Err(IoErrno::Pipe | IoErrno::ConnReset) => {
                    ret_value = OsStatus::SslClosedAbort;
                    break;
                }
                Err(other) => {
                    logs.push(TlsLogEntry {
                        level: LogLevel::Error,
                        message: format!("error while writing: {other:?}"),
                    });
                    ret_value = OsStatus::IoErr;
                    break;
                }
            }
        }

        (ret_value, offset)
    }

    /// Validates the server certificate chain and prompts / checks the per-credential
    /// temporary whitelist on trust failure, mirroring `st_validateServerCertificate`.
    pub fn validate_server_certificate(
        &mut self,
        hostname: &str,
        prompt_handler: &mut dyn CertificatePromptHandler,
    ) -> VlcResult<()> {
        let mut trust = match self.context.copy_peer_trust() {
            Ok(Some(trust)) => trust,
            _ => {
                self.log(LogLevel::Error, "error getting certificate chain");
                return Err(VlcError::Generic("error getting certificate chain".into()));
            }
        };

        if trust.set_anchor_certificates(None) != OsStatus::NoErr {
            self.log(LogLevel::Error, "error setting anchor certificates");
            return Err(VlcError::Generic("error setting anchor certificates".into()));
        }

        let trust_eval_result = match trust.evaluate() {
            Ok(res) => res,
            Err(_) => {
                self.log(LogLevel::Error, "error calling SecTrustEvaluate");
                return Err(VlcError::Generic("error calling SecTrustEvaluate".into()));
            }
        };

        match trust_eval_result {
            SecTrustResultType::Unspecified | SecTrustResultType::Proceed => {
                self.log(
                    LogLevel::Debug,
                    format!(
                        "certificate verification successful, result is {:?}",
                        trust_eval_result
                    ),
                );
                return Ok(());
            }
            _ => {
                self.log(
                    LogLevel::Warn,
                    format!(
                        "certificate verification failed, result is {:?}",
                        trust_eval_result
                    ),
                );
            }
        }

        if trust.certificate_count() == 0 {
            return Err(VlcError::Generic("empty peer certificate chain".into()));
        }

        let leaf_cert = trust
            .certificate_at(0)
            .cloned()
            .ok_or_else(|| VlcError::Generic("missing leaf certificate".into()))?;

        let is_whitelisted = {
            let cred = self
                .cred
                .lock()
                .map_err(|_| VlcError::Generic("credentials lock poisoned".into()))?;
            cred.is_whitelisted(hostname, &leaf_cert)
        };
        if is_whitelisted {
            self.log(
                LogLevel::Warn,
                "certificate already accepted, continuing",
            );
            return Ok(());
        }

        let msg = format_insecure_site_message(hostname);
        let answer = prompt_handler.prompt_insecure_site(
            "Insecure site",
            &msg,
            "Abort",
            "Accept certificate temporarily",
        );

        if answer == 1 {
            self.log(
                LogLevel::Warn,
                "Proceeding despite of failed certificate validation",
            );
            let mut cred = self
                .cred
                .lock()
                .map_err(|_| VlcError::Generic("credentials lock poisoned".into()))?;
            cred.add_to_whitelist(hostname, leaf_cert);
            Ok(())
        } else {
            Err(VlcError::Generic(format!(
                "untrusted certificate rejected for {hostname}"
            )))
        }
    }

    /// Drives the TLS handshake (`st_Handshake`), returning `Completed`,
    /// `NeedRecv`, or `NeedSend`, and optionally extracting the negotiated ALPN protocol.
    pub fn handshake(
        &mut self,
        host: Option<&str>,
        _service: Option<&str>,
        mut alp: Option<&mut Option<String>>,
        prompt_handler: &mut dyn CertificatePromptHandler,
    ) -> VlcResult<HandshakeResult> {
        const MAX_AUTH_CONTINUATIONS: usize = 8;

        for _ in 0..MAX_AUTH_CONTINUATIONS {
            let ret_value = self.run_handshake_step();

            if let Some(ref mut alp_out) = alp {
                match self.context.copy_alpn_protocols() {
                    Ok(Some(alpn_array)) => {
                        let first = cf_array_alpn_copy_first(&alpn_array);
                        if first.is_none() {
                            return Err(VlcError::Generic("empty ALPN protocol list".into()));
                        }
                        **alp_out = first;
                    }
                    Ok(None) | Err(_) => {
                        **alp_out = None;
                    }
                }
            }

            if ret_value == OsStatus::SslWouldBlock {
                self.log(LogLevel::Debug, "handshake is blocked, try again later");
                return Ok(if self.blocking_send {
                    HandshakeResult::NeedSend
                } else {
                    HandshakeResult::NeedRecv
                });
            }

            match ret_value {
                OsStatus::NoErr => {
                    if !self.server_mode {
                        let host_str = host.unwrap_or("");
                        self.validate_server_certificate(host_str, prompt_handler)?;
                    }
                    self.log(LogLevel::Debug, "handshake completed successfully");
                    self.handshaked = true;
                    return Ok(HandshakeResult::Completed);
                }
                OsStatus::SslServerAuthCompleted => {
                    self.log(
                        LogLevel::Debug,
                        "SSLHandshake returned errSSLServerAuthCompleted, continuing handshake",
                    );
                    continue;
                }
                OsStatus::SslConnectionRefused => {
                    self.log(LogLevel::Error, "connection was refused");
                    return Err(VlcError::Io("connection was refused".into()));
                }
                OsStatus::SslNegotiation => {
                    self.log(LogLevel::Error, "cipher suite negotiation failed");
                    return Err(VlcError::Generic("cipher suite negotiation failed".into()));
                }
                OsStatus::SslFatalAlert => {
                    self.log(LogLevel::Error, "fatal error occurred during handshake");
                    return Err(VlcError::Generic(
                        "fatal error occurred during handshake".into(),
                    ));
                }
                other => {
                    self.log(
                        LogLevel::Error,
                        format!("handshake returned error {}", other.to_code()),
                    );
                    return Err(VlcError::Generic(format!(
                        "handshake returned error {}",
                        other.to_code()
                    )));
                }
            }
        }

        Err(VlcError::Generic(
            "exceeded maximum errSSLServerAuthCompleted continuations".into(),
        ))
    }

    fn run_handshake_step(&mut self) -> OsStatus {
        let mut blocking_send = self.blocking_send;
        let mut logs = std::mem::take(&mut self.logs);
        let sock = &mut self.sock;
        let context = &mut self.context;

        // SecureTransport only invokes read or write sequentially within a single step.
        // Use a cell-free split by buffering read/write through a shared socket proxy.
        let mut proxy = SocketIoProxy {
            sock,
            blocking_send: &mut blocking_send,
            logs: &mut logs,
        };
        let status = Self::with_proxy_io(&mut proxy, |io| context.handshake(io));
        self.blocking_send = blocking_send;
        self.logs = logs;
        status
    }

    fn with_proxy_io<R>(
        proxy: &mut SocketIoProxy<'_, S>,
        f: impl FnOnce(&mut SslIoCallbacks<'_>) -> R,
    ) -> R {
        use std::cell::RefCell;
        let proxy_cell = RefCell::new(proxy);
        let mut read_fn = |buf: &mut [u8]| {
            let mut guard = proxy_cell.borrow_mut();
            let p = &mut **guard;
            Self::socket_read_func(p.sock, p.blocking_send, p.logs, buf)
        };
        let mut write_fn = |data: &[u8]| {
            let mut guard = proxy_cell.borrow_mut();
            let p = &mut **guard;
            Self::socket_write_func(p.sock, p.blocking_send, p.logs, data)
        };
        let mut io = SslIoCallbacks {
            read_fn: &mut read_fn,
            write_fn: &mut write_fn,
        };
        f(&mut io)
    }

    /// Mirrors `st_GetFD`.
    pub fn get_fd(&self, events: &mut i16) -> i32 {
        self.sock.get_poll_fd(events)
    }

    /// Sends data through a TLS session (`st_Send`), preserving the exact curl-adapted
    /// `errSSLWouldBlock` internal-cache flush protocol from `securetransport.c`.
    pub fn send(&mut self, iov: &[&[u8]]) -> VlcResult<usize> {
        if iov.is_empty() {
            return Ok(0);
        }

        let _guard = self
            .io_lock
            .lock()
            .map_err(|_| VlcError::Generic("session lock poisoned".into()))?;

        // EAGAIN is not expected by net_Write in client mode, so use EINTR there.
        let again_err = if self.server_mode {
            IoErrno::Again
        } else {
            IoErrno::Intr
        };

        let mut blocking_send = self.blocking_send;
        let mut logs = std::mem::take(&mut self.logs);

        let (ret, mut actual_size) = {
            let mut proxy = SocketIoProxy {
                sock: &mut self.sock,
                blocking_send: &mut blocking_send,
                logs: &mut logs,
            };
            let context = &mut self.context;
            if self.send_buffered_bytes > 0 {
                let (ret, actual) = Self::with_proxy_io(&mut proxy, |io| context.write(&[], io));
                (ret, actual)
            } else {
                let first = iov[0];
                let (ret, actual) = Self::with_proxy_io(&mut proxy, |io| context.write(first, io));
                (ret, actual)
            }
        };

        self.blocking_send = blocking_send;
        self.logs = logs;

        if self.send_buffered_bytes > 0 {
            if ret == OsStatus::NoErr {
                actual_size = self.send_buffered_bytes;
                self.send_buffered_bytes = 0;
            } else if ret == OsStatus::SslWouldBlock {
                self.last_errno = Some(again_err);
                return Err(again_err.into_vlc_error("st_Send"));
            }
        } else if ret == OsStatus::SslWouldBlock {
            self.send_buffered_bytes = iov[0].len();
            self.last_errno = Some(again_err);
            return Err(again_err.into_vlc_error("st_Send"));
        }

        drop(_guard);

        if ret != OsStatus::NoErr {
            Err(self.st_error(ret))
        } else {
            Ok(actual_size)
        }
    }

    /// Receives data through a TLS session (`st_Recv`).
    pub fn recv(&mut self, iov: &mut [&mut [u8]]) -> VlcResult<usize> {
        if iov.is_empty() {
            return Ok(0);
        }

        let _guard = self
            .io_lock
            .lock()
            .map_err(|_| VlcError::Generic("session lock poisoned".into()))?;

        let mut blocking_send = self.blocking_send;
        let mut logs = std::mem::take(&mut self.logs);

        let (ret, actual_size) = {
            let mut proxy = SocketIoProxy {
                sock: &mut self.sock,
                blocking_send: &mut blocking_send,
                logs: &mut logs,
            };
            let context = &mut self.context;
            let first = &mut *iov[0];
            Self::with_proxy_io(&mut proxy, |io| context.read(first, io))
        };

        self.blocking_send = blocking_send;
        self.logs = logs;
        drop(_guard);

        if ret == OsStatus::SslWouldBlock && actual_size > 0 {
            return Ok(actual_size);
        }

        if ret == OsStatus::SslClosedNoNotify || ret == OsStatus::SslClosedGraceful {
            self.log(
                LogLevel::Debug,
                format!("Got close notification with code {}", ret.to_code()),
            );
            return Ok(0);
        }

        if ret != OsStatus::NoErr {
            Err(self.st_error(ret))
        } else {
            Ok(actual_size)
        }
    }

    /// Closes a TLS session cleanly (`st_SessionShutdown`).
    pub fn session_shutdown(&mut self, _duplex: bool) -> Result<(), OsStatus> {
        self.log(LogLevel::Debug, "shutdown TLS session");

        let ret = if self.handshaked {
            let mut blocking_send = self.blocking_send;
            let mut logs = std::mem::take(&mut self.logs);
            let close_ret = {
                let mut proxy = SocketIoProxy {
                    sock: &mut self.sock,
                    blocking_send: &mut blocking_send,
                    logs: &mut logs,
                };
                let context = &mut self.context;
                Self::with_proxy_io(&mut proxy, |io| context.close(io))
            };
            self.blocking_send = blocking_send;
            self.logs = logs;
            close_ret
        } else {
            OsStatus::NoErr
        };

        if ret != OsStatus::NoErr {
            self.log(
                LogLevel::Warn,
                format!("Cannot close ssl context ({})", ret.to_code()),
            );
            return Err(ret);
        }

        Ok(())
    }
}

struct SocketIoProxy<'a, S: VlcTlsSocket> {
    sock: &'a mut S,
    blocking_send: &'a mut bool,
    logs: &'a mut Vec<TlsLogEntry>,
}

/// Client-side TLS credentials object (`vlc_tls_client_t`).
#[derive(Debug, Clone)]
pub struct VlcTlsClient {
    pub sys: Arc<Mutex<VlcTlsCredsSys>>,
    pub logs: Vec<TlsLogEntry>,
}

impl VlcTlsClient {
    /// Initializes client-side TLS credentials (`OpenClient`).
    pub fn open() -> Self {
        Self {
            sys: Arc::new(Mutex::new(VlcTlsCredsSys::new_client())),
            logs: vec![TlsLogEntry {
                level: LogLevel::Debug,
                message: "open st client".to_owned(),
            }],
        }
    }

    /// Opens a client-side TLS session (`st_ClientSessionOpen`).
    pub fn open_session<S: VlcTlsSocket, C: SslContextBackend>(
        &mut self,
        sock: S,
        mut context: C,
        hostname: &str,
        alpn: Option<&[&str]>,
    ) -> VlcResult<VlcTlsSt<S, C>> {
        self.logs.push(TlsLogEntry {
            level: LogLevel::Debug,
            message: format!("open TLS session for {hostname}"),
        });

        let mut logs = Vec::new();
        let ret = context.set_peer_domain_name(hostname);
        if ret != OsStatus::NoErr {
            return Err(VlcError::Generic("cannot set peer domain name".into()));
        }

        if let Some(protocols) = alpn {
            let alpn_values = alpn_to_cf_array(protocols)?;
            let alpn_ret = context.set_alpn_protocols(&alpn_values);
            if alpn_ret != OsStatus::NoErr {
                logs.push(TlsLogEntry {
                    level: LogLevel::Error,
                    message: format!("failed setting ALPN protocols ({})", alpn_ret.to_code()),
                });
            }
        }

        // Disable automatic validation so manual validation handles untrusted certs.
        if context.set_session_option(SslSessionOption::BreakOnServerAuth, true) != OsStatus::NoErr {
            return Err(VlcError::Generic("cannot set session option".into()));
        }
        if context.set_enable_cert_verify(false) != OsStatus::NoErr {
            return Err(VlcError::Generic("error setting enable cert verify".into()));
        }

        Ok(VlcTlsSt {
            context,
            cred: Arc::clone(&self.sys),
            send_buffered_bytes: 0,
            sock,
            blocking_send: false,
            handshaked: false,
            server_mode: false,
            io_lock: Mutex::new(()),
            last_errno: None,
            logs,
        })
    }

    /// Tears down client-side TLS credentials (`st_ClientDestroy`).
    pub fn destroy(mut self) {
        self.logs.push(TlsLogEntry {
            level: LogLevel::Debug,
            message: "close secure transport client".to_owned(),
        });
    }
}

/// Server-side TLS credentials object (`vlc_tls_server_t`).
#[derive(Debug, Clone)]
pub struct VlcTlsServer {
    pub sys: Arc<Mutex<VlcTlsCredsSys>>,
    pub logs: Vec<TlsLogEntry>,
}

impl VlcTlsServer {
    /// Initializes server-side TLS credentials from keychain (`OpenServer`).
    pub fn open(
        cert_label: &str,
        _key: Option<&str>,
        keychain: &dyn KeychainProvider,
    ) -> VlcResult<Self> {
        let mut logs = vec![TlsLogEntry {
            level: LogLevel::Debug,
            message: "open st server".to_owned(),
        }];

        let (cert_identity, cert_chain) = keychain.find_identity_and_chain_by_label(cert_label)?;

        let mut server_cert_chain = Vec::with_capacity(cert_chain.len().max(1));
        server_cert_chain.push(ServerCertChainItem::Identity(cert_identity));

        logs.push(TlsLogEntry {
            level: LogLevel::Debug,
            message: format!(
                "Found certificate chain with {} entries for server certificate",
                cert_chain.len()
            ),
        });

        for ca_cert in cert_chain.into_iter().skip(1) {
            server_cert_chain.push(ServerCertChainItem::Certificate(ca_cert));
        }

        Ok(Self {
            sys: Arc::new(Mutex::new(VlcTlsCredsSys::new_server(server_cert_chain))),
            logs,
        })
    }

    /// Opens a server-side TLS session (`st_ServerSessionOpen`).
    pub fn open_session<S: VlcTlsSocket, C: SslContextBackend>(
        &mut self,
        sock: S,
        mut context: C,
        _alpn: Option<&[&str]>,
    ) -> VlcResult<VlcTlsSt<S, C>> {
        self.logs.push(TlsLogEntry {
            level: LogLevel::Debug,
            message: "open TLS server session".to_owned(),
        });

        let server_chain = {
            let cred = self
                .sys
                .lock()
                .map_err(|_| VlcError::Generic("server credentials lock poisoned".into()))?;
            cred.server_cert_chain.clone().unwrap_or_default()
        };

        if context.set_certificate(&server_chain) != OsStatus::NoErr {
            return Err(VlcError::Generic("cannot set server certificate".into()));
        }

        Ok(VlcTlsSt {
            context,
            cred: Arc::clone(&self.sys),
            send_buffered_bytes: 0,
            sock,
            blocking_send: false,
            handshaked: false,
            server_mode: true,
            io_lock: Mutex::new(()),
            last_errno: None,
            logs: Vec::new(),
        })
    }

    /// Performs server-side TLS handshake (`st_ServerHandshake`).
    pub fn handshake<S: VlcTlsSocket, C: SslContextBackend>(
        session: &mut VlcTlsSt<S, C>,
        alp: Option<&mut Option<String>>,
    ) -> VlcResult<HandshakeResult> {
        let mut reject = RejectUntrustedPrompt;
        session.handshake(None, None, alp, &mut reject)
    }

    /// Tears down server-side TLS credentials (`st_ServerDestroy`).
    pub fn destroy(mut self) {
        self.logs.push(TlsLogEntry {
            level: LogLevel::Debug,
            message: "close secure transport server".to_owned(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockSocket {
        read_queue: VecDeque<Result<Vec<u8>, IoErrno>>,
        written: Vec<u8>,
        write_errors: VecDeque<IoErrno>,
        fd: i32,
    }

    impl MockSocket {
        fn new() -> Self {
            Self {
                read_queue: VecDeque::new(),
                written: Vec::new(),
                write_errors: VecDeque::new(),
                fd: 42,
            }
        }
    }

    impl VlcTlsSocket for MockSocket {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize, IoErrno> {
            match self.read_queue.pop_front() {
                Some(Ok(chunk)) => {
                    let n = chunk.len().min(buf.len());
                    buf[..n].copy_from_slice(&chunk[..n]);
                    if n < chunk.len() {
                        self.read_queue.push_front(Ok(chunk[n..].to_vec()));
                    }
                    Ok(n)
                }
                Some(Err(e)) => Err(e),
                None => Ok(0),
            }
        }

        fn write(&mut self, buf: &[u8]) -> Result<usize, IoErrno> {
            if let Some(err) = self.write_errors.pop_front() {
                return Err(err);
            }
            self.written.extend_from_slice(buf);
            Ok(buf.len())
        }

        fn get_poll_fd(&self, events: &mut i16) -> i32 {
            *events |= 0x0001;
            self.fd
        }
    }

    struct AcceptPrompt {
        calls: usize,
        answer: i32,
    }

    impl CertificatePromptHandler for AcceptPrompt {
        fn prompt_insecure_site(
            &mut self,
            _title: &str,
            _text: &str,
            _cancel: &str,
            _action1: &str,
        ) -> i32 {
            self.calls += 1;
            self.answer
        }
    }

    #[test]
    fn alpn_marshaling_and_status_codes() {
        assert_eq!(OsStatus::from_code(-9803), OsStatus::SslWouldBlock);
        assert_eq!(OsStatus::IoErr.to_code(), -36);

        let arr = alpn_to_cf_array(&["h2", "http/1.1"]).expect("ASCII ALPN");
        assert_eq!(arr, vec!["h2", "http/1.1"]);
        assert_eq!(cf_array_alpn_copy_first(&arr).as_deref(), Some("h2"));
        assert_eq!(cf_array_alpn_copy_first(&[]), None);

        assert!(alpn_to_cf_array(&["h2", "bad-\u{00e9}"]).is_err());
    }

    #[test]
    fn handshake_validation_and_whitelist_reuse() {
        let mut client = VlcTlsClient::open();
        let leaf = SecCertificate::new(vec![1, 2, 3, 4], "example.test");

        let mut ctx1 = InMemorySslContext::new(SslProtocolSide::ClientSide, SslConnectionType::StreamType);
        ctx1.peer_trust = Some(SecTrust::new(
            vec![leaf.clone()],
            SecTrustResultType::RecoverableTrustFailure,
        ));
        ctx1.handshake_script
            .push_back(OsStatus::SslServerAuthCompleted);
        ctx1.handshake_script.push_back(OsStatus::NoErr);

        let mut sess1 = client
            .open_session(MockSocket::new(), ctx1, "example.test", Some(&["h2"]))
            .expect("open session 1");
        let mut prompt = AcceptPrompt { calls: 0, answer: 1 };
        let mut negotiated = None;
        let res = sess1
            .handshake(
                Some("example.test"),
                Some("443"),
                Some(&mut negotiated),
                &mut prompt,
            )
            .expect("handshake should succeed after user accepts");
        assert_eq!(res, HandshakeResult::Completed);
        assert_eq!(negotiated.as_deref(), Some("h2"));
        assert_eq!(prompt.calls, 1);
        assert!(sess1.handshaked);

        // Second session to same host + cert should hit whitelist without prompting again.
        let mut ctx2 = InMemorySslContext::new(SslProtocolSide::ClientSide, SslConnectionType::StreamType);
        ctx2.peer_trust = Some(SecTrust::new(
            vec![leaf],
            SecTrustResultType::RecoverableTrustFailure,
        ));
        let mut sess2 = client
            .open_session(MockSocket::new(), ctx2, "example.test", None)
            .expect("open session 2");
        let res2 = sess2
            .handshake(Some("example.test"), None, None, &mut prompt)
            .expect("whitelisted cert should succeed");
        assert_eq!(res2, HandshakeResult::Completed);
        assert_eq!(prompt.calls, 1);
    }

    #[test]
    fn buffered_send_and_recv_close_behavior() {
        let mut client = VlcTlsClient::open();
        let mut ctx = InMemorySslContext::new(SslProtocolSide::ClientSide, SslConnectionType::StreamType);
        ctx.write_would_block_once = true;
        ctx.read_partial_then_would_block = true;

        let mut sock = MockSocket::new();
        sock.read_queue.push_back(Ok(b"hello".to_vec()));

        let mut sess = client
            .open_session(sock, ctx, "stream.local", None)
            .expect("open session");

        // First send caches payload and returns EINTR in client mode.
        let err = sess.send(&[b"payload"]).expect_err("would block");
        assert_eq!(sess.last_errno, Some(IoErrno::Intr));
        assert!(matches!(err, VlcError::Io(_)));
        assert_eq!(sess.send_buffered_bytes, 7);

        // Retry flushes buffered bytes and reports original buffered length.
        let sent = sess.send(&[b"payload"]).expect("flush buffered bytes");
        assert_eq!(sent, 7);
        assert_eq!(sess.send_buffered_bytes, 0);
        assert_eq!(sess.sock.written, b"payload");

        // Recv returns partial bytes even when SSLRead returns errSSLWouldBlock.
        let mut buf = [0u8; 16];
        let n = sess.recv(&mut [&mut buf]).expect("partial read");
        assert_eq!(&buf[..n], b"hello");

        // Subsequent EOF returns 0 cleanly.
        let eof = sess.recv(&mut [&mut buf]).expect("clean EOF");
        assert_eq!(eof, 0);

        let mut events = 0i16;
        assert_eq!(sess.get_fd(&mut events), 42);
        assert_eq!(events, 0x0001);

        // Verify socket write error mapping (`EAGAIN` sets blocking_send=true, `EPIPE` -> ClosedAbort).
        let mut blocking_send = false;
        let mut logs = Vec::new();
        sess.sock.write_errors.push_back(IoErrno::Again);
        let (st_again, written_again) = VlcTlsSt::<MockSocket, InMemorySslContext>::socket_write_func(
            &mut sess.sock,
            &mut blocking_send,
            &mut logs,
            b"abc",
        );
        assert_eq!(st_again, OsStatus::SslWouldBlock);
        assert_eq!(written_again, 0);
        assert!(blocking_send);

        sess.sock.write_errors.push_back(IoErrno::Pipe);
        let (st_pipe, _) = VlcTlsSt::<MockSocket, InMemorySslContext>::socket_write_func(
            &mut sess.sock,
            &mut blocking_send,
            &mut logs,
            b"abc",
        );
        assert_eq!(st_pipe, OsStatus::SslClosedAbort);
    }

    #[test]
    fn server_keychain_open_and_handshake() {
        let leaf = SecCertificate::new(vec![0x30, 0x82], "vlc.server");
        let ca = SecCertificate::new(vec![0x30, 0x83], "vlc.ca");
        let identity = SecIdentity {
            certificate: leaf.clone(),
            label: "my-cert".to_owned(),
        };
        let mut keychain = InMemoryKeychain::new();
        keychain.insert(identity, vec![leaf, ca.clone()]);

        let mut server = VlcTlsServer::open("my-cert", None, &keychain).expect("open server");
        let ctx = InMemorySslContext::new(SslProtocolSide::ServerSide, SslConnectionType::StreamType);
        let mut session = server
            .open_session(MockSocket::new(), ctx, None)
            .expect("open server session");

        assert_eq!(
            session
                .context
                .server_cert_chain
                .as_ref()
                .map(|c| c.len()),
            Some(2)
        );
        assert_eq!(
            VlcTlsServer::handshake(&mut session, None).expect("server handshake"),
            HandshakeResult::Completed
        );
        session.session_shutdown(true).expect("shutdown");
        assert!(session.context.closed);
    }
}
