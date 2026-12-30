//! Pure-Rust port of `videolan/vlc` `modules/lua/libs/httpd.c` (HTTPd Lua wrapper).
//!
//! Upstream provenance:
//! - Source file: `modules/lua/libs/httpd.c`
//! - Copyright (C) 2007-2008 the VideoLAN team
//! - Authors: Antoine Cellerier <dionoea at videolan dot org>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing)

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Lua module field name exported by `luaopen_httpd`.
pub const HTTPD_MODULE_NAME: &str = "httpd";

/// Metatable names registered by the VLC Lua HTTPd bindings.
pub const HTTPD_HOST_METATABLE: &str = "httpd_host";
pub const HTTPD_HANDLER_METATABLE: &str = "httpd_handler";
pub const HTTPD_FILE_METATABLE: &str = "httpd_file";
pub const HTTPD_REDIRECT_METATABLE: &str = "httpd_redirect";

/// Method names exposed on an `httpd_host` userdata table (`vlclua_httpd_reg`).
pub const VLCLUA_HTTPD_REG: &[&str] = &["handler", "file", "redirect"];

/// Default title used when no HTTP password has been configured (`no_password_title`).
pub const NO_PASSWORD_TITLE: &str = "VLC media player";

/// Default body HTML used when no HTTP password has been configured (`no_password_body`).
pub const NO_PASSWORD_BODY: &str = concat!(
    "<p>A password for the Web interface has not been set.</p>",
    "<p>Please either use the --http-password CLI option, or set a password in preferences.</p>",
    "<p>For the latter, the option can be found in the advanced view (&quot;all&quot;) under ",
    "Interface \u{2192} Main interfaces \u{2192} Lua \u{2192} Lua HTTP \u{2192} Password.</p>",
);

/// Format the XHTML 1.0 Strict page returned when no HTTP password is set (`no_password_fmt`).
pub fn format_no_password_html(title: &str, body: &str) -> String {
    format!(
        "<!DOCTYPE html PUBLIC \"-//W3C//DTD XHTML 1.0 Strict//EN\" \"http://www.w3.org/TR/xhtml1/DTD/xhtml1-strict.dtd\">\n\
        <html xmlns=\"http://www.w3.org/1999/xhtml\">\
        <head>\
        <meta http-equiv=\"Content-Type\" content=\"text/html;charset=utf-8\" />\
        <title>{title}</title>\
        </head>\
        <body>\
        {body}\
        <!-- VLC_PASSWORD_NOT_SET --></body></html>"
    )
}

/// Format the HTTP 500 response payload emitted by `vlclua_httpd_handler_callback` on error.
pub fn format_handler_error_response(err: &str) -> Vec<u8> {
    format!(
        "Status: 500\nContent-Length: {}\n\n{}",
        err.len(),
        err
    )
    .into_bytes()
}

/// Format the HTTP 403 response payload emitted by `vlclua_httpd_handler_callback`
/// when no password is configured.
pub fn format_handler_no_password_response(title: &str, body: &str) -> Vec<u8> {
    let html = format_no_password_html(title, body);
    format!(
        "Status: 403\nContent-Length: {}\nContent-Type: text/html\n\n{}",
        html.len(),
        html
    )
    .into_bytes()
}

/// Convert a Lua-side `VlcValue` payload into an owned byte buffer (`vlclua_todata`).
pub fn vlclua_todata(val: &VlcValue) -> VlcResult<Vec<u8>> {
    match val {
        VlcValue::String(s) => Ok(s.as_bytes().to_vec()),
        VlcValue::Int(i) => Ok(i.to_string().into_bytes()),
        VlcValue::Float(f) => Ok(f.to_string().into_bytes()),
        VlcValue::Bool(b) => Ok((if *b { "true" } else { "false" }).as_bytes().to_vec()),
        VlcValue::Void => Ok(Vec::new()),
        VlcValue::Coords { .. } => Err(VlcError::InvalidArg(
            "expected string-convertible value for httpd data".to_owned(),
        )),
    }
}

/// Copy raw bytes into an owned buffer, matching `vlclua_todata`'s `malloc` + `memcpy`.
pub fn vlclua_bytes_todata(bytes: &[u8]) -> Vec<u8> {
    bytes.to_vec()
}

/// Transport mode selected by `vlclua_httpd_tls_host_new` based on `"http-cert"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpdTransport {
    /// Plain HTTP host (`vlc_http_HostNew`).
    Http,
    /// TLS/HTTPS host (`vlc_https_HostNew`).
    Https,
}

#[derive(Debug, Default)]
struct HttpdHostRegistry {
    next_id: u64,
    active_handlers: HashMap<u64, String>,
    active_files: HashMap<u64, String>,
    redirects: HashMap<u64, (String, String)>,
    deleted: bool,
}

/// Handle representing a VLC HTTPd host instance (`httpd_host_t`).
#[derive(Debug, Clone)]
pub struct HttpdHost {
    transport: HttpdTransport,
    http_cert: Option<String>,
    registry: Arc<Mutex<HttpdHostRegistry>>,
}

impl HttpdHost {
    /// Return the transport mode (`Http` or `Https`).
    pub fn transport(&self) -> HttpdTransport {
        self.transport
    }

    /// Return the configured certificate path if TLS is enabled.
    pub fn http_cert(&self) -> Option<&str> {
        self.http_cert.as_deref()
    }

    /// Return whether `vlclua_httpd_host_delete` has already deleted this host.
    pub fn is_deleted(&self) -> bool {
        self.registry
            .lock()
            .map(|r| r.deleted)
            .unwrap_or(true)
    }

    /// Number of currently registered handlers on this host.
    pub fn handler_count(&self) -> usize {
        self.registry
            .lock()
            .map(|r| r.active_handlers.len())
            .unwrap_or(0)
    }

    /// Number of currently registered files on this host.
    pub fn file_count(&self) -> usize {
        self.registry
            .lock()
            .map(|r| r.active_files.len())
            .unwrap_or(0)
    }

    /// Number of currently registered redirects on this host.
    pub fn redirect_count(&self) -> usize {
        self.registry
            .lock()
            .map(|r| r.redirects.len())
            .unwrap_or(0)
    }

    /// Resolve a redirect destination for `url_src`, if registered.
    pub fn resolve_redirect(&self, url_src: &str) -> Option<String> {
        let reg = self.registry.lock().ok()?;
        reg.redirects
            .values()
            .find(|(_, src)| src == url_src)
            .map(|(dst, _)| dst.clone())
    }

    fn alloc_id(&self) -> VlcResult<u64> {
        let mut reg = self
            .registry
            .lock()
            .map_err(|_| VlcError::Generic("httpd host lock poisoned".to_owned()))?;
        if reg.deleted {
            return Err(VlcError::NoObj);
        }
        reg.next_id = reg.next_id.saturating_add(1);
        Ok(reg.next_id)
    }
}

/// Create a new HTTP or HTTPS host (`vlclua_httpd_tls_host_new`).
///
/// Mirrors `var_InheritString(p_this, "http-cert")`: if `http_cert` is `None`,
/// creates a plain HTTP host; if `Some(cert)`, validates non-empty cert and
/// creates an HTTPS host.
pub fn vlclua_httpd_tls_host_new(http_cert: Option<&str>) -> VlcResult<HttpdHost> {
    let (transport, cert_owned) = match http_cert {
        None => (HttpdTransport::Http, None),
        Some(cert) if cert.is_empty() => {
            return Err(VlcError::Generic("Failed to create HTTP host".to_owned()));
        }
        Some(cert) => (HttpdTransport::Https, Some(cert.to_owned())),
    };

    Ok(HttpdHost {
        transport,
        http_cert: cert_owned,
        registry: Arc::new(Mutex::new(HttpdHostRegistry::default())),
    })
}

/// Delete an HTTPd host (`vlclua_httpd_host_delete`).
pub fn vlclua_httpd_host_delete(host: &HttpdHost) -> VlcResult<()> {
    let mut reg = host
        .registry
        .lock()
        .map_err(|_| VlcError::Generic("httpd host lock poisoned".to_owned()))?;
    reg.deleted = true;
    reg.active_handlers.clear();
    reg.active_files.clear();
    reg.redirects.clear();
    Ok(())
}

/// Request parameters passed into a Lua HTTPd handler callback (`vlclua_httpd_handler_callback`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HttpdHandlerRequest<'a> {
    pub url: &'a str,
    pub request: &'a [u8],
    pub msg_type: i32,
    pub input: &'a [u8],
    pub remote_addr: &'a str,
    pub remote_host: &'a str,
}

/// Callback type for `httpd_handler_lua_t`.
pub type HttpdHandlerCallback =
    Box<dyn FnMut(&mut VlcValue, &HttpdHandlerRequest<'_>) -> Result<Vec<u8>, String> + Send>;

/// Lua HTTPd dynamic request handler (`httpd_handler_lua_t`).
pub struct HttpdHandlerLua {
    id: u64,
    host_registry: Arc<Mutex<HttpdHostRegistry>>,
    url: String,
    user: Option<String>,
    password: bool,
    data: VlcValue,
    callback: HttpdHandlerCallback,
}

impl HttpdHandlerLua {
    /// Registered URL pattern.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Optional HTTP Basic Auth username.
    pub fn user(&self) -> Option<&str> {
        self.user.as_deref()
    }

    /// Whether a non-empty password was configured (`psz_password && *psz_password`).
    pub fn has_password(&self) -> bool {
        self.password
    }

    /// Access the opaque user callback data.
    pub fn data(&self) -> &VlcValue {
        &self.data
    }
}

/// Register a dynamic HTTPd handler (`vlclua_httpd_handler_new`).
pub fn vlclua_httpd_handler_new(
    host: &HttpdHost,
    url: &str,
    user: Option<&str>,
    password: Option<&str>,
    callback: HttpdHandlerCallback,
    data: VlcValue,
) -> VlcResult<HttpdHandlerLua> {
    if url.is_empty() {
        return Err(VlcError::InvalidArg("handler url must not be empty".to_owned()));
    }
    let id = host.alloc_id()?;
    {
        let mut reg = host
            .registry
            .lock()
            .map_err(|_| VlcError::Generic("httpd host lock poisoned".to_owned()))?;
        reg.active_handlers.insert(id, url.to_owned());
    }

    Ok(HttpdHandlerLua {
        id,
        host_registry: Arc::clone(&host.registry),
        url: url.to_owned(),
        user: user.map(str::to_owned),
        password: password.is_some_and(|p| !p.is_empty()),
        data,
        callback,
    })
}

/// Execute the Lua HTTPd handler callback (`vlclua_httpd_handler_callback`).
///
/// Mirrors C behavior:
/// - Invokes `callback(data, req)`.
/// - On callback error, returns `Err((VlcError::Generic(err), status_500_payload))`.
/// - On success, if `!self.password`, discards the callback output and returns
///   the 403 no-password HTML response.
/// - Otherwise returns the callback's output bytes.
pub fn vlclua_httpd_handler_callback(
    handler: &mut HttpdHandlerLua,
    req: &HttpdHandlerRequest<'_>,
) -> Result<Vec<u8>, (VlcError, Vec<u8>)> {
    match (handler.callback)(&mut handler.data, req) {
        Err(err) => {
            let payload = format_handler_error_response(&err);
            Err((VlcError::Generic(err), payload))
        }
        Ok(out_data) => {
            if !handler.password {
                Ok(format_handler_no_password_response(
                    NO_PASSWORD_TITLE,
                    NO_PASSWORD_BODY,
                ))
            } else {
                Ok(vlclua_bytes_todata(&out_data))
            }
        }
    }
}

/// Unregister and free a Lua HTTPd handler (`vlclua_httpd_handler_delete`), returning its data.
pub fn vlclua_httpd_handler_delete(handler: HttpdHandlerLua) -> VlcValue {
    if let Ok(mut reg) = handler.host_registry.lock() {
        reg.active_handlers.remove(&handler.id);
    }
    handler.data
}

/// Callback type for `httpd_file_sys_t`.
pub type HttpdFileCallback =
    Box<dyn FnMut(&mut VlcValue, &[u8]) -> Result<Vec<u8>, String> + Send>;

/// Lua HTTPd file handler (`struct httpd_file_sys_t`).
pub struct HttpdFileSys {
    id: u64,
    host_registry: Arc<Mutex<HttpdHostRegistry>>,
    url: String,
    mime: Option<String>,
    user: Option<String>,
    password: bool,
    data: VlcValue,
    callback: HttpdFileCallback,
}

impl HttpdFileSys {
    /// Registered file URL.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Optional MIME type.
    pub fn mime(&self) -> Option<&str> {
        self.mime.as_deref()
    }

    /// Optional HTTP Basic Auth username.
    pub fn user(&self) -> Option<&str> {
        self.user.as_deref()
    }

    /// Whether a non-empty password was configured (`psz_password && *psz_password`).
    pub fn has_password(&self) -> bool {
        self.password
    }

    /// Access the opaque user callback data.
    pub fn data(&self) -> &VlcValue {
        &self.data
    }
}

/// Register a Lua-backed HTTPd file (`vlclua_httpd_file_new`).
pub fn vlclua_httpd_file_new(
    host: &HttpdHost,
    url: &str,
    mime: Option<&str>,
    user: Option<&str>,
    password: Option<&str>,
    callback: HttpdFileCallback,
    data: VlcValue,
) -> VlcResult<HttpdFileSys> {
    if url.is_empty() {
        return Err(VlcError::InvalidArg("file url must not be empty".to_owned()));
    }
    let id = host.alloc_id()?;
    {
        let mut reg = host
            .registry
            .lock()
            .map_err(|_| VlcError::Generic("httpd host lock poisoned".to_owned()))?;
        reg.active_files.insert(id, url.to_owned());
    }

    Ok(HttpdFileSys {
        id,
        host_registry: Arc::clone(&host.registry),
        url: url.to_owned(),
        mime: mime.map(str::to_owned),
        user: user.map(str::to_owned),
        password: password.is_some_and(|p| !p.is_empty()),
        data,
        callback,
    })
}

/// Execute the Lua HTTPd file callback (`vlclua_httpd_file_callback`).
///
/// Mirrors C behavior:
/// - On callback error, returns `Err(VlcError::Generic(err))` with no payload.
/// - On success, if `!self.password`, discards the callback output and returns
///   the raw `format_no_password_html` page bytes (without extra HTTP status headers,
///   matching `vlclua_httpd_file_callback`).
pub fn vlclua_httpd_file_callback(
    file: &mut HttpdFileSys,
    request: &[u8],
) -> VlcResult<Vec<u8>> {
    match (file.callback)(&mut file.data, request) {
        Err(err) => Err(VlcError::Generic(err)),
        Ok(out_data) => {
            if !file.password {
                Ok(format_no_password_html(NO_PASSWORD_TITLE, NO_PASSWORD_BODY).into_bytes())
            } else {
                Ok(vlclua_bytes_todata(&out_data))
            }
        }
    }
}

/// Unregister and free a Lua HTTPd file (`vlclua_httpd_file_delete`), returning its data.
pub fn vlclua_httpd_file_delete(file: HttpdFileSys) -> VlcValue {
    if let Ok(mut reg) = file.host_registry.lock() {
        reg.active_files.remove(&file.id);
    }
    file.data
}

/// Lua HTTPd redirect handle (`httpd_redirect_t`).
#[derive(Debug)]
pub struct HttpdRedirect {
    id: u64,
    host_registry: Arc<Mutex<HttpdHostRegistry>>,
    url_dst: String,
    url_src: String,
}

impl HttpdRedirect {
    /// Destination URL of the redirect.
    pub fn url_dst(&self) -> &str {
        &self.url_dst
    }

    /// Source URL matched by the redirect.
    pub fn url_src(&self) -> &str {
        &self.url_src
    }
}

/// Register an HTTPd redirect (`vlclua_httpd_redirect_new`).
pub fn vlclua_httpd_redirect_new(
    host: &HttpdHost,
    url_dst: &str,
    url_src: &str,
) -> VlcResult<HttpdRedirect> {
    if url_dst.is_empty() || url_src.is_empty() {
        return Err(VlcError::InvalidArg(
            "redirect destination and source urls must not be empty".to_owned(),
        ));
    }
    let id = host.alloc_id()?;
    {
        let mut reg = host
            .registry
            .lock()
            .map_err(|_| VlcError::Generic("httpd host lock poisoned".to_owned()))?;
        reg.redirects
            .insert(id, (url_dst.to_owned(), url_src.to_owned()));
    }

    Ok(HttpdRedirect {
        id,
        host_registry: Arc::clone(&host.registry),
        url_dst: url_dst.to_owned(),
        url_src: url_src.to_owned(),
    })
}

/// Unregister and delete an HTTPd redirect (`vlclua_httpd_redirect_delete`).
pub fn vlclua_httpd_redirect_delete(redirect: HttpdRedirect) {
    if let Ok(mut reg) = redirect.host_registry.lock() {
        reg.redirects.remove(&redirect.id);
    }
}

/// Descriptor returned by `luaopen_httpd` representing the `"httpd"` module binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LuaHttpdModule {
    pub field_name: &'static str,
    pub host_metatable: &'static str,
    pub handler_metatable: &'static str,
    pub file_metatable: &'static str,
    pub redirect_metatable: &'static str,
    pub methods: &'static [&'static str],
}

impl LuaHttpdModule {
    /// Instantiate a host via the bound `httpd` constructor (`vlclua_httpd_tls_host_new`).
    pub fn open_host(&self, http_cert: Option<&str>) -> VlcResult<HttpdHost> {
        vlclua_httpd_tls_host_new(http_cert)
    }
}

/// Register the `"httpd"` library constructor (`luaopen_httpd`).
pub fn luaopen_httpd() -> LuaHttpdModule {
    LuaHttpdModule {
        field_name: HTTPD_MODULE_NAME,
        host_metatable: HTTPD_HOST_METATABLE,
        handler_metatable: HTTPD_HANDLER_METATABLE,
        file_metatable: HTTPD_FILE_METATABLE,
        redirect_metatable: HTTPD_REDIRECT_METATABLE,
        methods: VLCLUA_HTTPD_REG,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_tls_selection_and_module_registration() {
        let module = luaopen_httpd();
        assert_eq!(module.field_name, "httpd");
        assert_eq!(module.methods, &["handler", "file", "redirect"]);

        let plain = module.open_host(None).expect("plain http host");
        assert_eq!(plain.transport(), HttpdTransport::Http);
        assert_eq!(plain.http_cert(), None);
        assert!(!plain.is_deleted());

        let tls = module
            .open_host(Some("/etc/vlc/cert.pem"))
            .expect("tls https host");
        assert_eq!(tls.transport(), HttpdTransport::Https);
        assert_eq!(tls.http_cert(), Some("/etc/vlc/cert.pem"));

        assert!(module.open_host(Some("")).is_err());

        vlclua_httpd_host_delete(&plain).expect("delete host");
        assert!(plain.is_deleted());
    }

    #[test]
    fn handler_password_gate_and_error_formatting() {
        let host = vlclua_httpd_tls_host_new(None).expect("host");

        let mut no_pw = vlclua_httpd_handler_new(
            &host,
            "/requests/status.xml",
            None,
            Some(""),
            Box::new(|_data, _req| Ok(b"secret".to_vec())),
            VlcValue::Int(42),
        )
        .expect("handler without password");
        assert!(!no_pw.has_password());
        assert_eq!(host.handler_count(), 1);

        let req = HttpdHandlerRequest {
            url: "/requests/status.xml",
            request: b"GET",
            msg_type: 1,
            input: b"",
            remote_addr: "127.0.0.1",
            remote_host: "localhost",
        };
        let resp = vlclua_httpd_handler_callback(&mut no_pw, &req).expect("403 body");
        let resp_str = String::from_utf8(resp).expect("utf8");
        assert!(resp_str.starts_with("Status: 403\n"));
        assert!(resp_str.contains("Content-Type: text/html\n\n"));
        assert!(resp_str.contains("<!-- VLC_PASSWORD_NOT_SET -->"));

        let mut with_pw = vlclua_httpd_handler_new(
            &host,
            "/requests/playlist.xml",
            Some("admin"),
            Some("hunter2"),
            Box::new(|data, req| {
                if req.input == b"fail" {
                    return Err("boom".to_owned());
                }
                *data = VlcValue::String("updated".to_owned());
                Ok(format!("ok:{}", req.url).into_bytes())
            }),
            VlcValue::Void,
        )
        .expect("handler with password");
        assert!(with_pw.has_password());
        assert_eq!(host.handler_count(), 2);

        let ok_resp = vlclua_httpd_handler_callback(&mut with_pw, &req).expect("ok");
        assert_eq!(ok_resp, b"ok:/requests/status.xml");
        assert_eq!(with_pw.data(), &VlcValue::String("updated".to_owned()));

        let err_req = HttpdHandlerRequest {
            input: b"fail",
            ..req
        };
        let (err, err_payload) = vlclua_httpd_handler_callback(&mut with_pw, &err_req)
            .expect_err("expected 500 error");
        assert_eq!(err, VlcError::Generic("boom".to_owned()));
        assert_eq!(err_payload, b"Status: 500\nContent-Length: 4\n\nboom");

        let recovered = vlclua_httpd_handler_delete(no_pw);
        assert_eq!(recovered, VlcValue::Int(42));
        assert_eq!(host.handler_count(), 1);
        vlclua_httpd_handler_delete(with_pw);
        assert_eq!(host.handler_count(), 0);
    }

    #[test]
    fn file_and_redirect_lifecycle_and_todata() {
        let host = vlclua_httpd_tls_host_new(None).expect("host");

        let mut file_no_pw = vlclua_httpd_file_new(
            &host,
            "/index.html",
            Some("text/html"),
            None,
            None,
            Box::new(|_data, _req| Ok(b"<html>hi</html>".to_vec())),
            VlcValue::Bool(true),
        )
        .expect("file");
        assert_eq!(file_no_pw.mime(), Some("text/html"));
        assert_eq!(host.file_count(), 1);

        let no_pw_bytes = vlclua_httpd_file_callback(&mut file_no_pw, b"").expect("no-pw html");
        let no_pw_text = String::from_utf8(no_pw_bytes).expect("utf8");
        assert!(no_pw_text.starts_with("<!DOCTYPE html"));
        assert!(no_pw_text.contains("<!-- VLC_PASSWORD_NOT_SET -->"));

        let mut file_pw = vlclua_httpd_file_new(
            &host,
            "/art",
            Some("image/png"),
            None,
            Some("pw"),
            Box::new(|_data, req| {
                if req == b"missing" {
                    Err("no art".to_owned())
                } else {
                    Ok(b"PNG".to_vec())
                }
            }),
            VlcValue::Void,
        )
        .expect("file with pw");
        assert_eq!(
            vlclua_httpd_file_callback(&mut file_pw, b"ok").expect("png"),
            b"PNG"
        );
        assert_eq!(
            vlclua_httpd_file_callback(&mut file_pw, b"missing"),
            Err(VlcError::Generic("no art".to_owned()))
        );

        let redir =
            vlclua_httpd_redirect_new(&host, "/index.html", "/").expect("redirect");
        assert_eq!(host.redirect_count(), 1);
        assert_eq!(host.resolve_redirect("/").as_deref(), Some("/index.html"));
        vlclua_httpd_redirect_delete(redir);
        assert_eq!(host.redirect_count(), 0);

        vlclua_httpd_file_delete(file_no_pw);
        vlclua_httpd_file_delete(file_pw);
        assert_eq!(host.file_count(), 0);

        assert_eq!(
            vlclua_todata(&VlcValue::String("abc".to_owned())).unwrap(),
            b"abc"
        );
        assert!(vlclua_todata(&VlcValue::Coords { x: 1, y: 2 }).is_err());
    }
}
