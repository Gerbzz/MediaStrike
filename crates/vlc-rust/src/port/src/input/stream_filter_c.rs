//! Pure-Rust port of `videolan/vlc` `src/input/stream_filter.c` (~132 LOC).
//!
//! Upstream provenance:
//! - Original file: `src/input/stream_filter.c` (Copyright (C) 2008 Laurent Aimar)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements creation, automatic probing, explicit colon-delimited chaining,
//! and recursive teardown of VLC byte-stream filter nodes (`stream_t`).

use std::fmt;

use crate::prelude::*;

/// Maximum number of automatic stream filters stacked by [`stream_filter_auto_new`]
/// to prevent infinite recursion (`for (unsigned i = 0; i < 16; i++)`).
pub const MAX_AUTO_STREAM_FILTERS: usize = 16;

/// VLC module capability string requested when probing a stream filter.
pub const STREAM_FILTER_CAPABILITY: &str = "stream_filter";

/// VLC object type name passed to `vlc_stream_CustomNew`.
pub const STREAM_FILTER_TYPE_NAME: &str = "stream filter";

/// Separator used in explicit filter chain specifications (`strtok_r(chain, ":", &buf)`).
pub const STREAM_FILTER_CHAIN_DELIMITER: char = ':';

/// Byte-stream operation capabilities corresponding to `struct vlc_stream_operations::stream`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StreamOperations {
    /// Whether `ops->stream.read != NULL`.
    pub has_read: bool,
    /// Whether `ops->stream.block != NULL`.
    pub has_block: bool,
    /// Whether `ops->stream.seek != NULL`.
    pub has_seek: bool,
    /// Whether `ops->stream.readdir != NULL`.
    pub has_readdir: bool,
}

impl StreamOperations {
    /// Returns `true` if either byte-stream `read` or `block` callback is present.
    #[inline]
    pub const fn supports_byte_stream(self) -> bool {
        self.has_read || self.has_block
    }
}

/// Legacy stream callbacks when `stream_t::ops == NULL`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LegacyStreamCallbacks {
    /// Whether `pf_read != NULL`.
    pub has_pf_read: bool,
    /// Whether `pf_block != NULL`.
    pub has_pf_block: bool,
    /// Whether `pf_readdir != NULL`.
    pub has_pf_readdir: bool,
    /// Whether `pf_seek != NULL`.
    pub has_pf_seek: bool,
}

impl LegacyStreamCallbacks {
    /// Returns `true` if either legacy `pf_read` or `pf_block` callback is present.
    #[inline]
    pub const fn supports_byte_stream(self) -> bool {
        self.has_pf_read || self.has_pf_block
    }
}

/// Opaque handle representing a loaded `"stream_filter"` module (`module_t *`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamFilterModule {
    /// Module name (or auto-probed identifier).
    pub name: String,
    /// Capability string (typically [`STREAM_FILTER_CAPABILITY`]).
    pub capability: String,
    /// Whether strict name matching was requested (`module_need(..., true)`).
    pub strict: bool,
}

/// Private state of a stream filter node (`struct vlc_stream_filter_private`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamFilterPrivate {
    /// Loaded stream-filter module bound to this node.
    pub module: StreamFilterModule,
}

/// Severity level for diagnostic messages emitted during filter chaining.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamFilterLogLevel {
    Debug,
    Warning,
}

/// Diagnostic log entry emitted by [`stream_filter_auto_new`] or [`stream_filter_chain_new`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamFilterLog {
    pub level: StreamFilterLogLevel,
    pub message: String,
}

/// Pure-Rust representation of `stream_t` for byte-stream filter stacking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamNode {
    /// Object type name (e.g. `"stream filter"` or `"access"`).
    pub type_name: String,
    /// Full URL or MRL (`psz_url`).
    pub url: Option<String>,
    /// Local file path (`psz_filepath`), propagated only when `url` is present.
    pub filepath: Option<String>,
    /// Associated input item identifier (`p_input_item`).
    pub input_item_id: Option<u64>,
    /// Modern `ops` table (`stream_t::ops`), `None` if using legacy callbacks.
    pub ops: Option<StreamOperations>,
    /// Legacy callback flags (`pf_read` / `pf_block`) used when `ops` is `None`.
    pub legacy: LegacyStreamCallbacks,
    /// Private filter module state (`vlc_stream_Private(s)`), `Some` on filter nodes.
    pub filter_private: Option<StreamFilterPrivate>,
    /// Upstream source stream (`s->s`).
    pub upstream: Option<Box<StreamNode>>,
    /// Diagnostic messages recorded on this stream chain.
    pub logs: Vec<StreamFilterLog>,
}

impl StreamNode {
    /// Creates a new root/access stream node using `vlc_stream_operations`.
    pub fn new_with_ops(type_name: impl Into<String>, ops: StreamOperations) -> Self {
        Self {
            type_name: type_name.into(),
            url: None,
            filepath: None,
            input_item_id: None,
            ops: Some(ops),
            legacy: LegacyStreamCallbacks::default(),
            filter_private: None,
            upstream: None,
            logs: Vec::new(),
        }
    }

    /// Creates a new root/access stream node using legacy `pf_read`/`pf_block` callbacks.
    pub fn new_legacy(type_name: impl Into<String>, legacy: LegacyStreamCallbacks) -> Self {
        Self {
            type_name: type_name.into(),
            url: None,
            filepath: None,
            input_item_id: None,
            ops: None,
            legacy,
            filter_private: None,
            upstream: None,
            logs: Vec::new(),
        }
    }

    /// Builder helper to attach URL, optional local filepath, and input item id.
    pub fn with_location(
        mut self,
        url: Option<String>,
        filepath: Option<String>,
        input_item_id: Option<u64>,
    ) -> Self {
        self.url = url;
        self.filepath = filepath;
        self.input_item_id = input_item_id;
        self
    }

    /// Returns `true` if this stream is a byte stream eligible for stream filtering.
    ///
    /// Mirrors the upstream guard in `vlc_stream_FilterNew`:
    /// - When `ops` is present, either `ops.has_read` or `ops.has_block` must be `true`.
    /// - When `ops` is `None`, either `legacy.has_pf_read` or `legacy.has_pf_block` must be `true`.
    pub const fn is_byte_stream(&self) -> bool {
        match self.ops {
            Some(ops) => ops.supports_byte_stream(),
            None => self.legacy.supports_byte_stream(),
        }
    }

    /// Returns the chain depth (0 for a raw source stream, N for N stacked filters).
    pub fn filter_depth(&self) -> usize {
        let mut depth = 0usize;
        let mut cur = self;
        while let Some(ref up) = cur.upstream {
            if cur.filter_private.is_some() {
                depth += 1;
            }
            cur = up;
        }
        depth
    }

    /// Collects the ordered list of attached filter module names from downstream to upstream.
    pub fn filter_names_downstream_first(&self) -> Vec<&str> {
        let mut names = Vec::new();
        let mut cur = self;
        loop {
            if let Some(ref priv_data) = cur.filter_private {
                names.push(priv_data.module.name.as_str());
            }
            match cur.upstream {
                Some(ref up) => cur = up,
                None => break,
            }
        }
        names
    }
}

/// Trait abstracting VLC's `module_need` / `module_unneed` lifecycle for `"stream_filter"` modules.
pub trait StreamFilterProber {
    /// Probes and activates a `"stream_filter"` module for `candidate`.
    ///
    /// When `filter_name` is `None`, automatic probing is performed (first matching
    /// auto-filter module). When `filter_name` is `Some(name)`, strict matching is
    /// requested (`module_need(s, "stream_filter", psz_stream_filter, true)`).
    fn probe_and_attach(
        &mut self,
        candidate: &mut StreamNode,
        filter_name: Option<&str>,
    ) -> VlcResult<StreamFilterModule>;

    /// Deactivates a previously attached module (`module_unneed(s, priv->module)`).
    fn detach(&mut self, _node: &StreamNode, _module: &StreamFilterModule) {}
}

/// Error wrapper returned when [`vlc_stream_filter_new`] fails while preserving
/// ownership of the untouched `source` stream (matching C where `p_source` is
/// not deleted on failure).
#[derive(Debug)]
pub struct FilterAttachError {
    /// Original upstream stream returned unchanged to the caller.
    pub source: Box<StreamNode>,
    /// Reason why filter creation failed.
    pub error: VlcError,
}

impl fmt::Display for FilterAttachError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "stream filter attach failed: {}", self.error)
    }
}

impl std::error::Error for FilterAttachError {}

/// Parses a colon-separated stream filter chain string into non-empty filter names,
/// matching `strtok_r(chain, ":", &buf)` semantics in `stream_FilterChainNew`.
pub fn parse_filter_chain(chain: &str) -> impl Iterator<Item = &str> {
    chain
        .split(STREAM_FILTER_CHAIN_DELIMITER)
        .filter(|segment| !segment.is_empty())
}

/// Recursively tears down a stream filter node and its upstream chain (`StreamDelete`).
///
/// Mirrors:
/// ```c
/// static void StreamDelete(stream_t *s)
/// {
///     struct vlc_stream_filter_private *priv = vlc_stream_Private(s);
///     module_unneed(s, priv->module);
///     vlc_stream_Delete(s->s);
///     free(s->psz_filepath);
/// }
/// ```
pub fn stream_delete(mut stream: Box<StreamNode>, prober: &mut dyn StreamFilterProber) {
    if let Some(priv_data) = stream.filter_private.take() {
        prober.detach(&stream, &priv_data.module);
    }
    let upstream = stream.upstream.take();
    stream.filepath = None;
    stream.url = None;
    drop(stream);

    if let Some(up) = upstream {
        stream_delete(up, prober);
    }
}

/// Creates and attaches a single stream filter downstream of `source`
/// (`vlc_stream_FilterNew`).
///
/// # Behavior matching `src/input/stream_filter.c`
/// 1. Verifies that `source` is a byte stream (`read`/`block` or `pf_read`/`pf_block`).
/// 2. Allocates a new `"stream filter"` node inheriting `input_item_id`, `url`, and
///    (only if `url` is `Some`) `filepath`.
/// 3. Probes a `"stream_filter"` module via `prober.probe_and_attach`.
/// 4. On error, returns `Err(FilterAttachError { source, error })` with `source` intact.
pub fn vlc_stream_filter_new(
    source: Box<StreamNode>,
    stream_filter: Option<&str>,
    prober: &mut dyn StreamFilterProber,
) -> Result<Box<StreamNode>, FilterAttachError> {
    if !source.is_byte_stream() {
        return Err(FilterAttachError {
            source,
            error: VlcError::Unsupported(
                "stream filters can only filter byte streams".to_string(),
            ),
        });
    }

    let (inherited_url, inherited_filepath) = match &source.url {
        Some(url) => (Some(url.clone()), source.filepath.clone()),
        None => (None, None),
    };

    let mut filter_node = Box::new(StreamNode {
        type_name: STREAM_FILTER_TYPE_NAME.to_string(),
        url: inherited_url,
        filepath: inherited_filepath,
        input_item_id: source.input_item_id,
        ops: source.ops,
        legacy: source.legacy,
        filter_private: None,
        upstream: Some(source),
        logs: Vec::new(),
    });

    match prober.probe_and_attach(&mut filter_node, stream_filter) {
        Ok(module) => {
            filter_node.filter_private = Some(StreamFilterPrivate { module });
            Ok(filter_node)
        }
        Err(error) => {
            // Mirror `error:` cleanup: release filter_node fields and return untouched `source`.
            let original_source = filter_node
                .upstream
                .take()
                .expect("upstream was just assigned");
            filter_node.filepath = None;
            filter_node.url = None;
            drop(filter_node);
            Err(FilterAttachError {
                source: original_source,
                error,
            })
        }
    }
}

/// Automatically and repeatedly probes for applicable stream filters to stack
/// downstream of `source` (`stream_FilterAutoNew`).
///
/// Stops when no further filter probes successfully or after [`MAX_AUTO_STREAM_FILTERS`]
/// (16) filters have been attached to prevent infinite recursion.
/// If no filters matched, returns `source` unchanged.
pub fn stream_filter_auto_new(
    mut source: Box<StreamNode>,
    prober: &mut dyn StreamFilterProber,
) -> Box<StreamNode> {
    for _ in 0..MAX_AUTO_STREAM_FILTERS {
        match vlc_stream_filter_new(source, None, prober) {
            Ok(mut filter) => {
                let upstream_label = filter
                    .upstream
                    .as_deref()
                    .and_then(|u| u.url.as_deref())
                    .unwrap_or("<stream>");
                let msg = format!("stream filter added to {upstream_label}");
                filter.logs.push(StreamFilterLog {
                    level: StreamFilterLogLevel::Debug,
                    message: msg,
                });
                source = filter;
            }
            Err(attach_err) => {
                source = attach_err.source;
                break;
            }
        }
    }
    source
}

/// Builds an explicit colon-separated chain of stream filters downstream of `source`
/// (`stream_FilterChainNew`).
///
/// Each non-empty filter name in `chain` is probed in order (upstream first).
/// Filters that fail to insert emit a warning log onto the current stream node and
/// are skipped without aborting the remaining chain.
pub fn stream_filter_chain_new(
    mut source: Box<StreamNode>,
    chain: &str,
    prober: &mut dyn StreamFilterProber,
) -> Box<StreamNode> {
    for name in parse_filter_chain(chain) {
        match vlc_stream_filter_new(source, Some(name), prober) {
            Ok(filter) => {
                source = filter;
            }
            Err(attach_err) => {
                source = attach_err.source;
                source.logs.push(StreamFilterLog {
                    level: StreamFilterLogLevel::Warning,
                    message: format!("cannot insert stream filter {name}"),
                });
            }
        }
    }
    source
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockProber {
        auto_queue: Vec<String>,
        supported_named: Vec<String>,
        detached: Vec<String>,
    }

    impl MockProber {
        fn new(auto_queue: Vec<&str>, supported_named: Vec<&str>) -> Self {
            Self {
                auto_queue: auto_queue.into_iter().map(String::from).collect(),
                supported_named: supported_named.into_iter().map(String::from).collect(),
                detached: Vec::new(),
            }
        }
    }

    impl StreamFilterProber for MockProber {
        fn probe_and_attach(
            &mut self,
            candidate: &mut StreamNode,
            filter_name: Option<&str>,
        ) -> VlcResult<StreamFilterModule> {
            match filter_name {
                None => {
                    if self.auto_queue.is_empty() {
                        Err(VlcError::NotFound("no auto stream filter".to_string()))
                    } else {
                        let name = self.auto_queue.remove(0);
                        candidate.ops = Some(StreamOperations {
                            has_read: true,
                            has_block: false,
                            has_seek: false,
                            has_readdir: false,
                        });
                        Ok(StreamFilterModule {
                            name,
                            capability: STREAM_FILTER_CAPABILITY.to_string(),
                            strict: false,
                        })
                    }
                }
                Some(name) => {
                    if self.supported_named.iter().any(|n| n == name) {
                        Ok(StreamFilterModule {
                            name: name.to_string(),
                            capability: STREAM_FILTER_CAPABILITY.to_string(),
                            strict: true,
                        })
                    } else {
                        Err(VlcError::NotFound(format!("missing filter {name}")))
                    }
                }
            }
        }

        fn detach(&mut self, _node: &StreamNode, module: &StreamFilterModule) {
            self.detached.push(module.name.clone());
        }
    }

    fn byte_stream_source() -> Box<StreamNode> {
        Box::new(
            StreamNode::new_with_ops(
                "access",
                StreamOperations {
                    has_read: true,
                    has_block: false,
                    has_seek: true,
                    has_readdir: false,
                },
            )
            .with_location(
                Some("file:///media/sample.mkv".to_string()),
                Some("/media/sample.mkv".to_string()),
                Some(42),
            ),
        )
    }

    #[test]
    fn rejects_non_byte_streams_and_preserves_source() {
        let dir_only = Box::new(StreamNode::new_with_ops(
            "access",
            StreamOperations {
                has_read: false,
                has_block: false,
                has_seek: false,
                has_readdir: true,
            },
        ));
        let mut prober = MockProber::new(vec!["inflate"], vec!["prefetch"]);
        let err = vlc_stream_filter_new(dir_only, Some("prefetch"), &mut prober)
            .expect_err("directory stream must not accept stream filter");
        assert!(matches!(err.error, VlcError::Unsupported(_)));
        assert_eq!(err.source.type_name, "access");
        assert!(err.source.upstream.is_none());
    }

    #[test]
    fn inherits_filepath_only_when_url_is_present() {
        let no_url_source = Box::new(
            StreamNode::new_legacy(
                "access",
                LegacyStreamCallbacks {
                    has_pf_read: false,
                    has_pf_block: true,
                    has_pf_readdir: false,
                    has_pf_seek: false,
                },
            )
            .with_location(None, Some("/orphan/path".to_string()), Some(7)),
        );
        let mut prober = MockProber::new(vec![], vec!["cache_read"]);
        let attached = vlc_stream_filter_new(no_url_source, Some("cache_read"), &mut prober)
            .expect("legacy pf_block stream is a valid byte stream");
        assert_eq!(attached.url, None);
        assert_eq!(attached.filepath, None);
        assert_eq!(attached.input_item_id, Some(7));

        let with_url = vlc_stream_filter_new(byte_stream_source(), Some("cache_read"), &mut prober)
            .expect("ops.read stream is a valid byte stream");
        assert_eq!(with_url.url.as_deref(), Some("file:///media/sample.mkv"));
        assert_eq!(with_url.filepath.as_deref(), Some("/media/sample.mkv"));
        assert_eq!(with_url.input_item_id, Some(42));
    }

    #[test]
    fn auto_new_caps_at_sixteen_filters() {
        let many: Vec<&str> = (0..25).map(|_| "auto_f").collect();
        let mut prober = MockProber::new(many, vec![]);
        let chained = stream_filter_auto_new(byte_stream_source(), &mut prober);
        assert_eq!(chained.filter_depth(), MAX_AUTO_STREAM_FILTERS);
        assert_eq!(MAX_AUTO_STREAM_FILTERS, 16);
        assert_eq!(prober.auto_queue.len(), 25 - MAX_AUTO_STREAM_FILTERS);
    }

    #[test]
    fn chain_new_parses_colons_and_warns_on_missing_filters() {
        let mut prober = MockProber::new(vec![], vec!["inflate", "prefetch"]);
        let chained = stream_filter_chain_new(
            byte_stream_source(),
            ":inflate::missing_mod:prefetch:",
            &mut prober,
        );
        assert_eq!(
            chained.filter_names_downstream_first(),
            vec!["prefetch", "inflate"]
        );
        let upstream = chained.upstream.as_ref().expect("inflate must be upstream");
        assert!(upstream.logs.iter().any(|l| {
            l.level == StreamFilterLogLevel::Warning
                && l.message == "cannot insert stream filter missing_mod"
        }));
    }

    #[test]
    fn stream_delete_detaches_modules_downstream_to_upstream() {
        let mut prober = MockProber::new(vec![], vec!["first", "second"]);
        let chained =
            stream_filter_chain_new(byte_stream_source(), "first:second", &mut prober);
        stream_delete(chained, &mut prober);
        assert_eq!(prober.detached, vec!["second", "first"]);
    }
}
