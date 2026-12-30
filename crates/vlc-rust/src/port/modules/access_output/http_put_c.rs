//! Pure-Rust port of `videolan/vlc` `modules/access_output/http-put.c`.
//!
//! Upstream provenance:
//! - File: `modules/access_output/http-put.c`
//! - Copyright (C) 2020 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GPL-2.0-or-later (when distributed as part of MediaStrike's VLC Rust port).
//!
//! Provides the `"http-put"` stream output access module (`"sout access"`),
//! opening an HTTP/HTTPS PUT target via an `HttpManager` / `HttpOutfile`
//! backend, writing `VlcFrame` byte payloads, reporting pacing/seeking
//! capabilities (`ACCESS_OUT_CONTROLS_PACE = true`, `ACCESS_OUT_CAN_SEEK = false`),
//! and finalizing the HTTP PUT transaction on close.

use std::collections::HashMap;

use crate::prelude::*;

/// Configuration prefix for HTTP PUT stream output options (`SOUT_CFG_PREFIX`).
pub const SOUT_CFG_PREFIX: &str = "sout-http-put-";

/// Option names parsed from the sout config chain (`sout_options`).
pub const SOUT_OPTIONS: &[&str] = &["user", "pwd"];

/// Upstream module descriptor metadata (`vlc_module_begin()`).
pub const MODULE_DESCRIPTION: &str = "HTTP PUT stream output";
pub const MODULE_SHORTNAME: &str = "HTTP PUT";
pub const MODULE_CAPABILITY: &str = "sout access";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_SOUT_ACO";
pub const MODULE_SHORTCUTS: &[&str] = &["http-put"];

/// Option descriptor for `sout-http-put-user`.
pub const CFG_USER_KEY: &str = "sout-http-put-user";
pub const CFG_USER_TEXT: &str = "Username";

/// Option descriptor for `sout-http-put-pwd`.
pub const CFG_PWD_KEY: &str = "sout-http-put-pwd";
pub const CFG_PWD_TEXT: &str = "Password";

/// Inherited VLC variable name for HTTP User-Agent.
pub const VAR_HTTP_USER_AGENT: &str = "http-user-agent";

/// Stream output access control queries (`enum access_out_query_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AccessOutQuery {
    /// `ACCESS_OUT_CONTROLS_PACE` (`bool *`, true for HTTP PUT).
    ControlsPace,
    /// `ACCESS_OUT_CAN_SEEK` (`bool *`, false for HTTP PUT).
    CanSeek,
    /// Any unsupported/unknown control query code.
    Unknown(i32),
}

/// Resolved configuration for opening an HTTP PUT stream output instance.
///
/// Mirrors `config_ChainParse(obj, SOUT_CFG_PREFIX, sout_options, access->p_cfg)`
/// combined with `var_InheritString(obj, "http-user-agent")` and
/// `var_GetString(obj, SOUT_CFG_PREFIX "user" | "pwd")`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct HttpPutConfig {
    /// Target URI (`access->psz_path`), expected to use `http://` or `https://`.
    pub path: String,
    /// Inherited `"http-user-agent"` string, if configured.
    pub user_agent: Option<String>,
    /// HTTP Basic/Digest username (`sout-http-put-user`).
    ///
    /// Note: upstream `http-put.c` observes that empty strings are distinct
    /// from `NULL`; `Option<String>` preserves `None` vs `Some("")`.
    pub user: Option<String>,
    /// HTTP Basic/Digest password (`sout-http-put-pwd`).
    pub pwd: Option<String>,
}

impl HttpPutConfig {
    /// Creates a new configuration targeting `path`.
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            user_agent: None,
            user: None,
            pwd: None,
        }
    }

    /// Parses a `config_ChainParse`-style map of options using [`SOUT_CFG_PREFIX`]
    /// and [`SOUT_OPTIONS`], plus optional inherited variables.
    ///
    /// Options in `chain_cfg` may be given either unprefixed (`"user"`, `"pwd"`)
    /// as in VLC's `config_chain_t` or already prefixed (`"sout-http-put-user"`).
    /// Explicit values in `chain_cfg` override `inherited_vars`.
    pub fn from_chain(
        path: impl Into<String>,
        chain_cfg: &HashMap<String, String>,
        inherited_vars: &HashMap<String, String>,
    ) -> Self {
        let user_agent = inherited_vars.get(VAR_HTTP_USER_AGENT).cloned();

        let mut parsed_opts: HashMap<&str, String> = HashMap::new();
        for &opt in SOUT_OPTIONS {
            let prefixed = format!("{SOUT_CFG_PREFIX}{opt}");
            if let Some(val) = inherited_vars.get(&prefixed) {
                parsed_opts.insert(opt, val.clone());
            }
            if let Some(val) = chain_cfg.get(opt) {
                parsed_opts.insert(opt, val.clone());
            } else if let Some(val) = chain_cfg.get(&prefixed) {
                parsed_opts.insert(opt, val.clone());
            }
        }

        Self {
            path: path.into(),
            user_agent,
            user: parsed_opts.remove("user"),
            pwd: parsed_opts.remove("pwd"),
        }
    }
}

/// Validates an HTTP PUT destination URL according to `vlc_http_outfile_create`
/// rules: must have an `http` or `https` scheme (case-insensitive) and a
/// non-empty host authority.
pub fn validate_http_put_url(url: &str) -> VlcResult<bool> {
    let trimmed = url.trim();
    let Some((scheme, rest)) = trimmed.split_once("://") else {
        return Err(VlcError::InvalidArg(format!(
            "missing URL scheme in HTTP PUT target: {url}"
        )));
    };

    let secure = if scheme.eq_ignore_ascii_case("https") {
        true
    } else if scheme.eq_ignore_ascii_case("http") {
        false
    } else {
        return Err(VlcError::Unsupported(format!(
            "unsupported HTTP PUT URL scheme: {scheme}"
        )));
    };

    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_part = authority
        .rsplit_once('@')
        .map(|(_, h)| h)
        .unwrap_or(authority);
    if host_part.is_empty() {
        return Err(VlcError::InvalidArg(format!(
            "missing host in HTTP PUT URL: {url}"
        )));
    }

    Ok(secure)
}

/// Trait representing an open HTTP PUT output resource (`struct vlc_http_outfile`).
pub trait HttpOutfile {
    /// Writes a media frame/block to the HTTP PUT stream (`vlc_http_outfile_write`).
    /// Returns the number of bytes written.
    fn write_block(&mut self, block: &VlcFrame) -> VlcResult<usize>;

    /// Flushes and closes the HTTP PUT stream, checking the server's HTTP
    /// response status (`vlc_http_outfile_close`).
    fn close(&mut self) -> VlcResult<()>;
}

/// Trait representing an HTTP connection manager (`struct vlc_http_mgr`).
pub trait HttpManager {
    /// Opens/creates a writable HTTP PUT resource (`vlc_http_outfile_create`).
    fn create_outfile(
        &mut self,
        url: &str,
        user_agent: Option<&str>,
        user: Option<&str>,
        pwd: Option<&str>,
    ) -> VlcResult<Box<dyn HttpOutfile>>;
}

/// Recorded metadata and payload for an in-memory HTTP PUT upload, useful for
/// deterministic testing and offline verification.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RecordedHttpPut {
    pub url: String,
    pub secure: bool,
    pub user_agent: Option<String>,
    pub user: Option<String>,
    pub pwd: Option<String>,
    pub body: Vec<u8>,
    pub closed: bool,
}

/// In-memory `HttpOutfile` implementation for deterministic testing and dry-run
/// pipelines without network sockets.
#[derive(Debug)]
pub struct MemoryHttpOutfile {
    record: RecordedHttpPut,
    fail_on_write: bool,
    fail_on_close: bool,
}

impl MemoryHttpOutfile {
    /// Returns a snapshot of the recorded HTTP PUT state.
    pub fn record(&self) -> &RecordedHttpPut {
        &self.record
    }
}

impl HttpOutfile for MemoryHttpOutfile {
    fn write_block(&mut self, block: &VlcFrame) -> VlcResult<usize> {
        if self.record.closed {
            return Err(VlcError::Io("HTTP outfile already closed".to_owned()));
        }
        if self.fail_on_write {
            return Err(VlcError::Io("simulated HTTP PUT write error".to_owned()));
        }
        self.record.body.extend_from_slice(&block.data);
        Ok(block.data.len())
    }

    fn close(&mut self) -> VlcResult<()> {
        if self.record.closed {
            return Ok(());
        }
        self.record.closed = true;
        if self.fail_on_close {
            return Err(VlcError::Io("server error while writing file".to_owned()));
        }
        Ok(())
    }
}

/// In-memory `HttpManager` implementation that validates URLs and creates
/// [`MemoryHttpOutfile`] instances.
#[derive(Debug, Default)]
pub struct MemoryHttpManager {
    /// Simulated failure on `create_outfile` (mirrors `sys->file == NULL`).
    pub fail_on_create: bool,
    /// Simulated failure on `write_block`.
    pub fail_on_write: bool,
    /// Simulated failure on `close` (mirrors server returning non-2xx).
    pub fail_on_close: bool,
    /// Last opened request parameters for inspection.
    pub last_request: Option<RecordedHttpPut>,
}

impl HttpManager for MemoryHttpManager {
    fn create_outfile(
        &mut self,
        url: &str,
        user_agent: Option<&str>,
        user: Option<&str>,
        pwd: Option<&str>,
    ) -> VlcResult<Box<dyn HttpOutfile>> {
        if self.fail_on_create {
            return Err(VlcError::Generic(format!(
                "cannot create HTTP resource {url}"
            )));
        }
        let secure = validate_http_put_url(url)?;
        let record = RecordedHttpPut {
            url: url.to_owned(),
            secure,
            user_agent: user_agent.map(str::to_owned),
            user: user.map(str::to_owned),
            pwd: pwd.map(str::to_owned),
            body: Vec::new(),
            closed: false,
        };
        self.last_request = Some(record.clone());
        Ok(Box::new(MemoryHttpOutfile {
            record,
            fail_on_write: self.fail_on_write,
            fail_on_close: self.fail_on_close,
        }))
    }
}

/// Stream output HTTP PUT access instance (`struct sout_http_put`).
///
/// Holds the HTTP connection manager (`manager`) and active output file
/// (`file`) opened by [`SoutHttpPut::open`].
pub struct SoutHttpPut<M: HttpManager> {
    manager: M,
    file: Option<Box<dyn HttpOutfile>>,
    path: String,
    closed: bool,
}

impl<M: HttpManager> SoutHttpPut<M> {
    /// Opens an HTTP PUT stream output (`Open(vlc_object_t *obj)`).
    ///
    /// Creates the HTTP outfile resource using `config` and `manager`.
    /// On failure, returns `VlcError::Generic("cannot create HTTP resource ...")`
    /// (matching upstream `VLC_EGENERIC`) and drops the manager.
    pub fn open(mut manager: M, config: &HttpPutConfig) -> VlcResult<Self> {
        let file = manager
            .create_outfile(
                &config.path,
                config.user_agent.as_deref(),
                config.user.as_deref(),
                config.pwd.as_deref(),
            )
            .map_err(|err| {
                VlcError::Generic(format!(
                    "cannot create HTTP resource {}: {err}",
                    config.path
                ))
            })?;

        Ok(Self {
            manager,
            file: Some(file),
            path: config.path.clone(),
            closed: false,
        })
    }

    /// Writes a single block/frame (`Write(sout_access_out_t *, block_t *)`).
    pub fn write(&mut self, block: &VlcFrame) -> VlcResult<usize> {
        let file = self
            .file
            .as_mut()
            .ok_or_else(|| VlcError::Generic("HTTP PUT outfile is closed".to_owned()))?;
        file.write_block(block)
    }

    /// Writes a chain of blocks/frames sequentially, returning total bytes written.
    pub fn write_chain(&mut self, blocks: &[VlcFrame]) -> VlcResult<usize> {
        let mut total = 0usize;
        for block in blocks {
            total += self.write(block)?;
        }
        Ok(total)
    }

    /// Handles stream output access control queries (`Control(...)`).
    ///
    /// - `AccessOutQuery::ControlsPace` -> `Ok(true)`
    /// - `AccessOutQuery::CanSeek` -> `Ok(false)`
    /// - `AccessOutQuery::Unknown(_)` -> `Err(VlcError::Unsupported(...))` (`VLC_EGENERIC`)
    pub fn control(&self, query: AccessOutQuery) -> VlcResult<bool> {
        match query {
            AccessOutQuery::ControlsPace => Ok(true),
            AccessOutQuery::CanSeek => Ok(false),
            AccessOutQuery::Unknown(code) => Err(VlcError::Unsupported(format!(
                "unsupported sout access control query: {code}"
            ))),
        }
    }

    /// Returns the target path/URL associated with this HTTP PUT stream output.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Returns a reference to the underlying HTTP manager.
    pub fn manager(&self) -> &M {
        &self.manager
    }

    /// Closes the HTTP outfile and tears down the HTTP manager (`Close(vlc_object_t *)`).
    ///
    /// Mirrors upstream behavior: attempts to close the outfile first, reporting
    /// `"server error while writing file"` on failure, and always consumes/drops
    /// the manager afterward.
    pub fn close(mut self) -> VlcResult<()> {
        self.close_inner()
    }

    fn close_inner(&mut self) -> VlcResult<()> {
        if self.closed {
            return Ok(());
        }
        self.closed = true;
        if let Some(mut file) = self.file.take() {
            file.close()
                .map_err(|err| VlcError::Io(format!("server error while writing file: {err}")))?;
        }
        Ok(())
    }
}

impl<M: HttpManager> Drop for SoutHttpPut<M> {
    fn drop(&mut self) {
        let _ = self.close_inner();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_chain_parses_prefixed_and_unprefixed_options() {
        let mut chain = HashMap::new();
        chain.insert("user".to_owned(), "alice".to_owned());
        chain.insert("sout-http-put-pwd".to_owned(), String::new());

        let mut vars = HashMap::new();
        vars.insert(VAR_HTTP_USER_AGENT.to_owned(), "MediaStrike/1.0".to_owned());
        vars.insert(CFG_USER_KEY.to_owned(), "fallback_user".to_owned());

        let cfg = HttpPutConfig::from_chain("https://example.com/upload.ts", &chain, &vars);
        assert_eq!(cfg.path, "https://example.com/upload.ts");
        assert_eq!(cfg.user_agent.as_deref(), Some("MediaStrike/1.0"));
        assert_eq!(cfg.user.as_deref(), Some("alice"));
        // Empty string is preserved as Some("") rather than None.
        assert_eq!(cfg.pwd.as_deref(), Some(""));
    }

    #[test]
    fn control_reports_pace_and_seek_capabilities() {
        let mgr = MemoryHttpManager::default();
        let cfg = HttpPutConfig::new("http://localhost:8080/live.ts");
        let sout = SoutHttpPut::open(mgr, &cfg).expect("open should succeed");

        assert_eq!(sout.control(AccessOutQuery::ControlsPace), Ok(true));
        assert_eq!(sout.control(AccessOutQuery::CanSeek), Ok(false));
        assert!(matches!(
            sout.control(AccessOutQuery::Unknown(99)),
            Err(VlcError::Unsupported(_))
        ));

        sout.close().expect("close should succeed");
    }

    #[test]
    fn open_write_and_close_round_trip_and_error_paths() {
        let mgr = MemoryHttpManager::default();
        let mut cfg = HttpPutConfig::new("https://stream.example.org/out.mp4");
        cfg.user_agent = Some("VLC/4.0".to_owned());
        cfg.user = Some("publisher".to_owned());
        cfg.pwd = Some("secret".to_owned());

        let mut sout = SoutHttpPut::open(mgr, &cfg).expect("open should succeed");
        let req = sout
            .manager()
            .last_request
            .as_ref()
            .expect("request should be recorded");
        assert!(req.secure);
        assert_eq!(req.user_agent.as_deref(), Some("VLC/4.0"));
        assert_eq!(req.user.as_deref(), Some("publisher"));
        assert_eq!(req.pwd.as_deref(), Some("secret"));

        let f1 = VlcFrame::new(b"hello ".to_vec());
        let f2 = VlcFrame::new(b"world".to_vec());
        assert_eq!(sout.write_chain(&[f1, f2]), Ok(11));
        sout.close().expect("close should succeed");

        // Verify close error propagation when server returns error.
        let fail_close_mgr = MemoryHttpManager {
            fail_on_close: true,
            ..Default::default()
        };
        let mut sout_err = SoutHttpPut::open(
            fail_close_mgr,
            &HttpPutConfig::new("http://example.com/a.bin"),
        )
        .expect("open succeeds");
        assert_eq!(sout_err.write(&VlcFrame::new(vec![1, 2, 3])), Ok(3));
        assert!(matches!(sout_err.close(), Err(VlcError::Io(_))));

        // Verify open error when URL scheme is invalid or backend fails.
        let bad_url_cfg = HttpPutConfig::new("ftp://example.com/out.bin");
        assert!(matches!(
            SoutHttpPut::open(MemoryHttpManager::default(), &bad_url_cfg),
            Err(VlcError::Generic(_))
        ));
    }
}
