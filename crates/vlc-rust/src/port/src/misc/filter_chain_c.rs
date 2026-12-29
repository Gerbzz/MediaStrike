//! Pure-Rust port of `videolan/vlc` `src/misc/filter_chain.c`.
//!
//! Upstream provenance:
//! - File: `src/misc/filter_chain.c` (~589 LOC)
//! - Copyright (C) 2008 VLC authors and VideoLAN; Copyright (C) 2008-2014 Rémi Denis-Courmont
//! - Author: Antoine Cellerier <dionoea at videolan dot org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! Handles dynamic filter chains (`filter_chain_t`), module loading/unloading
//! (`vlc_filter_load_module` / `vlc_filter_unload_module`), video frame filtering
//! with multi-picture pending queues and reverse drain, filter flushing, mouse
//! coordinate transformation from output back to input, and `config_chain` string
//! parsing with transactional unwind on append failure.

use std::any::Any;
use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::ops::{Deref, DerefMut};
use std::sync::Arc;

use crate::prelude::*;

/// Mouse button indices (`enum vlc_mouse_button` from `include/vlc_mouse.h`).
pub const MOUSE_BUTTON_LEFT: u32 = 0;
pub const MOUSE_BUTTON_CENTER: u32 = 1;
pub const MOUSE_BUTTON_RIGHT: u32 = 2;
pub const MOUSE_BUTTON_WHEEL_UP: u32 = 3;
pub const MOUSE_BUTTON_WHEEL_DOWN: u32 = 4;
pub const MOUSE_BUTTON_WHEEL_LEFT: u32 = 5;
pub const MOUSE_BUTTON_WHEEL_RIGHT: u32 = 6;
pub const MOUSE_BUTTON_MAX: u32 = 7;

/// Mouse state (`vlc_mouse_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcMouse {
    pub x: i32,
    pub y: i32,
    pub pressed: u32,
    pub double_click: bool,
}

impl VlcMouse {
    pub fn init(&mut self) {
        self.x = 0;
        self.y = 0;
        self.pressed = 0;
        self.double_click = false;
    }

    pub fn set_pressed(&mut self, button: u32) {
        if button < 32 {
            self.pressed |= 1u32 << button;
        }
    }

    pub fn set_released(&mut self, button: u32) {
        if button < 32 {
            self.pressed &= !(1u32 << button);
        }
    }

    pub fn set_position(&mut self, x: i32, y: i32) {
        self.x = x;
        self.y = y;
    }

    pub fn is_pressed(&self, button: u32) -> bool {
        button < 32 && (self.pressed & (1u32 << button)) != 0
    }

    pub fn get_motion(old: &Self, new: &Self) -> (i32, i32) {
        (new.x - old.x, new.y - old.y)
    }

    pub fn has_changed(old: &Self, new: &Self) -> bool {
        old.x != new.x || old.y != new.y || old.pressed != new.pressed
    }

    pub fn has_moved(old: &Self, new: &Self) -> bool {
        old.x != new.x || old.y != new.y
    }

    pub fn has_dragged(old: &Self, new: &Self) -> bool {
        new.is_pressed(MOUSE_BUTTON_LEFT) && Self::has_moved(old, new)
    }

    pub fn has_button(old: &Self, new: &Self) -> bool {
        old.pressed != new.pressed
    }

    pub fn has_pressed(old: &Self, new: &Self, button: u32) -> bool {
        if button >= 32 {
            return false;
        }
        let mask = 1u32 << button;
        (old.pressed & mask) == 0 && (new.pressed & mask) != 0
    }

    pub fn has_released(old: &Self, new: &Self, button: u32) -> bool {
        if button >= 32 {
            return false;
        }
        let mask = 1u32 << button;
        (old.pressed & mask) != 0 && (new.pressed & mask) == 0
    }
}

/// Video format description (`video_format_t` subset).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub sar: VlcRational,
    pub frame_rate: VlcRational,
}

impl VideoFormat {
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::new(0, 1),
        }
    }

    /// Mirrors `video_format_IsSameChroma`.
    pub fn is_same_chroma(&self, other: &Self) -> bool {
        self.chroma == other.chroma
    }
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
    pub extra: Vec<u8>,
}

impl EsFormat {
    pub fn init(&mut self, cat: EsCategory, codec: VlcFourcc) {
        self.cat = cat;
        self.codec = codec;
        self.video = VideoFormat::default();
        self.video.chroma = codec;
        self.extra.clear();
    }

    pub fn new_video(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            cat: EsCategory::Video,
            codec: chroma,
            video: VideoFormat::new(chroma, width, height),
            extra: Vec::new(),
        }
    }

    pub fn new_spu(codec: VlcFourcc) -> Self {
        Self {
            cat: EsCategory::Spu,
            codec,
            video: VideoFormat::default(),
            extra: Vec::new(),
        }
    }

    pub fn clean(&mut self) {
        self.cat = EsCategory::Unknown;
        self.codec = VlcFourcc(0);
        self.video = VideoFormat::default();
        self.extra.clear();
    }
}

/// Video hardware context handle (`vlc_video_context`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcVideoContext {
    pub id: u64,
    pub name: String,
    pub device_type: u32,
}

impl VlcVideoContext {
    pub fn new(id: u64, name: impl Into<String>, device_type: u32) -> Arc<Self> {
        Arc::new(Self {
            id,
            name: name.into(),
            device_type,
        })
    }
}

/// Decoder device handle (`vlc_decoder_device`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcDecoderDevice {
    pub device_type: u32,
    pub name: String,
}

/// Picture buffer (`picture_t`) with intrusive chain tail (`next_chain`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub pts: VlcTick,
    pub data: Vec<u8>,
    pub vctx: Option<Arc<VlcVideoContext>>,
    pub next_chain: VecDeque<Picture>,
}

impl Picture {
    pub fn new_from_format(fmt: &VideoFormat) -> Self {
        Self {
            format: fmt.clone(),
            pts: VLC_TICK_INVALID,
            data: Vec::new(),
            vctx: None,
            next_chain: VecDeque::new(),
        }
    }

    pub fn with_pts(mut self, pts: VlcTick) -> Self {
        self.pts = pts;
        self
    }

    pub fn has_chained_pics(&self) -> bool {
        !self.next_chain.is_empty()
    }

    pub fn append_chained(&mut self, pic: Picture) {
        self.next_chain.push_back(pic);
    }
}

/// Picture queue (`vlc_picture_chain_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PictureChain {
    queue: VecDeque<Picture>,
}

impl PictureChain {
    pub fn new() -> Self {
        Self {
            queue: VecDeque::new(),
        }
    }

    pub fn init(&mut self) {
        self.queue.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    pub fn has_next(&self) -> bool {
        self.queue.len() > 1
    }

    pub fn len(&self) -> usize {
        self.queue.len()
    }

    pub fn pop_front(&mut self) -> Option<Picture> {
        let mut pic = self.queue.pop_front()?;
        pic.next_chain.clear();
        Some(pic)
    }

    pub fn peek_front(&self) -> Option<&Picture> {
        self.queue.front()
    }

    pub fn append(&mut self, mut pic: Picture) {
        debug_assert!(!pic.has_chained_pics());
        pic.next_chain.clear();
        self.queue.push_back(pic);
    }

    /// Mirrors `FilterDeletePictures`.
    pub fn clear(&mut self) {
        while self.pop_front().is_some() {}
    }
}

/// Mirrors `picture_GetAndResetChain`.
pub fn picture_get_and_reset_chain(pic: &mut Picture) -> PictureChain {
    let mut chain = PictureChain::new();
    while let Some(next) = pic.next_chain.pop_front() {
        chain.queue.push_back(next);
    }
    chain
}

/// Mirrors `FilterDeletePictures`.
pub fn filter_delete_pictures(pictures: &mut PictureChain) {
    pictures.clear();
}

/// Lightweight VLC object state (`vlc_object_t`) for variables, logging, and
/// per-object tracked resources.
#[derive(Debug, Clone, Default)]
pub struct VlcObject {
    pub object_name: String,
    pub vars: HashMap<String, VlcValue>,
    pub logs: Vec<String>,
    pub objres: Vec<String>,
}

impl VlcObject {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            object_name: name.into(),
            vars: HashMap::new(),
            logs: Vec::new(),
            objres: Vec::new(),
        }
    }

    pub fn var_create(&mut self, name: &str, initial: VlcValue) {
        self.vars.entry(name.to_string()).or_insert(initial);
    }

    pub fn var_set_string(&mut self, name: &str, val: impl Into<String>) {
        self.vars
            .insert(name.to_string(), VlcValue::String(val.into()));
    }

    pub fn var_get(&self, name: &str) -> Option<&VlcValue> {
        self.vars.get(name)
    }

    pub fn var_destroy(&mut self, name: &str) -> Option<VlcValue> {
        self.vars.remove(name)
    }

    pub fn add_resource(&mut self, res: impl Into<String>) {
        self.objres.push(res.into());
    }

    pub fn objres_clear(&mut self) {
        self.objres.clear();
    }

    pub fn msg_dbg(&mut self, msg: impl Into<String>) {
        self.logs.push(format!("dbg: {}", msg.into()));
    }

    pub fn msg_warn(&mut self, msg: impl Into<String>) {
        self.logs.push(format!("warn: {}", msg.into()));
    }

    pub fn msg_err(&mut self, msg: impl Into<String>) {
        self.logs.push(format!("err: {}", msg.into()));
    }
}

/// Option item in a configuration chain (`config_chain_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ConfigChainItem {
    pub name: String,
    pub value: Option<String>,
}

fn is_chain_escape_needed(b: u8) -> bool {
    b == b'\'' || b == b'"' || b == b'\\'
}

fn is_chain_space(b: u8) -> bool {
    b == b' ' || b == b'\t'
}

fn skip_space(bytes: &[u8], mut idx: usize) -> usize {
    while idx < bytes.len() && is_chain_space(bytes[idx]) {
        idx += 1;
    }
    idx
}

fn skip_trailing_space(bytes: &[u8], start: usize, mut end: usize) -> usize {
    while end > start && is_chain_space(bytes[end - 1]) {
        end -= 1;
    }
    end
}

fn config_string_unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(&next) = chars.peek() {
                if next == '\'' || next == '"' || next == '\\' {
                    out.push(next);
                    chars.next();
                    continue;
                }
            }
        }
        out.push(c);
    }
    out
}

fn chain_get_end(bytes: &[u8], start: usize) -> usize {
    let mut p = skip_space(bytes, start);
    let open_char: u8;
    loop {
        if p >= bytes.len() || bytes[p] == b',' || bytes[p] == b'}' {
            return p;
        }
        if bytes[p] == b'{' || bytes[p] == b'"' || bytes[p] == b'\'' {
            open_char = bytes[p];
            break;
        }
        p += 1;
    }

    let close_char = if open_char == b'{' { b'}' } else { open_char };
    p += 1;

    loop {
        if p >= bytes.len() {
            return p;
        }
        if bytes[p] == b'\\' && p + 1 < bytes.len() && is_chain_escape_needed(bytes[p + 1]) {
            p += 2;
        } else if bytes[p] == close_char {
            return p + 1;
        } else if bytes[p] == b'{' && close_char == b'}' {
            p = chain_get_end(bytes, p);
        } else {
            p += 1;
        }
    }
}

fn chain_get_value(s: &str, idx: &mut usize) -> Option<String> {
    let bytes = s.as_bytes();
    let mut p = *idx;
    let keep_brackets = p < bytes.len() && bytes[p] == b'{';
    if p < bytes.len() && bytes[p] == b'=' {
        p += 1;
    }

    let mut end = chain_get_end(bytes, p);
    let value = if end <= p {
        None
    } else {
        p = skip_space(bytes, p);
        if end <= p {
            None
        } else if bytes[p] == b'\'' || bytes[p] == b'"' || (!keep_brackets && bytes[p] == b'{') {
            p += 1;
            if bytes[end - 1] != b'\'' && bytes[end - 1] == b'"' {
                end = skip_trailing_space(bytes, p, end);
            }
            if end.saturating_sub(1) <= p {
                None
            } else {
                Some(config_string_unescape(&s[p..end - 1]))
            }
        } else {
            let trimmed_end = skip_trailing_space(bytes, p, end);
            if trimmed_end <= p {
                None
            } else {
                Some(config_string_unescape(&s[p..trimmed_end]))
            }
        }
    };

    *idx = end;
    value
}

fn config_chain_parse_options(s: &str, mut idx: usize) -> (Vec<ConfigChainItem>, usize) {
    let bytes = s.as_bytes();
    let mut items = Vec::new();
    let mut first = true;

    loop {
        if !first && idx < bytes.len() {
            idx += 1; // skip previous delimiter
        }
        idx = skip_space(bytes, idx);
        first = false;

        let name_start = idx;
        while idx < bytes.len() && !matches!(bytes[idx], b'=' | b',' | b'{' | b'}' | b' ' | b'\t') {
            idx += 1;
        }
        let name_len = idx - name_start;
        if name_len > 0 {
            let name = s[name_start..idx].to_string();
            idx = skip_space(bytes, idx);
            let value = if idx < bytes.len() && (bytes[idx] == b'=' || bytes[idx] == b'{') {
                let v = chain_get_value(s, &mut idx);
                idx = skip_space(bytes, idx);
                v
            } else {
                None
            };
            items.push(ConfigChainItem { name, value });
        }

        if idx >= bytes.len() || bytes[idx] == b'}' {
            break;
        }
    }

    if idx < bytes.len() && bytes[idx] == b'}' {
        idx += 1;
    }
    idx = skip_space(bytes, idx);
    (items, idx)
}

/// Pure-Rust port of `config_ChainCreate`.
///
/// Parses the head filter module name, optional `{key=val,...}` options, and
/// returns `(module_name, options, remaining_chain_after_colon)`.
pub fn config_chain_create(chain: &str) -> (String, Vec<ConfigChainItem>, Option<&str>) {
    let bytes = chain.as_bytes();
    let mut idx = skip_space(bytes, 0);

    let name_start = idx;
    while idx < bytes.len() && !matches!(bytes[idx], b'{' | b':' | b' ' | b'\t') {
        idx += 1;
    }
    let name = chain[name_start..idx].to_string();

    idx = skip_space(bytes, idx);
    let mut cfg = Vec::new();
    if idx < bytes.len() && bytes[idx] == b'{' {
        let (parsed, next_idx) = config_chain_parse_options(chain, idx);
        cfg = parsed;
        idx = next_idx;
    }

    let next = if idx < bytes.len() && bytes[idx] == b':' {
        Some(&chain[idx + 1..])
    } else {
        None
    };

    (name, cfg, next)
}

pub type FilterVideoBufferNewFn = Arc<dyn Fn(&FilterContext) -> Option<Picture> + Send + Sync>;
pub type FilterHoldDeviceFn =
    Arc<dyn Fn(&mut VlcObject) -> Option<VlcDecoderDevice> + Send + Sync>;

/// Video filter owner callbacks (`struct filter_video_callbacks`).
#[derive(Clone, Default)]
pub struct FilterVideoCallbacks {
    pub buffer_new: Option<FilterVideoBufferNewFn>,
    pub hold_device: Option<FilterHoldDeviceFn>,
}

impl fmt::Debug for FilterVideoCallbacks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FilterVideoCallbacks")
            .field("has_buffer_new", &self.buffer_new.is_some())
            .field("has_hold_device", &self.hold_device.is_some())
            .finish()
    }
}

/// Filter owner descriptor (`filter_owner_t`).
#[derive(Clone, Default, Debug)]
pub struct FilterOwner {
    pub video: Option<FilterVideoCallbacks>,
}

/// Filter operations table (`struct vlc_filter_operations`).
#[derive(Default)]
pub struct FilterOperations {
    pub filter_video: Option<Box<dyn FnMut(&mut FilterContext, Picture) -> Option<Picture>>>,
    pub flush: Option<Box<dyn FnMut(&mut FilterContext)>>,
    pub video_mouse: Option<
        Box<dyn FnMut(&mut FilterContext, &mut VlcMouse, &VlcMouse) -> VlcResult<()>>,
    >,
    pub close: Option<Box<dyn FnMut(&mut FilterContext)>>,
}

impl fmt::Debug for FilterOperations {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FilterOperations")
            .field("has_filter_video", &self.filter_video.is_some())
            .field("has_flush", &self.flush.is_some())
            .field("has_video_mouse", &self.video_mouse.is_some())
            .field("has_close", &self.close.is_some())
            .finish()
    }
}

/// Loaded module metadata (`module_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FilterModuleMeta {
    pub object_name: String,
    pub short_name: String,
    pub capability: String,
}

/// Filter state accessible to module callbacks without conflicting with `ops` borrows.
pub struct FilterContext {
    pub obj: VlcObject,
    pub module: Option<FilterModuleMeta>,
    pub sys: Option<Box<dyn Any>>,
    pub fmt_in: EsFormat,
    pub vctx_in: Option<Arc<VlcVideoContext>>,
    pub fmt_out: EsFormat,
    pub vctx_out: Option<Arc<VlcVideoContext>>,
    pub allow_fmt_out_change: bool,
    pub name: Option<String>,
    pub cfg: Vec<ConfigChainItem>,
    pub owner: FilterOwner,
}

impl fmt::Debug for FilterContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FilterContext")
            .field("obj", &self.obj)
            .field("module", &self.module)
            .field("fmt_in", &self.fmt_in)
            .field("fmt_out", &self.fmt_out)
            .field("allow_fmt_out_change", &self.allow_fmt_out_change)
            .field("name", &self.name)
            .field("cfg", &self.cfg)
            .finish()
    }
}

impl FilterContext {
    /// Mirrors `filter_NewPicture` from `include/vlc_filter.h`.
    pub fn new_picture(&mut self) -> Option<Picture> {
        let mut pic = if let Some(video) = &self.owner.video {
            if let Some(buffer_new) = &video.buffer_new {
                buffer_new(self)
            } else {
                None
            }
        } else {
            None
        };

        if pic.is_none() {
            pic = Some(Picture::new_from_format(&self.fmt_out.video));
        }

        if pic.is_none() {
            self.obj.msg_warn("can't get output picture");
        }
        pic
    }

    /// Mirrors `filter_HoldDecoderDevice`.
    pub fn hold_decoder_device(&mut self) -> Option<VlcDecoderDevice> {
        let hold = self.owner.video.as_ref()?.hold_device.as_ref()?;
        hold(&mut self.obj)
    }
}

/// Filter instance (`filter_t`).
#[derive(Debug)]
pub struct Filter {
    pub id: u64,
    pub inner: FilterContext,
    pub ops: Option<FilterOperations>,
}

impl Deref for Filter {
    type Target = FilterContext;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl DerefMut for Filter {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

impl Filter {
    fn new(id: u64) -> Self {
        Self {
            id,
            inner: FilterContext {
                obj: VlcObject::new("filter"),
                module: None,
                sys: None,
                fmt_in: EsFormat::default(),
                vctx_in: None,
                fmt_out: EsFormat::default(),
                vctx_out: None,
                allow_fmt_out_change: false,
                name: None,
                cfg: Vec::new(),
                owner: FilterOwner::default(),
            },
            ops: None,
        }
    }

    /// Mirrors `filter_Flush`.
    pub fn flush(&mut self) {
        if let Some(ops) = &mut self.ops {
            if let Some(flush_cb) = &mut ops.flush {
                flush_cb(&mut self.inner);
            }
        }
    }
}

/// Module open callback (`vlc_filter_open`).
pub type FilterOpenFn = Arc<dyn Fn(&mut Filter) -> VlcResult<()> + Send + Sync>;

/// Registered filter module entry in `FilterRegistry`.
#[derive(Clone)]
pub struct FilterModuleEntry {
    pub object_name: String,
    pub short_name: String,
    pub capability: String,
    pub score: i32,
    pub shortcuts: Vec<String>,
    pub open: FilterOpenFn,
}

impl fmt::Debug for FilterModuleEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FilterModuleEntry")
            .field("object_name", &self.object_name)
            .field("short_name", &self.short_name)
            .field("capability", &self.capability)
            .field("score", &self.score)
            .field("shortcuts", &self.shortcuts)
            .finish()
    }
}

/// In-memory module bank mirroring `vlc_module_match` / `vlc_module_map`.
#[derive(Clone, Default, Debug)]
pub struct FilterRegistry {
    entries: Vec<FilterModuleEntry>,
}

impl FilterRegistry {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn register(&mut self, entry: FilterModuleEntry) {
        self.entries.push(entry);
    }

    /// Matches modules following VLC's `vlc_module_match` rules:
    /// - Comma-separated list of candidate names/shortcuts (in order).
    /// - `"any"` matches all modules with `score > 0` (or all if `!strict`) sorted by score desc.
    /// - If `!strict` and no explicit candidate matched, falls back to `score > 0` modules.
    pub fn match_modules(
        &self,
        capability: &str,
        name: Option<&str>,
        strict: bool,
    ) -> Vec<FilterModuleEntry> {
        let mut cap_mods: Vec<&FilterModuleEntry> = self
            .entries
            .iter()
            .filter(|e| e.capability == capability)
            .collect();
        cap_mods.sort_by(|a, b| b.score.cmp(&a.score));

        let requested = match name {
            Some(s) if !s.is_empty() => s,
            _ => "any",
        };

        let mut matched = Vec::new();
        let mut seen = Vec::new();

        for part in requested.split(',') {
            let token = part.trim();
            if token.is_empty() {
                continue;
            }
            if token == "none" {
                return matched;
            }
            if token == "any" {
                for m in &cap_mods {
                    if (!strict || m.score > 0) && !seen.contains(&m.object_name) {
                        seen.push(m.object_name.clone());
                        matched.push((*m).clone());
                    }
                }
                continue;
            }
            for m in &cap_mods {
                let name_matches = m.object_name == token
                    || m.short_name == token
                    || m.shortcuts.iter().any(|sc| sc == token);
                if name_matches && !seen.contains(&m.object_name) {
                    seen.push(m.object_name.clone());
                    matched.push((*m).clone());
                }
            }
        }

        if !strict && matched.is_empty() {
            for m in &cap_mods {
                if m.score > 0 && !seen.contains(&m.object_name) {
                    seen.push(m.object_name.clone());
                    matched.push((*m).clone());
                }
            }
        }

        matched
    }
}

/// Port of `vlc_filter_LoadModule` (`src/misc/filter_chain.c:36-96`).
pub fn vlc_filter_load_module(
    filter: &mut Filter,
    registry: &FilterRegistry,
    capability: &str,
    name: Option<&str>,
    strict: bool,
) -> VlcResult<FilterModuleMeta> {
    let eff_name = match name {
        Some(n) if !n.is_empty() => n,
        _ => "any",
    };

    let candidates = registry.match_modules(capability, Some(eff_name), strict);
    filter.inner.obj.msg_dbg(format!(
        "looking for {capability} module matching \"{eff_name}\": {} candidates",
        candidates.len()
    ));

    filter.inner.module = None;
    for cand in candidates {
        let meta = FilterModuleMeta {
            object_name: cand.object_name.clone(),
            short_name: cand.short_name.clone(),
            capability: cand.capability.clone(),
        };
        filter.inner.module = Some(meta.clone());

        match (cand.open)(filter) {
            Ok(()) => {
                debug_assert!(filter.ops.is_some());
                if filter.ops.is_none() {
                    filter.inner.obj.objres_clear();
                    filter.inner.module = None;
                    return Err(VlcError::Generic(format!(
                        "filter module '{}' opened without setting ops",
                        cand.object_name
                    )));
                }
                filter.inner.obj.msg_dbg(format!(
                    "using {capability} module \"{}\"",
                    cand.object_name
                ));
                filter
                    .inner
                    .obj
                    .var_create("module-name", VlcValue::String(String::new()));
                filter
                    .inner
                    .obj
                    .var_set_string("module-name", &cand.object_name);
                return Ok(meta);
            }
            Err(err) => {
                filter.inner.obj.objres_clear();
                filter.inner.module = None;
                filter.ops = None;
                match err {
                    VlcError::Timeout => break,
                    VlcError::NoMem => return Err(VlcError::NoMem),
                    _ => {}
                }
            }
        }
    }

    filter.inner.obj.msg_dbg(format!(
        "no {capability} modules matched with name {eff_name}"
    ));
    Err(VlcError::NotFound(format!(
        "no {capability} modules matched with name {eff_name}"
    )))
}

/// Port of `vlc_filter_UnloadModule` (`src/misc/filter_chain.c:98-113`).
pub fn vlc_filter_unload_module(filter: &mut Filter) {
    if let Some(meta) = filter.inner.module.take() {
        if let Some(mut ops) = filter.ops.take() {
            if let Some(close_cb) = &mut ops.close {
                close_cb(&mut filter.inner);
            }
        }
        filter.inner.obj.msg_dbg(format!(
            "removing \"{}\" module \"{}\"",
            meta.capability, meta.object_name
        ));
        filter.inner.obj.var_destroy("module-name");
    } else {
        filter.ops = None;
    }

    filter.inner.obj.objres_clear();
}

/// Internal chained filter node (`chained_filter_t`).
#[derive(Debug)]
pub struct ChainedFilter {
    pub filter: Filter,
    pub mouse: VlcMouse,
    pub pending: PictureChain,
}

impl ChainedFilter {
    fn new(id: u64) -> Self {
        let mut mouse = VlcMouse::default();
        mouse.init();
        let mut pending = PictureChain::new();
        pending.init();
        Self {
            filter: Filter::new(id),
            mouse,
            pending,
        }
    }
}

/// Chain of filters (`filter_chain_t`).
pub struct FilterChain {
    pub obj: VlcObject,
    parent_video_owner: Option<FilterOwner>,
    filters: Vec<ChainedFilter>,
    fmt_in: EsFormat,
    vctx_in: Option<Arc<VlcVideoContext>>,
    fmt_out: EsFormat,
    allow_fmt_out_change: bool,
    filter_cap: String,
    conv_cap: Option<String>,
    registry: FilterRegistry,
    next_filter_id: u64,
}

impl fmt::Debug for FilterChain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FilterChain")
            .field("filter_count", &self.filters.len())
            .field("fmt_in", &self.fmt_in)
            .field("fmt_out", &self.fmt_out)
            .field("allow_fmt_out_change", &self.allow_fmt_out_change)
            .field("filter_cap", &self.filter_cap)
            .field("conv_cap", &self.conv_cap)
            .finish()
    }
}

impl Drop for FilterChain {
    fn drop(&mut self) {
        self.clear();
        self.fmt_in.clean();
        self.vctx_in = None;
        self.fmt_out.clean();
    }
}

impl FilterChain {
    fn new_inner(
        obj: VlcObject,
        cap: impl Into<String>,
        conv_cap: Option<String>,
        fmt_out_change: bool,
        cat: EsCategory,
    ) -> Self {
        let mut fmt_in = EsFormat::default();
        fmt_in.init(cat, VlcFourcc(0));
        let mut fmt_out = EsFormat::default();
        fmt_out.init(cat, VlcFourcc(0));

        Self {
            obj,
            parent_video_owner: None,
            filters: Vec::new(),
            fmt_in,
            vctx_in: None,
            fmt_out,
            allow_fmt_out_change: fmt_out_change,
            filter_cap: cap.into(),
            conv_cap,
            registry: FilterRegistry::new(),
            next_filter_id: 1,
        }
    }

    /// Port of `filter_chain_NewSPU` (`src/misc/filter_chain.c:168-171`).
    pub fn new_spu(obj: VlcObject, cap: impl Into<String>) -> Self {
        Self::new_inner(obj, cap, None, false, EsCategory::Spu)
    }

    /// Port of `filter_chain_NewVideo` (`src/misc/filter_chain.c:219-236`).
    pub fn new_video(
        obj: VlcObject,
        allow_change: bool,
        owner: Option<FilterOwner>,
    ) -> Self {
        let mut chain = Self::new_inner(
            obj,
            "video filter",
            Some("video converter".to_string()),
            allow_change,
            EsCategory::Video,
        );
        chain.parent_video_owner = match owner {
            Some(o) if o.video.is_some() => Some(o),
            _ => None,
        };
        chain
    }

    /// Attach a module registry for filter/converter resolution.
    pub fn set_registry(&mut self, registry: FilterRegistry) {
        self.registry = registry;
    }

    pub fn registry_mut(&mut self) -> &mut FilterRegistry {
        &mut self.registry
    }

    /// Port of `filter_chain_Clear` (`src/misc/filter_chain.c:238-243`).
    pub fn clear(&mut self) {
        while !self.filters.is_empty() {
            let _ = self.delete_filter_at(0);
        }
    }

    /// Port of `filter_chain_Delete` (`src/misc/filter_chain.c:245-255`).
    pub fn delete(mut self) {
        self.clear();
        self.fmt_in.clean();
        self.vctx_in = None;
        self.fmt_out.clean();
    }

    /// Port of `filter_chain_Reset` (`src/misc/filter_chain.c:259-275`).
    pub fn reset(
        &mut self,
        fmt_in: &EsFormat,
        vctx_in: Option<Arc<VlcVideoContext>>,
        fmt_out: &EsFormat,
    ) {
        self.clear();
        self.fmt_in.clean();
        self.fmt_in = fmt_in.clone();
        self.vctx_in = vctx_in;
        self.fmt_out.clean();
        self.fmt_out = fmt_out.clone();
    }

    fn build_filter_video_owner(&self, is_last: bool) -> FilterOwner {
        let hold_device = self
            .parent_video_owner
            .as_ref()
            .and_then(|o| o.video.as_ref())
            .and_then(|v| v.hold_device.clone());

        let buffer_new = if is_last {
            self.parent_video_owner
                .as_ref()
                .and_then(|o| o.video.as_ref())
                .and_then(|v| v.buffer_new.clone())
        } else {
            None
        };

        FilterOwner {
            video: Some(FilterVideoCallbacks {
                buffer_new,
                hold_device,
            }),
        }
    }

    fn append_inner(
        &mut self,
        name: Option<&str>,
        capability: &str,
        cfg: Option<&[ConfigChainItem]>,
        fmt_out: Option<&EsFormat>,
    ) -> VlcResult<usize> {
        let filter_id = self.next_filter_id;
        self.next_filter_id += 1;

        let mut chained = ChainedFilter::new(filter_id);
        let (fmt_in_ref, vctx_in_ref) = if let Some(last) = self.filters.last() {
            (&last.filter.inner.fmt_out, last.filter.inner.vctx_out.clone())
        } else {
            (&self.fmt_in, self.vctx_in.clone())
        };

        let target_fmt_out = fmt_out.unwrap_or(&self.fmt_out);

        chained.filter.inner.fmt_in = fmt_in_ref.clone();
        chained.filter.inner.vctx_in = vctx_in_ref;
        chained.filter.inner.fmt_out = target_fmt_out.clone();
        chained.filter.inner.allow_fmt_out_change = self.allow_fmt_out_change;
        chained.filter.inner.cfg = cfg.map(|c| c.to_vec()).unwrap_or_default();
        chained.filter.inner.name = name.map(|s| s.to_string());

        if chained.filter.inner.fmt_in.cat == EsCategory::Video {
            // Will be updated dynamically during VideoFilter based on position in chain,
            // and currently this newly appended filter would be last.
            chained.filter.inner.owner = self.build_filter_video_owner(true);
        } else {
            chained.filter.inner.owner = FilterOwner::default();
        }

        let name_chained: Option<String> = match name {
            Some(n) if !n.is_empty() && self.allow_fmt_out_change => Some(format!("{n},chain")),
            _ => None,
        };
        let module_name = name_chained.as_deref().or(name);

        let load_res = vlc_filter_load_module(
            &mut chained.filter,
            &self.registry,
            capability,
            module_name,
            name.is_some(),
        );

        let meta = match load_res {
            Ok(m) => m,
            Err(err) => {
                if let Some(n) = name {
                    self.obj
                        .msg_err(format!("Failed to create {capability} '{n}'"));
                } else {
                    self.obj.msg_err(format!("Failed to create {capability}"));
                }
                chained.filter.inner.obj.objres_clear();
                chained.filter.inner.fmt_out.clean();
                chained.filter.inner.fmt_in.clean();
                return Err(err);
            }
        };

        chained.mouse.init();
        chained.pending.init();

        let label = name.unwrap_or(&meta.short_name);
        let idx = self.filters.len();
        self.obj.msg_dbg(format!(
            "Filter '{label}' (id={filter_id}) appended to chain"
        ));
        self.filters.push(chained);
        Ok(idx)
    }

    /// Port of `filter_chain_AppendFilter` (`src/misc/filter_chain.c:364-370`).
    pub fn append_filter(
        &mut self,
        name: Option<&str>,
        cfg: Option<&[ConfigChainItem]>,
        fmt_out: Option<&EsFormat>,
    ) -> VlcResult<usize> {
        let cap = self.filter_cap.clone();
        self.append_inner(name, &cap, cfg, fmt_out)
    }

    /// Port of `filter_chain_AppendConverter` (`src/misc/filter_chain.c:372-377`).
    pub fn append_converter(&mut self, fmt_out: Option<&EsFormat>) -> VlcResult<()> {
        let conv_cap = self
            .conv_cap
            .clone()
            .ok_or_else(|| VlcError::InvalidArg("no converter capability configured".into()))?;
        self.append_inner(None, &conv_cap, None, fmt_out)?;
        Ok(())
    }

    /// Port of `filter_chain_DeleteFilter` by index (`src/misc/filter_chain.c:379-396`).
    pub fn delete_filter_at(&mut self, index: usize) -> VlcResult<()> {
        if index >= self.filters.len() {
            return Err(VlcError::InvalidArg(format!(
                "filter index {index} out of bounds"
            )));
        }
        let mut chained = self.filters.remove(index);
        let filter_id = chained.filter.id;
        vlc_filter_unload_module(&mut chained.filter);
        self.obj
            .msg_dbg(format!("Filter (id={filter_id}) removed from chain"));
        filter_delete_pictures(&mut chained.pending);
        chained.filter.inner.fmt_out.clean();
        chained.filter.inner.fmt_in.clean();
        Ok(())
    }

    /// Port of `filter_chain_DeleteFilter` by filter id.
    pub fn delete_filter_by_id(&mut self, id: u64) -> VlcResult<()> {
        let idx = self
            .filters
            .iter()
            .position(|f| f.filter.id == id)
            .ok_or_else(|| VlcError::NotFound(format!("filter id {id} not in chain")))?;
        self.delete_filter_at(idx)
    }

    /// Access a filter in the chain by index.
    pub fn get_filter(&self, index: usize) -> Option<&Filter> {
        self.filters.get(index).map(|c| &c.filter)
    }

    /// Mutably access a filter in the chain by index.
    pub fn get_filter_mut(&mut self, index: usize) -> Option<&mut Filter> {
        self.filters.get_mut(index).map(|c| &mut c.filter)
    }

    /// Number of filters currently in the chain.
    pub fn len(&self) -> usize {
        self.filters.len()
    }

    /// Port of `filter_chain_AppendFromString` (`src/misc/filter_chain.c:399-444`).
    ///
    /// Returns the number of filters appended on success, or unwinds all filters
    /// appended during this call on failure.
    pub fn append_from_string(&mut self, chain_str: &str) -> VlcResult<usize> {
        let mut cur = Some(chain_str);
        let mut count = 0usize;

        while let Some(s) = cur {
            if s.is_empty() {
                break;
            }
            let (name, cfg, next) = config_chain_create(s);
            cur = next;

            let cfg_opt = if cfg.is_empty() {
                None
            } else {
                Some(cfg.as_slice())
            };

            match self.append_filter(Some(&name), cfg_opt, None) {
                Ok(_) => {
                    count += 1;
                }
                Err(err) => {
                    self.obj
                        .msg_err(format!("Failed to append '{name}' to chain"));
                    while count > 0 {
                        let last_idx = self.filters.len() - 1;
                        let _ = self.delete_filter_at(last_idx);
                        count -= 1;
                    }
                    return Err(err);
                }
            }
        }

        Ok(count)
    }

    /// Port of `filter_chain_ForEach` (`src/misc/filter_chain.c:446-457`).
    pub fn for_each<F>(&mut self, mut cb: F) -> VlcResult<()>
    where
        F: FnMut(&mut Filter) -> VlcResult<()>,
    {
        for chained in &mut self.filters {
            cb(&mut chained.filter)?;
        }
        Ok(())
    }

    /// Port of `filter_chain_IsEmpty` (`src/misc/filter_chain.c:459-462`).
    pub fn is_empty(&self) -> bool {
        self.filters.is_empty()
    }

    /// Port of `filter_chain_GetFmtOut` (`src/misc/filter_chain.c:464-473`).
    pub fn get_fmt_out(&self) -> &EsFormat {
        if let Some(last) = self.filters.last() {
            &last.filter.inner.fmt_out
        } else {
            &self.fmt_out
        }
    }

    /// Port of `filter_chain_GetVideoCtxOut` (`src/misc/filter_chain.c:475-485`).
    pub fn get_video_ctx_out(&self) -> Option<&Arc<VlcVideoContext>> {
        if let Some(last) = self.filters.last() {
            return last.filter.inner.vctx_out.as_ref();
        }
        debug_assert!(self.fmt_in.video.is_same_chroma(&self.fmt_out.video));
        self.vctx_in.as_ref()
    }

    fn run_single_chained_filter(&mut self, index: usize, pic: Picture) -> Option<Picture> {
        let is_last = index + 1 == self.filters.len();
        let owner_for_pos = self.build_filter_video_owner(is_last);

        let chained = &mut self.filters[index];
        let saved_owner = std::mem::replace(&mut chained.filter.inner.owner, owner_for_pos);

        let out_opt = if let Some(ops) = &mut chained.filter.ops {
            if let Some(filter_video) = &mut ops.filter_video {
                filter_video(&mut chained.filter.inner, pic)
            } else {
                Some(pic)
            }
        } else {
            Some(pic)
        };

        chained.filter.inner.owner = saved_owner;

        let mut out = out_opt?;
        if !chained.pending.is_empty() {
            chained.filter.inner.obj.msg_warn("dropping pictures");
            filter_delete_pictures(&mut chained.pending);
        }
        chained.pending = picture_get_and_reset_chain(&mut out);
        Some(out)
    }

    fn filter_picture_from(&mut self, start_idx: usize, mut pic: Picture) -> Option<Picture> {
        for i in start_idx..self.filters.len() {
            pic = self.run_single_chained_filter(i, pic)?;
        }
        Some(pic)
    }

    /// Port of `filter_chain_VideoFilter` (`src/misc/filter_chain.c:503-541`).
    pub fn video_filter(&mut self, pic: Option<Picture>) -> Option<Picture> {
        if let Some(p) = pic {
            if let Some(out) = self.filter_picture_from(0, p) {
                return Some(out);
            }
        }

        // Look backward in filters for a pending picture
        let len = self.filters.len();
        for b_idx in (0..len).rev() {
            let Some(p) = self.filters[b_idx].pending.pop_front() else {
                continue;
            };
            if let Some(out) = self.filter_picture_from(b_idx + 1, p) {
                return Some(out);
            }
        }

        None
    }

    /// Port of `filter_chain_VideoFlush` (`src/misc/filter_chain.c:543-554`).
    pub fn video_flush(&mut self) {
        for chained in &mut self.filters {
            filter_delete_pictures(&mut chained.pending);
            chained.filter.flush();
        }
    }

    /// Port of `filter_chain_MouseFilter` (`src/misc/filter_chain.c:556-579`).
    pub fn mouse_filter(&mut self, src: &VlcMouse) -> VlcResult<VlcMouse> {
        let mut current = *src;
        for chained in self.filters.iter_mut().rev() {
            if let Some(ops) = &mut chained.filter.ops {
                if let Some(mouse_cb) = &mut ops.video_mouse {
                    let old = chained.mouse;
                    let mut filtered = current;
                    chained.mouse = current;
                    mouse_cb(&mut chained.filter.inner, &mut filtered, &old)?;
                    current = filtered;
                }
            }
        }
        Ok(current)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn make_rgb_fmt(width: u32, height: u32) -> EsFormat {
        EsFormat::new_video(VlcFourcc::from_bytes(*b"RV32"), width, height)
    }

    #[test]
    fn config_chain_parses_options_and_chained_filters() {
        let (name1, cfg1, rest1) =
            config_chain_create("adjust{contrast=1.5, gamma=\"2.0\", flag}:invert");
        assert_eq!(name1, "adjust");
        assert_eq!(
            cfg1,
            vec![
                ConfigChainItem {
                    name: "contrast".into(),
                    value: Some("1.5".into())
                },
                ConfigChainItem {
                    name: "gamma".into(),
                    value: Some("2.0".into())
                },
                ConfigChainItem {
                    name: "flag".into(),
                    value: None
                },
            ]
        );
        assert_eq!(rest1, Some("invert"));

        let (name2, cfg2, rest2) = config_chain_create(rest1.unwrap());
        assert_eq!(name2, "invert");
        assert!(cfg2.is_empty());
        assert_eq!(rest2, None);
    }

    #[test]
    fn append_from_string_unwinds_on_failure_and_preserves_chain() {
        let mut reg = FilterRegistry::new();
        reg.register(FilterModuleEntry {
            object_name: "good".into(),
            short_name: "good".into(),
            capability: "video filter".into(),
            score: 100,
            shortcuts: vec![],
            open: Arc::new(|f| {
                f.ops = Some(FilterOperations::default());
                Ok(())
            }),
        });

        let mut chain = FilterChain::new_video(VlcObject::new("vout"), false, None);
        chain.set_registry(reg);
        let fmt = make_rgb_fmt(640, 480);
        chain.reset(&fmt, None, &fmt);

        assert_eq!(chain.append_from_string("good").unwrap(), 1);
        assert_eq!(chain.len(), 1);

        // Second filter "missing" fails -> must unwind "good" from this call, leaving prior 1
        let err = chain.append_from_string("good:missing").unwrap_err();
        assert!(matches!(err, VlcError::NotFound(_)));
        assert_eq!(chain.len(), 1);
    }

    #[test]
    fn video_filter_handles_multi_picture_pending_and_reverse_drain() {
        let mut reg = FilterRegistry::new();
        // Filter 0: doubles each input picture into 2 chained frames (pts, pts+10)
        reg.register(FilterModuleEntry {
            object_name: "doubler".into(),
            short_name: "doubler".into(),
            capability: "video filter".into(),
            score: 10,
            shortcuts: vec![],
            open: Arc::new(|f| {
                f.ops = Some(FilterOperations {
                    filter_video: Some(Box::new(|ctx, mut pic| {
                        let second = Picture::new_from_format(&ctx.fmt_out.video)
                            .with_pts(pic.pts + 10);
                        pic.append_chained(second);
                        Some(pic)
                    })),
                    ..Default::default()
                });
                Ok(())
            }),
        });
        // Filter 1: drops first picture it receives, passes subsequent ones with +1 pts
        reg.register(FilterModuleEntry {
            object_name: "drop_first".into(),
            short_name: "drop_first".into(),
            capability: "video filter".into(),
            score: 10,
            shortcuts: vec![],
            open: Arc::new(|f| {
                f.inner.sys = Some(Box::new(0usize));
                f.ops = Some(FilterOperations {
                    filter_video: Some(Box::new(|ctx, mut pic| {
                        let count = ctx.sys.as_mut().unwrap().downcast_mut::<usize>().unwrap();
                        *count += 1;
                        if *count == 1 {
                            None
                        } else {
                            pic.pts += 1;
                            Some(pic)
                        }
                    })),
                    ..Default::default()
                });
                Ok(())
            }),
        });

        let mut chain = FilterChain::new_video(VlcObject::new("vout"), false, None);
        chain.set_registry(reg);
        let fmt = make_rgb_fmt(320, 240);
        chain.reset(&fmt, None, &fmt);
        assert_eq!(chain.append_from_string("doubler:drop_first").unwrap(), 2);

        // Input pts=100 -> doubler outputs 100 and queues 110; drop_first drops 100;
        // video_filter automatically drains 110 from doubler's pending queue through drop_first -> 111!
        let in_pic = Picture::new_from_format(&fmt.video).with_pts(100);
        let out = chain.video_filter(Some(in_pic)).expect("expected drained picture");
        assert_eq!(out.pts, 111);
        assert!(chain.video_filter(None).is_none());
    }

    #[test]
    fn mouse_filter_propagates_reverse_and_flush_invokes_callbacks() {
        let flushed = Arc::new(AtomicUsize::new(0));
        let flushed_clone = Arc::clone(&flushed);

        let mut reg = FilterRegistry::new();
        // Filter 0: offsets x by +5
        reg.register(FilterModuleEntry {
            object_name: "shift_x".into(),
            short_name: "shift_x".into(),
            capability: "video filter".into(),
            score: 10,
            shortcuts: vec![],
            open: Arc::new(move |f| {
                let fc = Arc::clone(&flushed_clone);
                f.ops = Some(FilterOperations {
                    video_mouse: Some(Box::new(|_ctx, mouse, _old| {
                        mouse.x += 5;
                        Ok(())
                    })),
                    flush: Some(Box::new(move |_ctx| {
                        fc.fetch_add(1, Ordering::SeqCst);
                    })),
                    ..Default::default()
                });
                Ok(())
            }),
        });
        // Filter 1: scales coordinates by 2x
        reg.register(FilterModuleEntry {
            object_name: "scale2".into(),
            short_name: "scale2".into(),
            capability: "video filter".into(),
            score: 10,
            shortcuts: vec![],
            open: Arc::new(|f| {
                f.ops = Some(FilterOperations {
                    video_mouse: Some(Box::new(|_ctx, mouse, _old| {
                        mouse.x *= 2;
                        mouse.y *= 2;
                        Ok(())
                    })),
                    ..Default::default()
                });
                Ok(())
            }),
        });

        let mut chain = FilterChain::new_video(VlcObject::new("vout"), false, None);
        chain.set_registry(reg);
        let fmt = make_rgb_fmt(1280, 720);
        chain.reset(&fmt, None, &fmt);
        assert_eq!(chain.append_from_string("shift_x:scale2").unwrap(), 2);

        // Reverse order: scale2 (10*2=20, 4*2=8), then shift_x (20+5=25, 8)
        let mut src = VlcMouse::default();
        src.set_position(10, 4);
        src.set_pressed(MOUSE_BUTTON_LEFT);
        let mapped = chain.mouse_filter(&src).unwrap();
        assert_eq!(mapped.x, 25);
        assert_eq!(mapped.y, 8);
        assert!(mapped.is_pressed(MOUSE_BUTTON_LEFT));

        chain.video_flush();
        assert_eq!(flushed.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn allow_fmt_out_change_appends_chain_fallback_and_intermediate_owner() {
        let last_allocs = Arc::new(AtomicUsize::new(0));
        let last_allocs_clone = Arc::clone(&last_allocs);

        let mut reg = FilterRegistry::new();
        reg.register(FilterModuleEntry {
            object_name: "chain".into(),
            short_name: "chain".into(),
            capability: "video filter".into(),
            score: 0,
            shortcuts: vec![],
            open: Arc::new(|f| {
                f.ops = Some(FilterOperations {
                    filter_video: Some(Box::new(|ctx, pic| {
                        // Allocate intermediate/last picture via filter_NewPicture
                        let _out = ctx.new_picture()?;
                        Some(pic)
                    })),
                    ..Default::default()
                });
                Ok(())
            }),
        });

        let owner = FilterOwner {
            video: Some(FilterVideoCallbacks {
                buffer_new: Some(Arc::new(move |ctx| {
                    last_allocs_clone.fetch_add(1, Ordering::SeqCst);
                    Some(Picture::new_from_format(&ctx.fmt_out.video))
                })),
                hold_device: None,
            }),
        };

        let mut chain = FilterChain::new_video(VlcObject::new("vout"), true, Some(owner));
        chain.set_registry(reg);
        let fmt = make_rgb_fmt(100, 100);
        chain.reset(&fmt, None, &fmt);

        // Requesting "nonexistent" with allow_fmt_out_change=true tries "nonexistent,chain"
        // and falls back to "chain"!
        chain.append_filter(Some("nonexistent"), None, None).unwrap();
        chain.append_filter(Some("nonexistent"), None, None).unwrap();
        assert_eq!(chain.len(), 2);

        let pic = Picture::new_from_format(&fmt.video).with_pts(VLC_TICK_0);
        assert!(chain.video_filter(Some(pic)).is_some());
        // Only the last filter in the chain should call the parent owner's buffer_new!
        assert_eq!(last_allocs.load(Ordering::SeqCst), 1);
    }
}
