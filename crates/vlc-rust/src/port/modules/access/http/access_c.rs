//! Pure-Rust port of `videolan/vlc` `modules/access/http/access.c`
//! ("HTTP/TLS VLC access plug-in").
//!
//! Copyright © 2015 Rémi Denis-Courmont (upstream VLC C implementation)
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::fmt;

use crate::prelude::*;

/// Upstream VLC module identifier (`MODULE_STRING`).
pub const MODULE_STRING: &str = "http";
/// Module human-readable description.
pub const MODULE_DESCRIPTION: &str = "HTTPS input";
/// Module short name.
pub const MODULE_SHORTNAME: &str = "HTTPS";
/// Module capability name.
pub const MODULE_CAPABILITY: &str = "access";
/// Module capability priority score.
pub const MODULE_PRIORITY: i32 = 2;
/// Module URI scheme shortcuts.
pub const MODULE_SHORTCUTS: &[&str] = &["https", "http"];

/// Configuration option keys declared by `modules/access/http/access.c`.
pub const CFG_HTTP_CONTINUOUS: &str = "http-continuous";
pub const CFG_HTTP_FORWARD_COOKIES: &str = "http-forward-cookies";
pub const CFG_HTTP_REFERRER: &str = "http-referrer";
pub const CFG_HTTP_USER_AGENT: &str = "http-user-agent";
pub const CFG_HTTP_COOKIES: &str = "http-cookies";
pub const CFG_NETWORK_CACHING: &str = "network-caching";

/// Default `network-caching` delay in milliseconds when inherited from VLC config.
pub const DEFAULT_NETWORK_CACHING_MS: i64 = 1000;

/// Sentinel returned by `HttpResource::get_size` when content length is unknown
/// (mirrors `(uintmax_t)-1` / `UINT64_MAX` in upstream `file.h`).
pub const HTTP_SIZE_UNKNOWN: u64 = u64::MAX;

/// Upstream `VLC_ACCESS_REDIRECT` status code (`-3` in `vlc_access.h`).
pub const VLC_ACCESS_REDIRECT: i32 = -3;

/// Upstream `VLC_SUCCESS` / `VLC_EGENERIC` / `VLC_ENOMEM` return codes.
pub const VLC_SUCCESS: i32 = 0;
pub const VLC_EGENERIC: i32 = -1;
pub const VLC_ENOMEM: i32 = -2;

/// Metadata for a module configuration option (`add_bool` / `add_string`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleOptionDesc {
    pub name: &'static str,
    pub default_value: &'static str,
    pub text: &'static str,
    pub long_text: &'static str,
    pub is_safe: bool,
    pub is_private: bool,
    pub is_volatile: bool,
}

/// Static module descriptor mirroring `vlc_module_begin() ... vlc_module_end()`.
pub const HTTP_MODULE_OPTIONS: &[ModuleOptionDesc] = &[
    ModuleOptionDesc {
        name: CFG_HTTP_CONTINUOUS,
        default_value: "false",
        text: "Continuous stream",
        long_text: "Keep reading a resource that keeps being updated.",
        is_safe: false,
        is_private: false,
        is_volatile: true,
    },
    ModuleOptionDesc {
        name: CFG_HTTP_FORWARD_COOKIES,
        default_value: "true",
        text: "Cookies forwarding",
        long_text: "Forward cookies across HTTP redirections.",
        is_safe: false,
        is_private: false,
        is_volatile: false,
    },
    ModuleOptionDesc {
        name: CFG_HTTP_REFERRER,
        default_value: "",
        text: "Referrer",
        long_text: "Provide the referral URL, i.e. HTTP \"Referer\" (sic).",
        is_safe: true,
        is_private: false,
        is_volatile: true,
    },
    ModuleOptionDesc {
        name: CFG_HTTP_USER_AGENT,
        default_value: "",
        text: "User agent",
        long_text: "Override the name and version of the application as \
                    provided to the HTTP server, i.e. the HTTP \"User-Agent\". \
                    Name and version must be separated by a forward slash, \
                    e.g. \"FooBar/1.2.3\".",
        is_safe: true,
        is_private: true,
        is_volatile: false,
    },
];

/// Access stream mode selected in `Open`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessMode {
    File,
    Live,
}

/// Stream control queries handled by `FileControl` and `LiveControl`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    CanDownload,
    GetSize,
    GetPtsDelay,
    GetContentType,
    SetPauseState(bool),
}

/// Response values returned by `HttpAccess::control`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamControlValue {
    Bool(bool),
    Size(u64),
    PtsDelay(VlcTick),
    ContentType(Option<String>),
    Ack,
}

/// Opaque cookie jar reference (`vlc_http_cookie_jar_t *`) inherited via `"http-cookies"`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HttpCookieJar {
    pub cookies: Vec<String>,
}

/// Configuration variables read via `var_Inherit*` in `Open` and `FileControl`/`LiveControl`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpAccessConfig {
    pub url: String,
    pub continuous: bool,
    pub forward_cookies: bool,
    pub referrer: Option<String>,
    pub user_agent: Option<String>,
    pub network_caching_ms: i64,
    pub cookie_jar: Option<HttpCookieJar>,
}

impl HttpAccessConfig {
    /// Creates a default configuration for `url` matching `access.c` module defaults.
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            continuous: false,
            forward_cookies: true,
            referrer: None,
            user_agent: None,
            network_caching_ms: DEFAULT_NETWORK_CACHING_MS,
            cookie_jar: None,
        }
    }
}

/// Credential state mirroring `struct vlc_credential`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HttpCredential {
    pub url: String,
    pub authtype: Option<String>,
    pub realm: Option<String>,
    pub scopes: Vec<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub token: Option<String>,
}

impl HttpCredential {
    /// Initializes credential state for a parsed URL (`vlc_credential_init`).
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            ..Self::default()
        }
    }
}

/// Outcome of a credential store / keystore query (`vlc_credential_get*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialLookupResult {
    /// Credentials found (`0` in C).
    Found,
    /// No credentials found (non-zero, non-`EINTR` in C).
    NotFound,
    /// User cancelled / interrupted (`-EINTR` in C).
    Interrupted,
}

/// Abstraction over `vlc_credential_get`, `vlc_credential_get_bearer`, and `vlc_credential_store`.
pub trait HttpCredentialStore {
    /// Looks up username/password credentials, optionally prompting with title and realm message.
    fn get(
        &mut self,
        cred: &mut HttpCredential,
        dialog_title: Option<&str>,
        dialog_prompt: Option<&str>,
    ) -> CredentialLookupResult;

    /// Looks up a Bearer token for the current credential realm and scopes.
    fn get_bearer(&mut self, cred: &mut HttpCredential) -> CredentialLookupResult;

    /// Persists valid credentials in the keystore after a successful connection.
    fn store(&mut self, cred: &HttpCredential);
}

/// Abstraction over `struct vlc_http_resource` (`file.h` / `live.h` / `resource.h`).
pub trait HttpResource {
    /// Sets HTTP Basic login credentials (`vlc_http_res_set_login`).
    fn set_login(&mut self, username: Option<&str>, password: Option<&str>) -> VlcResult<()>;

    /// Sets HTTP Bearer authorization token (`vlc_http_res_set_bearer`).
    fn set_bearer(&mut self, token: Option<&str>) -> VlcResult<()>;

    /// Opens/queries the current HTTP response status (`vlc_http_res_get_status`).
    /// Negative return values indicate a connection failure.
    fn get_status(&mut self) -> i32;

    /// Returns the Basic authentication realm from `WWW-Authenticate` (`vlc_http_res_get_basic_realm`).
    fn get_basic_realm(&self) -> Option<String>;

    /// Returns `true` if a Bearer challenge exists at `index` (`vlc_http_res_has_bearer_challenge`).
    fn has_bearer_challenge(&self, index: usize) -> bool;

    /// Extracts a parameter (e.g. `"realm"`, `"scope"`) from Bearer challenge `index`
    /// (`vlc_http_res_get_bearer_param`).
    fn get_bearer_param(&self, index: usize, param: &str) -> Option<String>;

    /// Returns redirect target URL if the response is a redirect (`vlc_http_res_get_redirect`).
    fn get_redirect(&self) -> Option<String>;

    /// Returns the MIME content type (`vlc_http_res_get_type`).
    fn get_type(&self) -> Option<String>;

    /// Reads the next data block (`vlc_http_file_read` / `vlc_http_live_read`).
    fn read(&mut self) -> Option<VlcFrame>;

    /// Returns `true` if byte-range seeking is supported (`vlc_http_file_can_seek`).
    fn can_seek(&self) -> bool;

    /// Returns content size in bytes, or `HTTP_SIZE_UNKNOWN` (`u64::MAX`) if unknown
    /// (`vlc_http_file_get_size`).
    fn get_size(&self) -> u64;

    /// Seeks to byte offset `pos` (`vlc_http_file_seek`).
    fn seek(&mut self, pos: u64) -> VlcResult<()>;
}

/// Abstraction over `struct vlc_http_mgr` (`connmgr.h`).
pub trait HttpManager {
    /// Creates an HTTP file resource (`vlc_http_file_create`).
    fn create_file(
        &mut self,
        url: &str,
        user_agent: Option<&str>,
        referrer: Option<&str>,
    ) -> VlcResult<Box<dyn HttpResource>>;

    /// Creates an HTTP live stream resource (`vlc_http_live_create`).
    fn create_live(
        &mut self,
        url: &str,
        user_agent: Option<&str>,
        referrer: Option<&str>,
    ) -> VlcResult<Box<dyn HttpResource>>;
}

/// Factory creating a `vlc_http_mgr` with an optional cookie jar (`vlc_http_mgr_create`).
pub trait HttpManagerFactory {
    type Manager: HttpManager;

    fn create_manager(&mut self, cookie_jar: Option<&HttpCookieJar>) -> VlcResult<Self::Manager>;
}

/// Error returned when `Open` fails before attaching the stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HttpAccessError {
    NoMem,
    Interrupted,
    ManagerCreateFailed(String),
    ResourceCreateFailed(String),
    ConnectionFailure,
    HttpStatus(i32),
}

impl fmt::Display for HttpAccessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoMem => write!(f, "out of memory"),
            Self::Interrupted => write!(f, "HTTP credential lookup interrupted"),
            Self::ManagerCreateFailed(msg) => write!(f, "HTTP manager creation failed: {msg}"),
            Self::ResourceCreateFailed(msg) => write!(f, "HTTP resource creation failed: {msg}"),
            Self::ConnectionFailure => write!(f, "HTTP connection failure"),
            Self::HttpStatus(code) => write!(f, "HTTP {code} error"),
        }
    }
}

impl std::error::Error for HttpAccessError {}

impl From<HttpAccessError> for VlcError {
    fn from(err: HttpAccessError) -> Self {
        match err {
            HttpAccessError::NoMem => VlcError::NoMem,
            other => VlcError::Generic(other.to_string()),
        }
    }
}

/// Outcome of `open_http_access` (`VLC_SUCCESS` vs `VLC_ACCESS_REDIRECT`).
pub enum OpenOutcome<M: HttpManager> {
    Opened(HttpAccess<M>),
    Redirect { location: String },
}

impl<M: HttpManager> fmt::Debug for OpenOutcome<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Opened(access) => f.debug_tuple("Opened").field(access).finish(),
            Self::Redirect { location } => f
                .debug_struct("Redirect")
                .field("location", location)
                .finish(),
        }
    }
}

/// Active HTTP access state (`access_sys_t` + `stream_t` callbacks).
pub struct HttpAccess<M: HttpManager> {
    pub url: String,
    pub mode: AccessMode,
    pub network_caching_ms: i64,
    manager: Option<M>,
    resource: Option<Box<dyn HttpResource>>,
}

impl<M: HttpManager> fmt::Debug for HttpAccess<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpAccess")
            .field("url", &self.url)
            .field("mode", &self.mode)
            .field("network_caching_ms", &self.network_caching_ms)
            .field("has_manager", &self.manager.is_some())
            .field("has_resource", &self.resource.is_some())
            .finish()
    }
}

impl<M: HttpManager> HttpAccess<M> {
    /// Returns the active access mode (`AccessMode::File` or `AccessMode::Live`).
    pub fn mode(&self) -> AccessMode {
        self.mode
    }

    /// Reads the next data block (`FileRead` / `LiveRead`).
    /// Sets `*eof = true` when the underlying resource returns `None`.
    pub fn read_block(&mut self, eof: &mut bool) -> Option<VlcFrame> {
        let res = self.resource.as_mut()?;
        let block = res.read();
        if block.is_none() {
            // Note: upstream `LiveRead` also sets `*eof = true` when `vlc_http_live_read` returns NULL.
            *eof = true;
        }
        block
    }

    /// Seeks to `pos` in file mode (`FileSeek`). Live mode has `pf_seek = NULL`.
    pub fn seek(&mut self, pos: u64) -> VlcResult<()> {
        match self.mode {
            AccessMode::File => {
                let res = self
                    .resource
                    .as_mut()
                    .ok_or_else(|| VlcError::Generic("missing HTTP resource".into()))?;
                res.seek(pos)
                    .map_err(|_| VlcError::Generic("HTTP seek failed".into()))
            }
            AccessMode::Live => Err(VlcError::Unsupported(
                "HTTP live access does not support seeking".into(),
            )),
        }
    }

    /// Handles stream control queries (`FileControl` or `LiveControl`).
    pub fn control(&self, query: StreamQuery) -> VlcResult<StreamControlValue> {
        let res = self
            .resource
            .as_deref()
            .ok_or_else(|| VlcError::Generic("missing HTTP resource".into()))?;
        match self.mode {
            AccessMode::File => file_control(res, self.network_caching_ms, query),
            AccessMode::Live => live_control(res, self.network_caching_ms, query),
        }
    }

    /// Releases the HTTP resource and connection manager (`Close`).
    /// Matches upstream `Close()` teardown order: destroy resource first, then manager.
    pub fn close(mut self) {
        self.resource.take();
        self.manager.take();
    }
}

impl<M: HttpManager> Drop for HttpAccess<M> {
    fn drop(&mut self) {
        // Ensure resource is dropped before manager, mirroring `Close()`.
        self.resource.take();
        self.manager.take();
    }
}

/// Port of `FileControl` from `modules/access/http/access.c`.
pub fn file_control(
    resource: &dyn HttpResource,
    network_caching_ms: i64,
    query: StreamQuery,
) -> VlcResult<StreamControlValue> {
    match query {
        StreamQuery::CanSeek => Ok(StreamControlValue::Bool(resource.can_seek())),
        StreamQuery::CanFastSeek => Ok(StreamControlValue::Bool(false)),
        StreamQuery::CanPause | StreamQuery::CanControlPace | StreamQuery::CanDownload => {
            Ok(StreamControlValue::Bool(true))
        }
        StreamQuery::GetSize => {
            let val = resource.get_size();
            if val >= HTTP_SIZE_UNKNOWN {
                return Err(VlcError::Generic("HTTP file size unknown".into()));
            }
            Ok(StreamControlValue::Size(val))
        }
        StreamQuery::GetPtsDelay => Ok(StreamControlValue::PtsDelay(vlc_tick_from_ms(
            network_caching_ms,
        ))),
        StreamQuery::GetContentType => Ok(StreamControlValue::ContentType(resource.get_type())),
        StreamQuery::SetPauseState(_) => Ok(StreamControlValue::Ack),
    }
}

/// Port of `LiveControl` from `modules/access/http/access.c`.
pub fn live_control(
    resource: &dyn HttpResource,
    network_caching_ms: i64,
    query: StreamQuery,
) -> VlcResult<StreamControlValue> {
    match query {
        StreamQuery::CanSeek
        | StreamQuery::CanFastSeek
        | StreamQuery::CanPause
        | StreamQuery::CanControlPace => Ok(StreamControlValue::Bool(false)),
        StreamQuery::GetPtsDelay => Ok(StreamControlValue::PtsDelay(vlc_tick_from_ms(
            network_caching_ms,
        ))),
        StreamQuery::GetContentType => Ok(StreamControlValue::ContentType(resource.get_type())),
        StreamQuery::CanDownload | StreamQuery::GetSize | StreamQuery::SetPauseState(_) => Err(
            VlcError::Generic("unsupported live HTTP stream control query".into()),
        ),
    }
}

/// Port of `SplitScopes` from `modules/access/http/access.c`.
///
/// Splits a space-delimited OAuth/Bearer scope string (identical to `strtok_r(str, " ", &save)`).
pub fn split_scopes(scopes: Option<&str>) -> Vec<String> {
    let Some(s) = scopes else {
        return Vec::new();
    };
    s.split(' ')
        .filter(|token| !token.is_empty())
        .map(str::to_string)
        .collect()
}

/// Port of `Open` from `modules/access/http/access.c`.
///
/// Creates the HTTP connection manager and file/live resource, negotiates HTTP
/// Basic and Bearer authentication (401 loop), checks connection errors,
/// redirects, and status codes `>= 300`, and stores valid credentials.
pub fn open_http_access<F, C>(
    config: &mut HttpAccessConfig,
    factory: &mut F,
    cred_store: &mut C,
) -> Result<OpenOutcome<F::Manager>, HttpAccessError>
where
    F: HttpManagerFactory,
    C: HttpCredentialStore,
{
    let jar = if config.forward_cookies {
        config.cookie_jar.as_ref()
    } else {
        None
    };

    let mut manager = factory
        .create_manager(jar)
        .map_err(|e| HttpAccessError::ManagerCreateFailed(e.to_string()))?;

    let ua = config.user_agent.as_deref();
    let referer = config.referrer.as_deref();
    let live = config.continuous;

    let mut resource = if live {
        manager.create_live(&config.url, ua, referer)
    } else {
        manager.create_file(&config.url, ua, referer)
    }
    .map_err(|e| HttpAccessError::ResourceCreateFailed(e.to_string()))?;

    let mut crd = HttpCredential::new(&config.url);

    match cred_store.get(&mut crd, None, None) {
        CredentialLookupResult::Found => {
            let _ = resource.set_login(crd.username.as_deref(), crd.password.as_deref());
        }
        CredentialLookupResult::Interrupted => {
            drop(resource);
            drop(manager);
            return Err(HttpAccessError::Interrupted);
        }
        CredentialLookupResult::NotFound => {
            if cred_store.get_bearer(&mut crd) == CredentialLookupResult::Found {
                let _ = resource.set_bearer(crd.token.as_deref());
            }
        }
    }

    let mut status = resource.get_status();
    let mut bearer_retried = false;

    while status == 401 {
        let realm = resource.get_basic_realm();
        let mut progress = false;

        if !bearer_retried {
            let mut i = 0;
            while !progress && resource.has_bearer_challenge(i) {
                let bearer_realm = resource.get_bearer_param(i, "realm");
                let bearer_scope = resource.get_bearer_param(i, "scope");

                bearer_retried = true;
                crd.realm = bearer_realm;
                crd.scopes = split_scopes(bearer_scope.as_deref());
                progress = cred_store.get_bearer(&mut crd) == CredentialLookupResult::Found;
                if progress {
                    let _ = resource.set_bearer(crd.token.as_deref());
                }
                crd.realm = None;
                crd.scopes.clear();
                i += 1;
            }
        }

        if !progress {
            if let Some(ref basic_realm) = realm {
                crd.authtype = Some("Basic".to_string());
                crd.realm = Some(basic_realm.clone());
                let prompt = format!(
                    "Please enter a valid login name and a password for realm {basic_realm}."
                );
                if cred_store.get(&mut crd, Some("HTTP authentication"), Some(&prompt))
                    == CredentialLookupResult::Found
                {
                    let _ = resource.set_login(crd.username.as_deref(), crd.password.as_deref());
                    progress = true;
                }
            }
        }

        if !progress {
            break;
        }

        status = resource.get_status();
    }

    if status < 0 {
        drop(resource);
        drop(manager);
        return Err(HttpAccessError::ConnectionFailure);
    }

    if let Some(redir) = resource.get_redirect() {
        config.url = redir.clone();
        drop(resource);
        drop(manager);
        return Ok(OpenOutcome::Redirect { location: redir });
    }

    if status >= 300 {
        drop(resource);
        drop(manager);
        return Err(HttpAccessError::HttpStatus(status));
    }

    cred_store.store(&crd);

    Ok(OpenOutcome::Opened(HttpAccess {
        url: config.url.clone(),
        mode: if live { AccessMode::Live } else { AccessMode::File },
        network_caching_ms: config.network_caching_ms,
        manager: Some(manager),
        resource: Some(resource),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone)]
    struct BearerChallenge {
        realm: Option<String>,
        scope: Option<String>,
    }

    #[derive(Debug)]
    struct MockResource {
        statuses: Vec<i32>,
        status_idx: usize,
        basic_realm: Option<String>,
        bearer_challenges: Vec<BearerChallenge>,
        redirect: Option<String>,
        content_type: Option<String>,
        can_seek: bool,
        size: u64,
        blocks: Vec<Vec<u8>>,
        read_idx: usize,
        seek_offset: u64,
        seek_fails: bool,
        logins: Vec<(Option<String>, Option<String>)>,
        bearers: Vec<Option<String>>,
    }

    impl Default for MockResource {
        fn default() -> Self {
            Self {
                statuses: vec![200],
                status_idx: 0,
                basic_realm: None,
                bearer_challenges: Vec::new(),
                redirect: None,
                content_type: Some("video/mp4".into()),
                can_seek: true,
                size: 4096,
                blocks: vec![b"hello".to_vec(), b"world".to_vec()],
                read_idx: 0,
                seek_offset: 0,
                seek_fails: false,
                logins: Vec::new(),
                bearers: Vec::new(),
            }
        }
    }

    impl HttpResource for MockResource {
        fn set_login(&mut self, username: Option<&str>, password: Option<&str>) -> VlcResult<()> {
            self.logins
                .push((username.map(str::to_string), password.map(str::to_string)));
            Ok(())
        }

        fn set_bearer(&mut self, token: Option<&str>) -> VlcResult<()> {
            self.bearers.push(token.map(str::to_string));
            Ok(())
        }

        fn get_status(&mut self) -> i32 {
            let s = self
                .statuses
                .get(self.status_idx)
                .copied()
                .unwrap_or_else(|| *self.statuses.last().unwrap_or(&-1));
            self.status_idx += 1;
            s
        }

        fn get_basic_realm(&self) -> Option<String> {
            self.basic_realm.clone()
        }

        fn has_bearer_challenge(&self, index: usize) -> bool {
            index < self.bearer_challenges.len()
        }

        fn get_bearer_param(&self, index: usize, param: &str) -> Option<String> {
            let ch = self.bearer_challenges.get(index)?;
            match param {
                "realm" => ch.realm.clone(),
                "scope" => ch.scope.clone(),
                _ => None,
            }
        }

        fn get_redirect(&self) -> Option<String> {
            self.redirect.clone()
        }

        fn get_type(&self) -> Option<String> {
            self.content_type.clone()
        }

        fn read(&mut self) -> Option<VlcFrame> {
            let data = self.blocks.get(self.read_idx)?.clone();
            self.read_idx += 1;
            Some(VlcFrame::new(data))
        }

        fn can_seek(&self) -> bool {
            self.can_seek
        }

        fn get_size(&self) -> u64 {
            self.size
        }

        fn seek(&mut self, pos: u64) -> VlcResult<()> {
            if self.seek_fails {
                Err(VlcError::Generic("seek error".into()))
            } else {
                self.seek_offset = pos;
                Ok(())
            }
        }
    }

    #[derive(Debug)]
    struct MockManager {
        next_resource: Option<MockResource>,
        is_live_created: bool,
        saw_cookie_jar: bool,
    }

    impl HttpManager for MockManager {
        fn create_file(
            &mut self,
            _url: &str,
            _user_agent: Option<&str>,
            _referrer: Option<&str>,
        ) -> VlcResult<Box<dyn HttpResource>> {
            self.is_live_created = false;
            Ok(Box::new(self.next_resource.take().unwrap_or_default()))
        }

        fn create_live(
            &mut self,
            _url: &str,
            _user_agent: Option<&str>,
            _referrer: Option<&str>,
        ) -> VlcResult<Box<dyn HttpResource>> {
            self.is_live_created = true;
            Ok(Box::new(self.next_resource.take().unwrap_or_default()))
        }
    }

    struct MockFactory {
        resource: Option<MockResource>,
        cookie_jar_passed: Option<bool>,
    }

    impl HttpManagerFactory for MockFactory {
        type Manager = MockManager;

        fn create_manager(
            &mut self,
            cookie_jar: Option<&HttpCookieJar>,
        ) -> VlcResult<Self::Manager> {
            self.cookie_jar_passed = Some(cookie_jar.is_some());
            Ok(MockManager {
                next_resource: self.resource.take(),
                is_live_created: false,
                saw_cookie_jar: cookie_jar.is_some(),
            })
        }
    }

    #[derive(Default)]
    struct MockCredStore {
        initial_result: Option<CredentialLookupResult>,
        initial_user: Option<String>,
        initial_pass: Option<String>,
        prompt_user: Option<String>,
        prompt_pass: Option<String>,
        bearer_token: Option<String>,
        bearer_match_scope: Option<String>,
        stored_count: usize,
        prompts_seen: Vec<(String, String)>,
        bearer_queries: Vec<(Option<String>, Vec<String>)>,
    }

    impl HttpCredentialStore for MockCredStore {
        fn get(
            &mut self,
            cred: &mut HttpCredential,
            dialog_title: Option<&str>,
            dialog_prompt: Option<&str>,
        ) -> CredentialLookupResult {
            if let (Some(title), Some(prompt)) = (dialog_title, dialog_prompt) {
                self.prompts_seen.push((title.to_string(), prompt.to_string()));
                if let (Some(u), Some(p)) = (&self.prompt_user, &self.prompt_pass) {
                    cred.username = Some(u.clone());
                    cred.password = Some(p.clone());
                    return CredentialLookupResult::Found;
                }
                return CredentialLookupResult::NotFound;
            }
            match self.initial_result.unwrap_or(CredentialLookupResult::NotFound) {
                CredentialLookupResult::Found => {
                    cred.username = self.initial_user.clone();
                    cred.password = self.initial_pass.clone();
                    CredentialLookupResult::Found
                }
                other => other,
            }
        }

        fn get_bearer(&mut self, cred: &mut HttpCredential) -> CredentialLookupResult {
            self.bearer_queries
                .push((cred.realm.clone(), cred.scopes.clone()));
            if let Some(ref req_scope) = self.bearer_match_scope {
                if !cred.scopes.iter().any(|s| s == req_scope) {
                    return CredentialLookupResult::NotFound;
                }
            }
            if let Some(ref tok) = self.bearer_token {
                cred.token = Some(tok.clone());
                CredentialLookupResult::Found
            } else {
                CredentialLookupResult::NotFound
            }
        }

        fn store(&mut self, _cred: &HttpCredential) {
            self.stored_count += 1;
        }
    }

    #[test]
    fn split_scopes_matches_strtok_space_behavior() {
        assert!(split_scopes(None).is_empty());
        assert!(split_scopes(Some("")).is_empty());
        assert!(split_scopes(Some("   ")).is_empty());
        assert_eq!(
            split_scopes(Some("  read   write:media  profile ")),
            vec!["read", "write:media", "profile"]
        );
    }

    #[test]
    fn file_and_live_control_queries_match_vlc_access() {
        let mut res = MockResource {
            can_seek: true,
            size: 12345,
            content_type: Some("application/octet-stream".into()),
            ..Default::default()
        };

        assert_eq!(
            file_control(&res, 1500, StreamQuery::CanSeek).unwrap(),
            StreamControlValue::Bool(true)
        );
        assert_eq!(
            file_control(&res, 1500, StreamQuery::CanFastSeek).unwrap(),
            StreamControlValue::Bool(false)
        );
        assert_eq!(
            file_control(&res, 1500, StreamQuery::CanPause).unwrap(),
            StreamControlValue::Bool(true)
        );
        assert_eq!(
            file_control(&res, 1500, StreamQuery::CanControlPace).unwrap(),
            StreamControlValue::Bool(true)
        );
        assert_eq!(
            file_control(&res, 1500, StreamQuery::CanDownload).unwrap(),
            StreamControlValue::Bool(true)
        );
        assert_eq!(
            file_control(&res, 1500, StreamQuery::GetSize).unwrap(),
            StreamControlValue::Size(12345)
        );
        assert_eq!(
            file_control(&res, 1500, StreamQuery::GetPtsDelay).unwrap(),
            StreamControlValue::PtsDelay(vlc_tick_from_ms(1500))
        );
        assert_eq!(
            file_control(&res, 1500, StreamQuery::GetContentType).unwrap(),
            StreamControlValue::ContentType(Some("application/octet-stream".into()))
        );
        assert_eq!(
            file_control(&res, 1500, StreamQuery::SetPauseState(true)).unwrap(),
            StreamControlValue::Ack
        );

        res.size = HTTP_SIZE_UNKNOWN;
        assert!(file_control(&res, 1500, StreamQuery::GetSize).is_err());

        assert_eq!(
            live_control(&res, 750, StreamQuery::CanSeek).unwrap(),
            StreamControlValue::Bool(false)
        );
        assert_eq!(
            live_control(&res, 750, StreamQuery::CanPause).unwrap(),
            StreamControlValue::Bool(false)
        );
        assert_eq!(
            live_control(&res, 750, StreamQuery::GetPtsDelay).unwrap(),
            StreamControlValue::PtsDelay(vlc_tick_from_ms(750))
        );
        assert!(live_control(&res, 750, StreamQuery::GetSize).is_err());
        assert!(live_control(&res, 750, StreamQuery::SetPauseState(false)).is_err());
    }

    #[test]
    fn open_basic_401_challenge_prompts_and_reads_file() {
        let mut cfg = HttpAccessConfig::new("https://example.org/movie.mkv");
        let mut factory = MockFactory {
            resource: Some(MockResource {
                statuses: vec![401, 200],
                basic_realm: Some("MediaLibrary".into()),
                ..Default::default()
            }),
            cookie_jar_passed: None,
        };
        let mut store = MockCredStore {
            prompt_user: Some("alice".into()),
            prompt_pass: Some("s3cr3t".into()),
            ..Default::default()
        };

        let outcome = open_http_access(&mut cfg, &mut factory, &mut store).unwrap();
        let mut access = match outcome {
            OpenOutcome::Opened(a) => a,
            OpenOutcome::Redirect { .. } => panic!("expected Opened"),
        };

        assert_eq!(access.mode(), AccessMode::File);
        assert_eq!(store.stored_count, 1);
        assert_eq!(store.prompts_seen.len(), 1);
        assert_eq!(store.prompts_seen[0].0, "HTTP authentication");
        assert!(store.prompts_seen[0].1.contains("MediaLibrary"));

        let mut eof = false;
        assert_eq!(access.read_block(&mut eof).unwrap().data, b"hello");
        assert!(!eof);
        assert_eq!(access.read_block(&mut eof).unwrap().data, b"world");
        assert!(!eof);
        assert!(access.read_block(&mut eof).is_none());
        assert!(eof);
        assert!(access.seek(1024).is_ok());
        access.close();
    }

    #[test]
    fn open_bearer_challenge_retries_once_and_falls_back_to_basic() {
        let mut cfg = HttpAccessConfig::new("https://api.example.org/stream");
        let mut factory = MockFactory {
            resource: Some(MockResource {
                statuses: vec![401, 401, 200],
                basic_realm: Some("FallbackRealm".into()),
                bearer_challenges: vec![
                    BearerChallenge {
                        realm: Some("auth0".into()),
                        scope: Some("openid".into()),
                    },
                    BearerChallenge {
                        realm: Some("auth1".into()),
                        scope: Some("media:read stream".into()),
                    },
                ],
                ..Default::default()
            }),
            cookie_jar_passed: None,
        };
        let mut store = MockCredStore {
            bearer_token: Some("tok-123".into()),
            bearer_match_scope: Some("media:read".into()),
            prompt_user: Some("bob".into()),
            prompt_pass: Some("pw".into()),
            ..Default::default()
        };

        let outcome = open_http_access(&mut cfg, &mut factory, &mut store).unwrap();
        assert!(matches!(outcome, OpenOutcome::Opened(_)));
        // Initial bearer query + 2 challenge iterations (not re-entered on second 401).
        assert_eq!(store.bearer_queries.len(), 3);
        assert_eq!(
            store.bearer_queries[2],
            (
                Some("auth1".into()),
                vec!["media:read".into(), "stream".into()]
            )
        );
        assert_eq!(store.prompts_seen.len(), 1);
    }

    #[test]
    fn open_handles_redirect_errors_interrupted_and_live_cookies() {
        // Redirect updates config.url and returns OpenOutcome::Redirect.
        let mut cfg = HttpAccessConfig::new("http://example.org/old");
        let mut factory = MockFactory {
            resource: Some(MockResource {
                statuses: vec![302],
                redirect: Some("https://example.org/new".into()),
                ..Default::default()
            }),
            cookie_jar_passed: None,
        };
        let mut store = MockCredStore::default();
        let outcome = open_http_access(&mut cfg, &mut factory, &mut store).unwrap();
        assert!(matches!(
            outcome,
            OpenOutcome::Redirect { ref location } if location == "https://example.org/new"
        ));
        assert_eq!(cfg.url, "https://example.org/new");
        assert_eq!(store.stored_count, 0);

        // Interrupted credential lookup fails immediately.
        let mut cfg_intr = HttpAccessConfig::new("https://example.org/priv");
        let mut factory_intr = MockFactory {
            resource: Some(MockResource::default()),
            cookie_jar_passed: None,
        };
        let mut store_intr = MockCredStore {
            initial_result: Some(CredentialLookupResult::Interrupted),
            ..Default::default()
        };
        assert_eq!(
            open_http_access(&mut cfg_intr, &mut factory_intr, &mut store_intr).unwrap_err(),
            HttpAccessError::Interrupted
        );

        // Status >= 300 without redirect yields HttpStatus error; negative status yields ConnectionFailure.
        let mut factory_404 = MockFactory {
            resource: Some(MockResource {
                statuses: vec![404],
                ..Default::default()
            }),
            cookie_jar_passed: None,
        };
        assert_eq!(
            open_http_access(&mut cfg_intr, &mut factory_404, &mut store).unwrap_err(),
            HttpAccessError::HttpStatus(404)
        );

        let mut factory_conn = MockFactory {
            resource: Some(MockResource {
                statuses: vec![-1],
                ..Default::default()
            }),
            cookie_jar_passed: None,
        };
        assert_eq!(
            open_http_access(&mut cfg_intr, &mut factory_conn, &mut store).unwrap_err(),
            HttpAccessError::ConnectionFailure
        );

        // Live mode & cookie forwarding suppression when forward_cookies = false.
        let mut cfg_live = HttpAccessConfig::new("https://example.org/live.ts");
        cfg_live.continuous = true;
        cfg_live.forward_cookies = false;
        cfg_live.cookie_jar = Some(HttpCookieJar {
            cookies: vec!["sid=1".into()],
        });
        let mut factory_live = MockFactory {
            resource: Some(MockResource::default()),
            cookie_jar_passed: None,
        };
        let live_access = match open_http_access(&mut cfg_live, &mut factory_live, &mut store).unwrap()
        {
            OpenOutcome::Opened(a) => a,
            OpenOutcome::Redirect { .. } => panic!("expected Opened"),
        };
        assert_eq!(factory_live.cookie_jar_passed, Some(false));
        assert_eq!(live_access.mode(), AccessMode::Live);
        let mgr = live_access.manager.as_ref().unwrap();
        assert!(mgr.is_live_created);
        assert!(!mgr.saw_cookie_jar);
        assert!(format!("{live_access:?}").contains("HttpAccess"));
    }
}
