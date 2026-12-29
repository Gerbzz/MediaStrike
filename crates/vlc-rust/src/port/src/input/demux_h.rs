//! Pure-Rust port of `videolan/vlc` `src/input/demux.h` — Input demux functions.
//!
//! Upstream source: `src/input/demux.h` (and corresponding implementation
//! semantics from `src/input/demux.c` and `include/vlc_demux.h`).
//!
//! Copyright (C) 1998-2008 VLC authors and VideoLAN
//! Copyright (C) 2008 Laurent Aimar
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), consistent with upstream VideoLAN VLC provenance.

use crate::prelude::*;
use std::collections::BTreeMap;
use std::fmt;

/// Demuxer step return codes (`VLC_DEMUXER_*` in `include/vlc_demux.h`).
pub const VLC_DEMUXER_EOF: i32 = 0;
pub const VLC_DEMUXER_EGENERIC: i32 = -1;
pub const VLC_DEMUXER_SUCCESS: i32 = 1;
pub const VLC_DEMUXER_BUFFERING: i32 = 2;

/// Input update flags tested and cleared by [`demux_TestAndClearFlags`].
pub const INPUT_UPDATE_TITLE: u32 = 0x0010;
pub const INPUT_UPDATE_SEEKPOINT: u32 = 0x0020;
pub const INPUT_UPDATE_META: u32 = 0x0040;
pub const INPUT_UPDATE_TITLE_LIST: u32 = 0x0100;

/// Sorted MIME-type to demux module table mirroring `demux_NameFromMimeType` in `src/input/demux.c`.
const MIME_DEMUX_MAPPINGS: [(&str, &str); 8] = [
    ("audio/aac", "m4a"),
    ("audio/aacp", "m4a"),
    ("audio/mpeg", "mp3"),
    ("video/dv", "rawdv"),
    ("video/mp2p", "ps"),
    ("video/mp2t", "ts"),
    ("video/nsa", "nsv"),
    ("video/nsv", "nsv"),
];

/// Resolves a demux module name from a MIME type string.
///
/// Mirrors `demux_NameFromMimeType` in `src/input/demux.c` (ASCII case-insensitive),
/// returning `"any"` if no explicit mapping matches.
pub fn demux_name_from_mime_type(mime: &str) -> &'static str {
    let lower = mime.trim().to_ascii_lowercase();
    match MIME_DEMUX_MAPPINGS.binary_search_by(|(k, _)| k.cmp(&lower.as_str())) {
        Ok(idx) => MIME_DEMUX_MAPPINGS[idx].1,
        Err(_) => "any",
    }
}

/// Abstract VLC object context passed to [`demux_NewAdvanced`] (`vlc_object_t *`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DemuxObjectContext {
    pub name: String,
    pub force: bool,
}

impl DemuxObjectContext {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            force: false,
        }
    }
}

/// Parent input thread metadata passed to [`demux_NewAdvanced`] (`input_thread_t *`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputThreadRef {
    pub item_uri: Option<String>,
    pub item_name: Option<String>,
}

impl InputThreadRef {
    pub fn new(item_uri: impl Into<String>, item_name: impl Into<String>) -> Self {
        Self {
            item_uri: Some(item_uri.into()),
            item_name: Some(item_name.into()),
        }
    }
}

/// Input byte stream abstraction (`stream_t *`).
///
/// May be `None` in [`demux_NewAdvanced`] when the demuxer is an access+demux module.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DemuxStream {
    pub url: String,
    pub mime_type: Option<String>,
    pub can_seek: bool,
    pub can_pause: bool,
    pub can_control_pace: bool,
    pub pts_delay: VlcTick,
    pub size: Option<u64>,
    pub offset: u64,
}

impl DemuxStream {
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            mime_type: None,
            can_seek: true,
            can_pause: true,
            can_control_pace: true,
            pts_delay: vlc_tick_from_ms(300),
            size: None,
            offset: 0,
        }
    }

    pub fn with_mime_type(mut self, mime: impl Into<String>) -> Self {
        self.mime_type = Some(mime.into());
        self
    }
}

/// Elementary stream output descriptor (`es_out_t *`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DemuxEsOut {
    pub name: String,
    pub selected_es: Option<i32>,
    pub active_group: Option<i32>,
}

impl DemuxEsOut {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            selected_es: None,
            active_group: None,
        }
    }
}

/// Parsed filter specification from a colon-separated filter chain string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemuxFilterSpec {
    pub name: String,
    pub options: BTreeMap<String, String>,
}

impl DemuxFilterSpec {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            options: BTreeMap::new(),
        }
    }
}

/// Control queries matching `enum demux_query_e` (`include/vlc_demux.h`).
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxQuery {
    CanSeek,
    CanPause,
    CanControlPace,
    GetPtsDelay,
    GetMeta,
    SetPauseState(bool),
    SetTitle(i32),
    SetSeekpoint(i32),
    TestAndClearFlags(u32),
    GetTitle,
    GetSeekpoint,
    GetPosition,
    SetPosition { position: f64, precise: bool },
    GetLength,
    GetTime,
    SetTime { time: VlcTick, precise: bool },
    GetNormalTime,
    GetFps,
    FilterEnable,
    FilterDisable,
}

/// Response payload for [`DemuxQuery`].
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxQueryResult {
    Ack,
    Bool(bool),
    Int(i32),
    Flags(u32),
    Tick(VlcTick),
    Time { time: VlcTick, is_live: bool },
    Float(f64),
    Meta(VlcMeta),
}

/// Module descriptor metadata for a demuxer or demux filter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemuxModuleInfo {
    pub short_name: String,
    pub long_name: String,
    pub strict: bool,
}

impl DemuxModuleInfo {
    pub fn new(short_name: impl Into<String>, long_name: impl Into<String>, strict: bool) -> Self {
        Self {
            short_name: short_name.into(),
            long_name: long_name.into(),
            strict,
        }
    }

    /// Matches against either the module short name or long name.
    pub fn matches_name(&self, name: &str) -> bool {
        !name.is_empty() && (self.short_name == name || self.long_name == name)
    }
}

/// Pure-Rust representation of VLC `demux_t` (`include/vlc_demux.h`, `src/input/demux.h`).
#[derive(Debug, Clone)]
pub struct Demux {
    /// Requested or resolved module name (`psz_name`).
    pub name: String,
    /// Full MRL/URL (`psz_url`).
    pub url: String,
    /// Location slice after the scheme separator and optional `//` (`psz_location`).
    pub location: String,
    /// Local filesystem path decoded from `file://` URLs (`psz_filepath`).
    pub filepath: Option<String>,
    /// Underlying input stream (`s`), `None` for access+demux modules.
    pub stream: Option<DemuxStream>,
    /// Upstream demux node when this instance is a demux filter wrapping another demux.
    pub upstream: Option<Box<Demux>>,
    /// Elementary stream output (`out`).
    pub out: Option<DemuxEsOut>,
    /// Parent input item reference (`p_input_item`).
    pub parent_input: Option<InputThreadRef>,
    /// Whether this demuxer was created solely for item preparsing (`b_preparsing`).
    pub preparsing: bool,
    /// Loaded module identity (`short_name` / `long_name`).
    pub module: DemuxModuleInfo,
    /// Filter-specific configuration options when this node is a demux filter.
    pub filter_options: BTreeMap<String, String>,
    /// Whether this filter node is currently enabled (`DEMUX_FILTER_ENABLE` / `DISABLE`).
    pub filter_enabled: bool,
    /// Pending `INPUT_UPDATE_*` flags (`DEMUX_TEST_AND_CLEAR_FLAGS`).
    pub update_flags: u32,
    /// Current title index (`DEMUX_GET_TITLE`).
    pub title: i32,
    /// Current seekpoint/chapter index (`DEMUX_GET_SEEKPOINT`).
    pub seekpoint: i32,
    /// Playback position in `[0.0, 1.0]`.
    pub position: f64,
    /// Stream duration (`VLC_TICK_INVALID` / `0` if unknown).
    pub length: VlcTick,
    /// Current playback timestamp.
    pub time: VlcTick,
    /// Whether the stream is live.
    pub is_live: bool,
    /// Paused state.
    pub paused: bool,
    /// Optional nominal frames-per-second.
    pub fps: Option<f64>,
    /// Metadata extracted by the demuxer.
    pub meta: VlcMeta,
}

impl fmt::Display for Demux {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Demux(module={}, url={})", self.module.short_name, self.url)
    }
}

impl Demux {
    /// Returns `true` if this demuxer operates without an underlying `DemuxStream`
    /// (access+demux in one), and is not merely a filter node.
    pub fn is_access_demux(&self) -> bool {
        self.stream.is_none() && self.upstream.is_none()
    }

    /// Returns `true` if this `Demux` node is a demux filter wrapping an upstream demux.
    pub fn is_filter(&self) -> bool {
        self.upstream.is_some()
    }

    /// Dispatches a control query (`demux_Control` / `demux_vaControl`).
    pub fn control(&mut self, query: DemuxQuery) -> VlcResult<DemuxQueryResult> {
        match query {
            DemuxQuery::CanSeek => {
                let v = self.stream.as_ref().map_or(false, |s| s.can_seek);
                Ok(DemuxQueryResult::Bool(v))
            }
            DemuxQuery::CanPause => {
                let v = self.stream.as_ref().map_or(false, |s| s.can_pause);
                Ok(DemuxQueryResult::Bool(v))
            }
            DemuxQuery::CanControlPace => {
                let v = self.stream.as_ref().map_or(false, |s| s.can_control_pace);
                Ok(DemuxQueryResult::Bool(v))
            }
            DemuxQuery::GetPtsDelay => {
                let delay = self
                    .stream
                    .as_ref()
                    .map_or(vlc_tick_from_ms(300), |s| s.pts_delay);
                Ok(DemuxQueryResult::Tick(delay))
            }
            DemuxQuery::GetMeta => Ok(DemuxQueryResult::Meta(self.meta.clone())),
            DemuxQuery::SetPauseState(paused) => {
                self.paused = paused;
                Ok(DemuxQueryResult::Ack)
            }
            DemuxQuery::SetTitle(title) => {
                if title < 0 {
                    return Err(VlcError::InvalidArg("title index must be non-negative".into()));
                }
                self.title = title;
                self.update_flags |= INPUT_UPDATE_TITLE;
                Ok(DemuxQueryResult::Ack)
            }
            DemuxQuery::SetSeekpoint(seekpoint) => {
                if seekpoint < 0 {
                    return Err(VlcError::InvalidArg(
                        "seekpoint index must be non-negative".into(),
                    ));
                }
                self.seekpoint = seekpoint;
                self.update_flags |= INPUT_UPDATE_SEEKPOINT;
                Ok(DemuxQueryResult::Ack)
            }
            DemuxQuery::TestAndClearFlags(mask) => {
                let matched = self.update_flags & mask;
                self.update_flags &= !mask;
                Ok(DemuxQueryResult::Flags(matched))
            }
            DemuxQuery::GetTitle => Ok(DemuxQueryResult::Int(self.title)),
            DemuxQuery::GetSeekpoint => Ok(DemuxQueryResult::Int(self.seekpoint)),
            DemuxQuery::GetPosition => Ok(DemuxQueryResult::Float(self.position)),
            DemuxQuery::SetPosition { position, .. } => {
                if !(0.0..=1.0).contains(&position) {
                    return Err(VlcError::InvalidArg(
                        "position must be within [0.0, 1.0]".into(),
                    ));
                }
                self.position = position;
                Ok(DemuxQueryResult::Ack)
            }
            DemuxQuery::GetLength => Ok(DemuxQueryResult::Tick(self.length)),
            DemuxQuery::GetTime => Ok(DemuxQueryResult::Time {
                time: self.time,
                is_live: self.is_live,
            }),
            DemuxQuery::SetTime { time, .. } => {
                if time < 0 {
                    return Err(VlcError::InvalidArg("time must be non-negative".into()));
                }
                self.time = time;
                Ok(DemuxQueryResult::Ack)
            }
            DemuxQuery::GetNormalTime => Ok(DemuxQueryResult::Tick(VLC_TICK_0)),
            DemuxQuery::GetFps => match self.fps {
                Some(fps) => Ok(DemuxQueryResult::Float(fps)),
                None => Err(VlcError::Unsupported("fps unknown".into())),
            },
            DemuxQuery::FilterEnable => {
                self.filter_enabled = true;
                Ok(DemuxQueryResult::Ack)
            }
            DemuxQuery::FilterDisable => {
                self.filter_enabled = false;
                Ok(DemuxQueryResult::Ack)
            }
        }
    }

    /// Sets one or more `INPUT_UPDATE_*` flags on this demuxer.
    pub fn set_update_flags(&mut self, flags: u32) {
        self.update_flags |= flags;
    }

    /// Returns the chain of module short names from outermost filter down to the root demux.
    pub fn chain_names(&self) -> Vec<&str> {
        let mut names = vec![self.module.short_name.as_str()];
        let mut cur = self.upstream.as_deref();
        while let Some(node) = cur {
            names.push(node.module.short_name.as_str());
            cur = node.upstream.as_deref();
        }
        names
    }
}

/// Extracts a local filesystem path from a `file://` URL, or `None` for non-file schemes.
fn uri_to_local_path(url: &str) -> Option<String> {
    let colon = url.find(':')?;
    let scheme = &url[..colon];
    if !scheme.eq_ignore_ascii_case("file") {
        return None;
    }
    let rest = &url[colon + 1..];
    let stripped = rest.strip_prefix("//").unwrap_or(rest);
    if stripped.is_empty() {
        None
    } else {
        Some(stripped.to_string())
    }
}

/// Extracts the file extension (without leading `.`) from a path or URL location.
fn extract_extension(path_or_loc: &str) -> Option<&str> {
    let without_query = path_or_loc.split(['?', '#']).next().unwrap_or(path_or_loc);
    let filename = without_query.rsplit(['/', '\\']).next().unwrap_or(without_query);
    let dot = filename.rfind('.')?;
    let ext = &filename[dot + 1..];
    if ext.is_empty() { None } else { Some(ext) }
}

/// Creates a new demuxer instance (`demux_NewAdvanced` in `src/input/demux.h`).
///
/// `stream` may be `None` to represent an access+demux module that reads directly
/// from `url`.
pub fn demux_NewAdvanced(
    obj: &DemuxObjectContext,
    parent_input: Option<&InputThreadRef>,
    demux_name: &str,
    url: &str,
    stream: Option<DemuxStream>,
    out: Option<DemuxEsOut>,
    preparsing: bool,
) -> VlcResult<Demux> {
    let colon_pos = url
        .find(':')
        .ok_or_else(|| VlcError::InvalidArg("url must contain a scheme separator ':'".into()))?;

    let raw_location = &url[colon_pos + 1..];
    let location = raw_location
        .strip_prefix("//")
        .unwrap_or(raw_location)
        .to_string();

    let filepath = uri_to_local_path(url);

    let mut resolved_module = if demux_name.is_empty() {
        "any".to_string()
    } else {
        demux_name.to_string()
    };
    let mut strict = true;

    if resolved_module.eq_ignore_ascii_case("any") {
        if let Some(ref s) = stream {
            if let Some(ref mime) = s.mime_type {
                resolved_module = demux_name_from_mime_type(mime).to_string();
            }
        }
        strict = false;
    }

    if resolved_module.eq_ignore_ascii_case("any") {
        let probe_path = filepath.as_deref().unwrap_or(location.as_str());
        if let Some(ext) = extract_extension(probe_path) {
            if preparsing && ext.eq_ignore_ascii_case("mp3") {
                resolved_module = "mpga".to_string();
            } else {
                resolved_module = format!("ext-{}", ext.to_ascii_lowercase());
            }
        }
        strict = false;
    }

    let module_info = DemuxModuleInfo {
        short_name: resolved_module.clone(),
        long_name: if obj.name.is_empty() {
            resolved_module
        } else {
            format!("{}:{}", obj.name, resolved_module)
        },
        strict: strict && !obj.force,
    };

    Ok(Demux {
        name: demux_name.to_string(),
        url: url.to_string(),
        location,
        filepath,
        stream,
        upstream: None,
        out,
        parent_input: parent_input.cloned(),
        preparsing,
        module: module_info,
        filter_options: BTreeMap::new(),
        filter_enabled: true,
        update_flags: 0,
        title: 0,
        seekpoint: 0,
        position: 0.0,
        length: VLC_TICK_INVALID,
        time: VLC_TICK_INVALID,
        is_live: false,
        paused: false,
        fps: None,
        meta: VlcMeta::new(),
    })
}

/// Tests and clears the requested `INPUT_UPDATE_*` flags on `demux`.
///
/// Mirrors `demux_TestAndClearFlags` in `src/input/demux.h` / `src/input/demux.c`:
/// returns the bitmask of flags that were set and subsequently cleared, or `0`
/// if the control query fails.
pub fn demux_TestAndClearFlags(demux: &mut Demux, flags: u32) -> u32 {
    match demux.control(DemuxQuery::TestAndClearFlags(flags)) {
        Ok(DemuxQueryResult::Flags(cleared)) => cleared,
        _ => 0,
    }
}

/// Queries the currently playing title index (`demux_GetTitle` in `src/input/demux.h`).
///
/// Returns `0` if `DEMUX_GET_TITLE` fails.
pub fn demux_GetTitle(demux: &mut Demux) -> i32 {
    match demux.control(DemuxQuery::GetTitle) {
        Ok(DemuxQueryResult::Int(title)) => title,
        _ => 0,
    }
}

/// Queries the currently playing seekpoint/chapter index (`demux_GetSeekpoint` in `src/input/demux.h`).
///
/// Returns `0` if `DEMUX_GET_SEEKPOINT` fails.
pub fn demux_GetSeekpoint(demux: &mut Demux) -> i32 {
    match demux.control(DemuxQuery::GetSeekpoint) {
        Ok(DemuxQueryResult::Int(seekpoint)) => seekpoint,
        _ => 0,
    }
}

/// Splits a colon-separated VLC filter chain string while respecting `{...}` option
/// blocks and single/double quotes.
pub fn parse_demux_filter_chain(list: &str) -> Vec<DemuxFilterSpec> {
    let mut specs = Vec::new();
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut brace_depth: usize = 0;
    let mut quote: Option<char> = None;
    let mut escaped = false;

    for ch in list.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            current.push(ch);
            continue;
        }
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            current.push(ch);
            continue;
        }
        match ch {
            '\'' | '"' => {
                quote = Some(ch);
                current.push(ch);
            }
            '{' => {
                brace_depth += 1;
                current.push(ch);
            }
            '}' => {
                brace_depth = brace_depth.saturating_sub(1);
                current.push(ch);
            }
            ':' if brace_depth == 0 => {
                parts.push(std::mem::take(&mut current));
            }
            _ => current.push(ch),
        }
    }
    if !current.is_empty() {
        parts.push(current);
    }

    for raw in parts {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(open_brace) = trimmed.find('{') {
            let name = trimmed[..open_brace].trim();
            if name.is_empty() {
                continue;
            }
            let mut spec = DemuxFilterSpec::new(name);
            let opts_body = trimmed[open_brace + 1..]
                .strip_suffix('}')
                .unwrap_or(&trimmed[open_brace + 1..]);
            for kv in opts_body.split(',') {
                let kv = kv.trim();
                if kv.is_empty() {
                    continue;
                }
                if let Some((k, v)) = kv.split_once('=') {
                    let key = k.trim();
                    let val = v.trim().trim_matches('"').trim_matches('\'');
                    if !key.is_empty() {
                        spec.options.insert(key.to_string(), val.to_string());
                    }
                } else {
                    spec.options.insert(kv.to_string(), "true".to_string());
                }
            }
            specs.push(spec);
        } else {
            specs.push(DemuxFilterSpec::new(trimmed));
        }
    }

    specs
}

/// Wraps a `source` demux with a single demux filter (`demux_FilterNew` in `src/input/demux.c`).
fn wrap_with_filter(source: Demux, spec: DemuxFilterSpec) -> Demux {
    let url = source.url.clone();
    let location = source.location.clone();
    let out = source.out.clone();
    let preparsing = source.preparsing;

    Demux {
        name: spec.name.clone(),
        url,
        location,
        filepath: None,
        stream: None,
        upstream: Some(Box::new(source)),
        out,
        parent_input: None,
        preparsing,
        module: DemuxModuleInfo::new(spec.name.clone(), spec.name, true),
        filter_options: spec.options,
        filter_enabled: true,
        update_flags: 0,
        title: 0,
        seekpoint: 0,
        position: 0.0,
        length: VLC_TICK_INVALID,
        time: VLC_TICK_INVALID,
        is_live: false,
        paused: false,
        fps: None,
        meta: VlcMeta::new(),
    }
}

/// Builds an explicit chain of demux filters around `source` (`demux_FilterChainNew` in `src/input/demux.h`).
///
/// Takes ownership of `source`, parses the colon-separated `list` (upstream first),
/// and returns the last demux (filter) in the constructed chain. If `list` produces
/// an empty chain, `source` is returned unchanged.
pub fn demux_FilterChainNew(source: Demux, list: &str) -> Demux {
    let specs = parse_demux_filter_chain(list);
    let mut current = source;
    for spec in specs {
        current = wrap_with_filter(current, spec);
    }
    current
}

fn filter_enable_disable(demux_chain: &mut Demux, demux_name: &str, enable: bool) -> bool {
    if demux_name.is_empty() {
        return false;
    }

    if demux_chain.module.matches_name(demux_name) {
        let query = if enable {
            DemuxQuery::FilterEnable
        } else {
            DemuxQuery::FilterDisable
        };
        let _ = demux_chain.control(query);
        return true;
    }

    if let Some(ref mut upstream) = demux_chain.upstream {
        return filter_enable_disable(upstream, demux_name, enable);
    }

    false
}

/// Enables the matching demux filter in `demux_chain` (`demux_FilterEnable` in `src/input/demux.h`).
pub fn demux_FilterEnable(demux_chain: &mut Demux, demux_name: &str) -> bool {
    filter_enable_disable(demux_chain, demux_name, true)
}

/// Disables the matching demux filter in `demux_chain` (`demux_FilterDisable` in `src/input/demux.h`).
pub fn demux_FilterDisable(demux_chain: &mut Demux, demux_name: &str) -> bool {
    filter_enable_disable(demux_chain, demux_name, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demux_new_advanced_resolves_mime_and_extension_and_validates_url() {
        let obj = DemuxObjectContext::new("input");
        let input = InputThreadRef::new("file:///media/song.mp3", "song.mp3");

        // Invalid URL without ':' must fail.
        assert!(demux_NewAdvanced(&obj, Some(&input), "any", "no_scheme_url", None, None, false).is_err());

        // MIME type resolution ("audio/mpeg" -> "mp3").
        let stream_mime = DemuxStream::new("http://example.com/stream").with_mime_type("audio/mpeg");
        let d_mime = demux_NewAdvanced(
            &obj,
            Some(&input),
            "any",
            "http://example.com/stream",
            Some(stream_mime),
            Some(DemuxEsOut::new("main")),
            false,
        )
        .expect("valid http url");
        assert_eq!(d_mime.module.short_name, "mp3");
        assert_eq!(d_mime.location, "example.com/stream");
        assert!(!d_mime.is_access_demux());

        // Extension fallback during preparsing for .mp3 -> "mpga", and access+demux when stream is None.
        let d_preparse = demux_NewAdvanced(
            &obj,
            Some(&input),
            "any",
            "file:///media/track.mp3",
            None,
            None,
            true,
        )
        .expect("valid file url");
        assert_eq!(d_preparse.module.short_name, "mpga");
        assert_eq!(d_preparse.filepath.as_deref(), Some("/media/track.mp3"));
        assert!(d_preparse.is_access_demux());
    }

    #[test]
    fn demux_flags_title_and_seekpoint_round_trip() {
        let obj = DemuxObjectContext::default();
        let mut demux = demux_NewAdvanced(
            &obj,
            None,
            "mkv",
            "file:///video/movie.mkv",
            Some(DemuxStream::new("file:///video/movie.mkv")),
            None,
            false,
        )
        .unwrap();

        assert_eq!(demux_GetTitle(&mut demux), 0);
        assert_eq!(demux_GetSeekpoint(&mut demux), 0);

        demux.control(DemuxQuery::SetTitle(2)).unwrap();
        demux.control(DemuxQuery::SetSeekpoint(5)).unwrap();
        demux.set_update_flags(INPUT_UPDATE_META);

        assert_eq!(demux_GetTitle(&mut demux), 2);
        assert_eq!(demux_GetSeekpoint(&mut demux), 5);

        let cleared = demux_TestAndClearFlags(&mut demux, INPUT_UPDATE_TITLE | INPUT_UPDATE_META);
        assert_eq!(cleared, INPUT_UPDATE_TITLE | INPUT_UPDATE_META);
        // Only INPUT_UPDATE_SEEKPOINT remains set.
        assert_eq!(
            demux_TestAndClearFlags(&mut demux, INPUT_UPDATE_TITLE | INPUT_UPDATE_SEEKPOINT),
            INPUT_UPDATE_SEEKPOINT
        );
        assert_eq!(demux_TestAndClearFlags(&mut demux, INPUT_UPDATE_SEEKPOINT), 0);
    }

    #[test]
    fn demux_filter_chain_builds_upstream_first_and_preserves_empty() {
        let obj = DemuxObjectContext::default();
        let base = demux_NewAdvanced(
            &obj,
            None,
            "ts",
            "udp://@239.0.0.1:1234",
            None,
            None,
            false,
        )
        .unwrap();

        let unchanged = demux_FilterChainNew(base, "  :  ");
        assert_eq!(unchanged.chain_names(), vec!["ts"]);

        let chained = demux_FilterChainNew(
            unchanged,
            "demuxdump{file=\"out:1.ts\",append}:record",
        );
        // Outermost filter ("record") wraps "demuxdump" which wraps "ts".
        assert_eq!(chained.chain_names(), vec!["record", "demuxdump", "ts"]);
        assert!(chained.is_filter());
        let inner = chained.upstream.as_ref().unwrap();
        assert_eq!(inner.filter_options.get("file").map(String::as_str), Some("out:1.ts"));
        assert_eq!(inner.filter_options.get("append").map(String::as_str), Some("true"));
    }

    #[test]
    fn demux_filter_enable_and_disable_toggle_matching_nodes() {
        let obj = DemuxObjectContext::default();
        let base = demux_NewAdvanced(&obj, None, "mp4", "file:///clip.mp4", None, None, false)
            .unwrap();
        let mut chain = demux_FilterChainNew(base, "first:second");

        assert!(demux_FilterDisable(&mut chain, "first"));
        assert!(!chain.upstream.as_ref().unwrap().filter_enabled);
        assert!(chain.filter_enabled);

        assert!(demux_FilterEnable(&mut chain, "first"));
        assert!(chain.upstream.as_ref().unwrap().filter_enabled);

        assert!(demux_FilterDisable(&mut chain, "second"));
        assert!(!chain.filter_enabled);

        assert!(!demux_FilterEnable(&mut chain, "nonexistent"));
        assert!(!demux_FilterDisable(&mut chain, ""));
    }
}
