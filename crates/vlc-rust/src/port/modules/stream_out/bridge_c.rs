//! Pure-Rust port of `videolan/vlc` `modules/stream_out/bridge.c`.
//!
//! Upstream provenance: `modules/stream_out/bridge.c`
//! Copyright (C) 2005-2008 VLC authors and VideoLAN
//! Authors: Christophe Massiot, Antoine Cellerier
//! License: LGPL-2.1-or-later (per upstream VLC `modules/stream_out/bridge.c`).
//!
//! Provides the `bridge-out` and `bridge-in` stream output modules for
//! bridging elementary streams between independent sout chains (such as VLM
//! instances), including timestamp delay/drop filtering, ES ID offsetting,
//! and optional placeholder stream fallback with I-frame switching.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use crate::prelude::*;

/// Module shortname (`set_shortname`).
pub const MODULE_SHORTNAME: &str = "Bridge";
/// Module description (`set_description`).
pub const MODULE_DESCRIPTION: &str = "Bridge stream output";

/// Option prefix for `bridge-out` (`SOUT_CFG_PREFIX_OUT`).
pub const SOUT_CFG_PREFIX_OUT: &str = "sout-bridge-out-";
/// Option prefix for `bridge-in` (`SOUT_CFG_PREFIX_IN`).
pub const SOUT_CFG_PREFIX_IN: &str = "sout-bridge-in-";

/// Supported `bridge-out` option names (`ppsz_sout_options_out`).
pub const SOUT_OPTIONS_OUT: &[&str] = &["id", "in-name"];

/// Supported `bridge-in` option names (`ppsz_sout_options_in`).
pub const SOUT_OPTIONS_IN: &[&str] = &[
    "delay",
    "id-offset",
    "name",
    "placeholder",
    "placeholder-delay",
    "placeholder-switch-on-iframe",
];

pub const ID_TEXT: &str = "ID";
pub const ID_LONGTEXT: &str =
    "String identifier for this elementary stream. This will be used to \"find\" this stream later.";

pub const DEST_TEXT: &str = "Destination bridge-in name";
pub const DEST_LONGTEXT: &str =
    "Name of the destination bridge-in. If you do not need more than one bridge-in at a time, you can discard this option.";

pub const DELAY_TEXT: &str = "Delay";
pub const DELAY_LONGTEXT: &str =
    "Pictures coming from the picture video outputs will be delayed according to this value (in milliseconds, should be >= 100 ms). For high values, you will need to raise caching values.";

pub const ID_OFFSET_TEXT: &str = "ID Offset";
pub const ID_OFFSET_LONGTEXT: &str =
    "Offset to add to the stream IDs specified in bridge_out to obtain the stream IDs bridge_in will register.";

pub const NAME_TEXT: &str = "Name of current instance";
pub const NAME_LONGTEXT: &str =
    "Name of this bridge-in instance. If you do not need more than one bridge-in at a time, you can discard this option.";

pub const PLACEHOLDER_TEXT: &str = "Fallback to placeholder stream when out of data";
pub const PLACEHOLDER_LONGTEXT: &str =
    "If set to true, the bridge will discard all input elementary streams except if it doesn't receive data from another bridge-in. This can be used to configure a place holder stream when the real source breaks. Source and placeholder streams should have the same format.";

pub const PLACEHOLDER_DELAY_TEXT: &str = "Placeholder delay";
pub const PLACEHOLDER_DELAY_LONGTEXT: &str = "Delay (in ms) before the placeholder kicks in.";

pub const PLACEHOLDER_IFRAME_TEXT: &str = "Wait for I frame before toggling placeholder";
pub const PLACEHOLDER_IFRAME_LONGTEXT: &str =
    "If enabled, switching between the placeholder and the normal stream will only occur on I frames. This will remove artifacts on stream switching at the expense of a slightly longer delay, depending on the frequence of I frames in the streams.";

/// Intra-frame flag (`VLC_FRAME_FLAG_TYPE_I` / `BLOCK_FLAG_TYPE_I`).
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;

/// Default bridge instance name (`"default"`).
pub const DEFAULT_BRIDGE_NAME: &str = "default";
/// Default ID offset added by `bridge-in` (`8192`).
pub const DEFAULT_ID_OFFSET: i32 = 8192;
/// Default placeholder delay in milliseconds (`200`).
pub const DEFAULT_PLACEHOLDER_DELAY_MS: i64 = 200;

/// Prefix for shared bridge variable names (`"bridge-struct-%s"`).
pub const BRIDGE_STRUCT_PREFIX: &str = "bridge-struct-";

/// Formats the internal bridge registry key (`"bridge-struct-{name}"`).
pub fn bridge_struct_name(name: &str) -> String {
    format!("{BRIDGE_STRUCT_PREFIX}{name}")
}

/// Monotonic VLC tick helper (`vlc_tick_now`), anchored above `CLOCK_FREQ`
/// so initial placeholder timestamps (`VLC_TICK_INVALID == 0`) always precede
/// live timestamps.
pub fn vlc_tick_now() -> VlcTick {
    static START: OnceLock<Instant> = OnceLock::new();
    let start = START.get_or_init(Instant::now);
    let elapsed_us = start.elapsed().as_micros().min(i64::MAX as u128) as i64;
    CLOCK_FREQ.saturating_add(elapsed_us)
}

/// Elementary stream format descriptor (`es_format_t` subset needed by `bridge`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub priority: i32,
    pub bitrate: i32,
    pub profile: i32,
    pub level: i32,
    pub meta: VlcMeta,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            cat: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            id: -1,
            group: 0,
            priority: 0,
            bitrate: 0,
            profile: -1,
            level: -1,
            meta: VlcMeta::new(),
        }
    }
}

impl EsFormat {
    pub fn new(cat: EsCategory, codec: VlcFourcc, id: i32) -> Self {
        Self {
            cat,
            codec,
            id,
            ..Self::default()
        }
    }
}

/// Stream output control queries (`sout_stream_query_e` subset used by `bridge`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SoutStreamControl {
    IsSynchronous,
}

/// Common control handler (`ControlCommon`).
pub fn control_common(query: SoutStreamControl) -> VlcResult<VlcValue> {
    match query {
        SoutStreamControl::IsSynchronous => Ok(VlcValue::Bool(true)),
    }
}

/// Downstream sout chain interface (`p_stream->p_next` operations).
pub trait SoutStreamNext {
    fn add(&mut self, fmt: &EsFormat, es_id: &str) -> Option<u64>;
    fn del(&mut self, id: u64);
    fn send(&mut self, id: u64, frames: Vec<VlcFrame>) -> VlcResult<()>;
}

/// Bridged elementary stream slot (`bridged_es_t`).
#[derive(Debug, Clone)]
pub struct BridgedEs {
    pub fmt: EsFormat,
    pub blocks: VecDeque<VlcFrame>,
    pub empty: bool,
    pub es_id: Option<String>,
    /// Downstream ID registered by `bridge-in`.
    pub downstream_id: Option<u64>,
    /// DTS of the last packet forwarded by `bridge-in`.
    pub last: VlcTick,
    pub changed: bool,
}

impl Default for BridgedEs {
    fn default() -> Self {
        Self {
            fmt: EsFormat::default(),
            blocks: VecDeque::new(),
            empty: true,
            es_id: None,
            downstream_id: None,
            last: VLC_TICK_INVALID,
            changed: false,
        }
    }
}

/// Shared bridge container holding all bridged elementary streams (`bridge_t`).
#[derive(Debug, Default)]
pub struct BridgeState {
    pub es: Vec<BridgedEs>,
}

/// Thread-safe registry mapping `"bridge-struct-<name>"` to `BridgeState`
/// (replaces `vlc_mutex_t lock` + `var_GetAddress`/`var_Destroy` on `libvlc`).
#[derive(Debug, Default)]
pub struct BridgeRegistry {
    bridges: Mutex<HashMap<String, BridgeState>>,
}

impl BridgeRegistry {
    /// Creates an isolated bridge registry (useful for independent pipelines or tests).
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Returns the process-wide shared bridge registry.
    pub fn global() -> &'static Arc<Self> {
        static GLOBAL: OnceLock<Arc<BridgeRegistry>> = OnceLock::new();
        GLOBAL.get_or_init(|| Arc::new(BridgeRegistry::default()))
    }

    /// Returns the number of registered bridge instances.
    pub fn bridge_count(&self) -> usize {
        self.bridges.lock().map(|g| g.len()).unwrap_or(0)
    }

    /// Returns whether a named bridge (`bridge-struct-<name>`) currently exists.
    pub fn contains(&self, struct_name: &str) -> bool {
        self.bridges
            .lock()
            .map(|g| g.contains_key(struct_name))
            .unwrap_or(false)
    }
}

/// Configuration for `bridge-out`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeOutConfig {
    /// Optional explicit stream ID (`sout-bridge-out-id`).
    pub new_id: Option<String>,
    /// Destination `bridge-in` instance name (`sout-bridge-out-in-name`).
    pub in_name: String,
}

impl Default for BridgeOutConfig {
    fn default() -> Self {
        Self {
            new_id: None,
            in_name: DEFAULT_BRIDGE_NAME.to_string(),
        }
    }
}

impl BridgeOutConfig {
    /// Parses `bridge-out` options (accepts bare or `sout-bridge-out-` prefixed keys).
    pub fn from_options<'a, I>(options: I) -> VlcResult<Self>
    where
        I: IntoIterator<Item = (&'a str, &'a VlcValue)>,
    {
        let mut cfg = Self::default();
        for (raw_key, val) in options {
            let key = raw_key.strip_prefix(SOUT_CFG_PREFIX_OUT).unwrap_or(raw_key);
            match key {
                "id" => match val {
                    VlcValue::String(s) => {
                        cfg.new_id = if s.is_empty() { None } else { Some(s.clone()) };
                    }
                    VlcValue::Void => cfg.new_id = None,
                    _ => return Err(VlcError::BadVar),
                },
                "in-name" => match val {
                    VlcValue::String(s) => {
                        cfg.in_name = if s.is_empty() {
                            DEFAULT_BRIDGE_NAME.to_string()
                        } else {
                            s.clone()
                        };
                    }
                    _ => return Err(VlcError::BadVar),
                },
                _ => {
                    return Err(VlcError::InvalidArg(format!(
                        "unknown bridge-out option: {raw_key}"
                    )));
                }
            }
        }
        Ok(cfg)
    }
}

/// Token returned by `BridgeOut::add` and passed to `del` / `send`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct BridgeOutId {
    owner_id: u64,
    slot: usize,
}

/// `bridge-out` stream output instance (`out_sout_stream_sys_t`).
#[derive(Debug)]
pub struct BridgeOut {
    owner_id: u64,
    slot: Option<usize>,
    new_id: Option<String>,
    inited: bool,
    struct_name: String,
    registry: Arc<BridgeRegistry>,
}

fn next_owner_id() -> u64 {
    static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

impl BridgeOut {
    /// Opens a `bridge-out` instance backed by the global registry (`OpenOut`).
    pub fn open(config: BridgeOutConfig) -> Self {
        Self::open_with_registry(config, Arc::clone(BridgeRegistry::global()))
    }

    /// Opens a `bridge-out` instance backed by an explicit registry.
    pub fn open_with_registry(config: BridgeOutConfig, registry: Arc<BridgeRegistry>) -> Self {
        Self {
            owner_id: next_owner_id(),
            slot: None,
            new_id: config.new_id.filter(|s| !s.is_empty()),
            inited: false,
            struct_name: bridge_struct_name(&config.in_name),
            registry,
        }
    }

    pub fn struct_name(&self) -> &str {
        &self.struct_name
    }

    pub fn is_inited(&self) -> bool {
        self.inited
    }

    /// Registers an elementary stream on this `bridge-out` (`AddOut`).
    /// Upstream `bridge-out` accepts at most 1 elementary stream at a time.
    pub fn add(&mut self, fmt: &EsFormat, es_id: &str) -> VlcResult<BridgeOutId> {
        if self.inited {
            return Err(VlcError::Generic(
                "bridge-out can only handle 1 es at a time.".to_string(),
            ));
        }
        self.inited = true;

        let mut bridges = self
            .registry
            .bridges
            .lock()
            .map_err(|_| VlcError::Generic("bridge registry lock poisoned".to_string()))?;

        let bridge = bridges.entry(self.struct_name.clone()).or_default();

        let pos = bridge
            .es
            .iter()
            .position(|slot| slot.empty && !slot.changed)
            .unwrap_or(bridge.es.len());

        let bridged_es_id = match &self.new_id {
            Some(id) => id.clone(),
            None => format!("{}/{}/{}", es_id, self.struct_name, pos),
        };

        if pos == bridge.es.len() {
            bridge.es.push(BridgedEs::default());
        }

        let slot = &mut bridge.es[pos];
        slot.fmt = fmt.clone();
        slot.es_id = Some(bridged_es_id);
        slot.blocks.clear();
        slot.empty = false;
        slot.downstream_id = None;
        slot.last = VLC_TICK_INVALID;
        slot.changed = true;

        self.slot = Some(pos);
        Ok(BridgeOutId {
            owner_id: self.owner_id,
            slot: pos,
        })
    }

    /// Removes the elementary stream from this `bridge-out` (`DelOut`).
    pub fn del(&mut self, _id: BridgeOutId) {
        if !self.inited {
            return;
        }
        if let Some(pos) = self.slot.take() {
            if let Ok(mut bridges) = self.registry.bridges.lock() {
                if let Some(bridge) = bridges.get_mut(&self.struct_name) {
                    if let Some(slot) = bridge.es.get_mut(pos) {
                        slot.empty = true;
                        slot.blocks.clear();
                        slot.es_id = None;
                        // Only keep `changed = true` when bridge-in still has a downstream
                        // ES to delete; otherwise the slot can be reused immediately.
                        slot.changed = slot.downstream_id.is_some();
                    }
                }
            }
        }
        self.inited = false;
    }

    /// Appends frames to the bridged stream queue (`SendOut`).
    pub fn send(&mut self, id: BridgeOutId, frames: Vec<VlcFrame>) -> VlcResult<()> {
        if !self.inited || id.owner_id != self.owner_id || self.slot != Some(id.slot) {
            return Ok(());
        }

        let mut bridges = self
            .registry
            .bridges
            .lock()
            .map_err(|_| VlcError::Generic("bridge registry lock poisoned".to_string()))?;

        if let Some(bridge) = bridges.get_mut(&self.struct_name) {
            if let Some(slot) = bridge.es.get_mut(id.slot) {
                slot.blocks.extend(frames);
            }
        }
        Ok(())
    }

    /// Handles `sout_stream_t::control` (`ControlCommon`).
    pub fn control(&self, query: SoutStreamControl) -> VlcResult<VlcValue> {
        control_common(query)
    }
}

/// Placeholder switching state (`enum { placeholder_on, placeholder_off }`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PlaceholderState {
    On,
    Off,
}

/// Configuration for `bridge-in`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeInConfig {
    /// Offset added to bridged ES IDs (`sout-bridge-in-id-offset`).
    pub id_offset: i32,
    /// Delay applied to bridged packets (`sout-bridge-in-delay`, in `VlcTick`).
    pub delay: VlcTick,
    /// Instance name (`sout-bridge-in-name`).
    pub name: String,
    /// Enable placeholder fallback (`sout-bridge-in-placeholder`).
    pub placeholder: bool,
    /// Delay before placeholder kicks in (`sout-bridge-in-placeholder-delay`, in `VlcTick`).
    pub placeholder_delay: VlcTick,
    /// Switch between placeholder and bridged stream only on I-frames.
    pub placeholder_switch_on_iframe: bool,
}

impl Default for BridgeInConfig {
    fn default() -> Self {
        Self {
            id_offset: DEFAULT_ID_OFFSET,
            delay: 0,
            name: DEFAULT_BRIDGE_NAME.to_string(),
            placeholder: false,
            placeholder_delay: vlc_tick_from_ms(DEFAULT_PLACEHOLDER_DELAY_MS),
            placeholder_switch_on_iframe: true,
        }
    }
}

impl BridgeInConfig {
    /// Parses `bridge-in` options (accepts bare or `sout-bridge-in-` prefixed keys).
    pub fn from_options<'a, I>(options: I) -> VlcResult<Self>
    where
        I: IntoIterator<Item = (&'a str, &'a VlcValue)>,
    {
        let mut cfg = Self::default();
        for (raw_key, val) in options {
            let key = raw_key.strip_prefix(SOUT_CFG_PREFIX_IN).unwrap_or(raw_key);
            match key {
                "id-offset" => match val {
                    VlcValue::Int(v) => cfg.id_offset = *v as i32,
                    _ => return Err(VlcError::BadVar),
                },
                "delay" => match val {
                    VlcValue::Int(ms) => cfg.delay = vlc_tick_from_ms(*ms),
                    _ => return Err(VlcError::BadVar),
                },
                "name" => match val {
                    VlcValue::String(s) => {
                        cfg.name = if s.is_empty() {
                            DEFAULT_BRIDGE_NAME.to_string()
                        } else {
                            s.clone()
                        };
                    }
                    _ => return Err(VlcError::BadVar),
                },
                "placeholder" => match val {
                    VlcValue::Bool(b) => cfg.placeholder = *b,
                    _ => return Err(VlcError::BadVar),
                },
                "placeholder-delay" => match val {
                    VlcValue::Int(ms) => cfg.placeholder_delay = vlc_tick_from_ms(*ms),
                    _ => return Err(VlcError::BadVar),
                },
                "placeholder-switch-on-iframe" => match val {
                    VlcValue::Bool(b) => cfg.placeholder_switch_on_iframe = *b,
                    _ => return Err(VlcError::BadVar),
                },
                _ => {
                    return Err(VlcError::InvalidArg(format!(
                        "unknown bridge-in option: {raw_key}"
                    )));
                }
            }
        }
        Ok(cfg)
    }
}

/// Stream ID handle for `bridge-in` (`sout_stream_id_sys_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct BridgeInStreamId {
    pub downstream_id: u64,
    pub cat: EsCategory,
}

/// `bridge-in` stream output filter instance (`in_sout_stream_sys_t`).
#[derive(Debug)]
pub struct BridgeIn {
    id_offset: i32,
    delay: VlcTick,
    struct_name: String,
    placeholder: bool,
    switch_on_iframe: bool,
    state: PlaceholderState,
    placeholder_delay: VlcTick,
    id_video: Option<u64>,
    last_video: VlcTick,
    id_audio: Option<u64>,
    last_audio: VlcTick,
    registry: Arc<BridgeRegistry>,
}

impl BridgeIn {
    /// Opens a `bridge-in` instance backed by the global registry (`OpenIn`).
    pub fn open(config: BridgeInConfig) -> Self {
        Self::open_with_registry(config, Arc::clone(BridgeRegistry::global()))
    }

    /// Opens a `bridge-in` instance backed by an explicit registry.
    pub fn open_with_registry(config: BridgeInConfig, registry: Arc<BridgeRegistry>) -> Self {
        Self {
            id_offset: config.id_offset,
            delay: config.delay,
            struct_name: bridge_struct_name(&config.name),
            placeholder: config.placeholder,
            switch_on_iframe: config.placeholder_switch_on_iframe,
            state: PlaceholderState::On,
            placeholder_delay: config.placeholder_delay,
            id_video: None,
            last_video: VLC_TICK_INVALID,
            id_audio: None,
            last_audio: VLC_TICK_INVALID,
            registry,
        }
    }

    pub fn struct_name(&self) -> &str {
        &self.struct_name
    }

    pub fn placeholder_state(&self) -> PlaceholderState {
        self.state
    }

    /// Adds a local elementary stream to `bridge-in` (`AddIn`).
    pub fn add(
        &mut self,
        next: &mut impl SoutStreamNext,
        fmt: &EsFormat,
        es_id: &str,
    ) -> Option<BridgeInStreamId> {
        let downstream_id = next.add(fmt, es_id)?;
        if self.placeholder {
            match fmt.cat {
                EsCategory::Video => {
                    self.id_video = Some(downstream_id);
                }
                EsCategory::Audio => {
                    self.id_audio = Some(downstream_id);
                }
                _ => {}
            }
        }
        Some(BridgeInStreamId {
            downstream_id,
            cat: fmt.cat,
        })
    }

    /// Removes a local elementary stream from `bridge-in` (`DelIn`).
    pub fn del(&mut self, next: &mut impl SoutStreamNext, id: BridgeInStreamId) {
        if self.id_video == Some(id.downstream_id) {
            self.id_video = None;
        }
        if self.id_audio == Some(id.downstream_id) {
            self.id_audio = None;
        }
        next.del(id.downstream_id);
    }

    /// Processes a packet on the local ES and drains/bridges any queued streams
    /// using `vlc_tick_now()` (`SendIn`).
    pub fn send(
        &mut self,
        next: &mut impl SoutStreamNext,
        id: &BridgeInStreamId,
        frame: VlcFrame,
    ) -> VlcResult<()> {
        self.send_at(next, id, frame, vlc_tick_now())
    }

    /// Deterministic variant of `SendIn` taking an explicit current tick `now`.
    pub fn send_at(
        &mut self,
        next: &mut impl SoutStreamNext,
        id: &BridgeInStreamId,
        frame: VlcFrame,
        now: VlcTick,
    ) -> VlcResult<()> {
        let mut local_frame = Some(frame);

        // First forward the packet for our own ES when not in placeholder mode.
        if !self.placeholder {
            if let Some(f) = local_frame.take() {
                next.send(id.downstream_id, vec![f])?;
            }
        }

        // Then check all bridged streams under the shared lock.
        let mut bridges = self
            .registry
            .bridges
            .lock()
            .map_err(|_| VlcError::Generic("bridge registry lock poisoned".to_string()))?;

        let mut remove_bridge = false;
        if let Some(bridge) = bridges.get_mut(&self.struct_name) {
            let mut no_es = true;

            for es in &mut bridge.es {
                if !es.empty {
                    no_es = false;
                }

                // Drop expired or out-of-order frames from the head of the queue.
                while let Some(front) = es.blocks.front() {
                    let delayed_dts = front.dts.saturating_add(self.delay);
                    if delayed_dts < now || delayed_dts < es.last {
                        es.blocks.pop_front();
                    } else {
                        break;
                    }
                }

                if es.changed {
                    if es.empty {
                        if let Some(did) = es.downstream_id.take() {
                            next.del(did);
                        } else {
                            continue;
                        }
                    } else {
                        // We need at least two packets to enter the mux.
                        if es.blocks.len() < 2 {
                            continue;
                        }

                        es.fmt.id = es.fmt.id.saturating_add(self.id_offset);
                        if !self.placeholder {
                            let es_id_str = es.es_id.as_deref().unwrap_or("");
                            es.downstream_id = next.add(&es.fmt, es_id_str);
                        }
                    }
                }
                es.changed = false;

                if es.empty {
                    continue;
                }

                if es.blocks.is_empty() {
                    if let Some(did) = es.downstream_id {
                        if es.last < now {
                            if !self.placeholder {
                                next.del(did);
                            }
                            es.fmt.id = es.fmt.id.saturating_sub(self.id_offset);
                            es.changed = true;
                            es.downstream_id = None;
                        }
                    }
                    continue;
                }

                if es.downstream_id.is_some() || self.placeholder {
                    for blk in &mut es.blocks {
                        es.last = blk.dts;
                        blk.pts = blk.pts.saturating_add(self.delay);
                        blk.dts = blk.dts.saturating_add(self.delay);
                    }

                    let blocks: Vec<VlcFrame> = es.blocks.drain(..).collect();
                    if self.placeholder {
                        match es.fmt.cat {
                            EsCategory::Video => {
                                self.last_video = now;
                                if let Some(newid) = self.id_video {
                                    let first_is_iframe = blocks
                                        .first()
                                        .is_some_and(|b| (b.flags & BLOCK_FLAG_TYPE_I) != 0);
                                    if !self.switch_on_iframe
                                        || self.state == PlaceholderState::Off
                                        || first_is_iframe
                                    {
                                        next.send(newid, blocks)?;
                                        self.state = PlaceholderState::Off;
                                    }
                                }
                            }
                            EsCategory::Audio => {
                                if let Some(newid) = self.id_audio {
                                    self.last_audio = now;
                                    next.send(newid, blocks)?;
                                }
                            }
                            _ => {
                                if let Some(target_id) = es.downstream_id {
                                    next.send(target_id, blocks)?;
                                }
                            }
                        }
                    } else if let Some(did) = es.downstream_id {
                        next.send(did, blocks)?;
                    }
                } else {
                    es.blocks.clear();
                }
            }

            if no_es {
                remove_bridge = true;
            }
        }

        if remove_bridge {
            bridges.remove(&self.struct_name);
        }

        if self.placeholder {
            if let Some(f) = local_frame.take() {
                match id.cat {
                    EsCategory::Video => {
                        let timed_out =
                            self.last_video.saturating_add(self.placeholder_delay) < now;
                        let can_switch =
                            !self.switch_on_iframe || (f.flags & BLOCK_FLAG_TYPE_I) != 0;
                        if (timed_out && can_switch) || self.state == PlaceholderState::On {
                            next.send(id.downstream_id, vec![f])?;
                            self.state = PlaceholderState::On;
                        }
                    }
                    EsCategory::Audio => {
                        if self.last_audio.saturating_add(self.placeholder_delay) < now {
                            next.send(id.downstream_id, vec![f])?;
                        }
                    }
                    _ => {
                        // FIXME: placeholder subs anyone?
                    }
                }
            }
        }

        Ok(())
    }

    /// Handles `sout_stream_t::control` (`ControlCommon`).
    pub fn control(&self, query: SoutStreamControl) -> VlcResult<VlcValue> {
        control_common(query)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockSoutNext {
        next_id: u64,
        added: Vec<(u64, EsFormat, String)>,
        deleted: Vec<u64>,
        sent: Vec<(u64, Vec<VlcFrame>)>,
    }

    impl SoutStreamNext for MockSoutNext {
        fn add(&mut self, fmt: &EsFormat, es_id: &str) -> Option<u64> {
            self.next_id += 1;
            self.added.push((self.next_id, fmt.clone(), es_id.to_string()));
            Some(self.next_id)
        }

        fn del(&mut self, id: u64) {
            self.deleted.push(id);
        }

        fn send(&mut self, id: u64, frames: Vec<VlcFrame>) -> VlcResult<()> {
            self.sent.push((id, frames));
            Ok(())
        }
    }

    fn make_frame(pts: VlcTick, dts: VlcTick, flags: u32, tag: u8) -> VlcFrame {
        let mut f = VlcFrame::new(vec![tag]);
        f.pts = pts;
        f.dts = dts;
        f.flags = flags;
        f
    }

    #[test]
    fn config_parsing_and_defaults() {
        let out_cfg = BridgeOutConfig::from_options([
            ("sout-bridge-out-id", &VlcValue::String("cam1".to_string())),
            ("in-name", &VlcValue::String("mixer".to_string())),
        ])
        .unwrap();
        assert_eq!(out_cfg.new_id.as_deref(), Some("cam1"));
        assert_eq!(out_cfg.in_name, "mixer");

        let in_cfg = BridgeInConfig::from_options([
            ("sout-bridge-in-delay", &VlcValue::Int(150)),
            ("id-offset", &VlcValue::Int(4096)),
            ("name", &VlcValue::String("mixer".to_string())),
            ("placeholder", &VlcValue::Bool(true)),
            ("placeholder-delay", &VlcValue::Int(300)),
            ("placeholder-switch-on-iframe", &VlcValue::Bool(false)),
        ])
        .unwrap();
        assert_eq!(in_cfg.delay, vlc_tick_from_ms(150));
        assert_eq!(in_cfg.id_offset, 4096);
        assert_eq!(in_cfg.name, "mixer");
        assert!(in_cfg.placeholder);
        assert_eq!(in_cfg.placeholder_delay, vlc_tick_from_ms(300));
        assert!(!in_cfg.placeholder_switch_on_iframe);
        assert_eq!(
            control_common(SoutStreamControl::IsSynchronous),
            Ok(VlcValue::Bool(true))
        );
    }

    #[test]
    fn bridge_out_single_es_limit_and_id_format() {
        let reg = BridgeRegistry::new();
        let mut out = BridgeOut::open_with_registry(
            BridgeOutConfig {
                new_id: None,
                in_name: "room1".to_string(),
            },
            Arc::clone(&reg),
        );
        let fmt = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"), 7);
        let id = out.add(&fmt, "video/0").unwrap();
        assert!(out.is_inited());
        assert!(out.add(&fmt, "video/1").is_err());

        out.del(id);
        assert!(!out.is_inited());
        let id2 = out.add(&fmt, "video/1").unwrap();
        assert_eq!(id2.slot, 0);
    }

    #[test]
    fn bridge_in_waits_for_two_packets_applies_offset_and_delay_and_cleans_up() {
        let reg = BridgeRegistry::new();
        let mut out = BridgeOut::open_with_registry(BridgeOutConfig::default(), Arc::clone(&reg));
        let mut bin = BridgeIn::open_with_registry(
            BridgeInConfig {
                id_offset: 1000,
                delay: vlc_tick_from_ms(100),
                ..BridgeInConfig::default()
            },
            Arc::clone(&reg),
        );
        let mut next = MockSoutNext::default();

        let local_fmt = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"), 1);
        let local_id = bin.add(&mut next, &local_fmt, "audio/0").unwrap();

        let bridged_fmt = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"), 5);
        let out_id = out.add(&bridged_fmt, "video/0").unwrap();

        // Only 1 bridged packet: must not register downstream yet.
        out.send(out_id, vec![make_frame(2_000_000, 2_000_000, 0, 1)])
            .unwrap();
        bin.send_at(&mut next, &local_id, make_frame(1_000_000, 1_000_000, 0, 9), 1_000_000)
            .unwrap();
        assert_eq!(next.added.len(), 1);

        // Second bridged packet arrives: downstream ES added with id = 5 + 1000,
        // and both packets forwarded with +100ms delay.
        out.send(out_id, vec![make_frame(2_033_000, 2_033_000, 0, 2)])
            .unwrap();
        bin.send_at(&mut next, &local_id, make_frame(1_033_000, 1_033_000, 0, 9), 1_033_000)
            .unwrap();
        assert_eq!(next.added.len(), 2);
        assert_eq!(next.added[1].1.id, 1005);
        assert_eq!(next.added[1].2, "video/0/bridge-struct-default/0");

        let bridged_sent: Vec<&VlcFrame> = next
            .sent
            .iter()
            .filter(|(sid, _)| *sid == next.added[1].0)
            .flat_map(|(_, fs)| fs.iter())
            .collect();
        assert_eq!(bridged_sent.len(), 2);
        assert_eq!(bridged_sent[0].dts, 2_000_000 + vlc_tick_from_ms(100));
        assert_eq!(bridged_sent[1].pts, 2_033_000 + vlc_tick_from_ms(100));

        // Removing bridge-out and ticking bridge-in deletes downstream ES and removes bridge.
        out.del(out_id);
        bin.send_at(&mut next, &local_id, make_frame(3_000_000, 3_000_000, 0, 9), 3_000_000)
            .unwrap();
        assert_eq!(next.deleted, vec![next.added[1].0]);
        assert!(!reg.contains(bin.struct_name()));
    }

    #[test]
    fn bridge_in_placeholder_switches_on_iframe_and_falls_back_after_delay() {
        let reg = BridgeRegistry::new();
        let mut out = BridgeOut::open_with_registry(BridgeOutConfig::default(), Arc::clone(&reg));
        let mut bin = BridgeIn::open_with_registry(
            BridgeInConfig {
                placeholder: true,
                placeholder_delay: vlc_tick_from_ms(200),
                placeholder_switch_on_iframe: true,
                ..BridgeInConfig::default()
            },
            Arc::clone(&reg),
        );
        let mut next = MockSoutNext::default();

        let ph_video = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"), 1);
        let ph_id = bin.add(&mut next, &ph_video, "ph/0").unwrap();
        assert_eq!(bin.placeholder_state(), PlaceholderState::On);

        let src_video = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"), 2);
        let out_id = out.add(&src_video, "src/0").unwrap();

        // Queue 2 non-I-frames: placeholder stays On while waiting for an I-frame.
        out.send(
            out_id,
            vec![
                make_frame(5_000_000, 5_000_000, 0, 10),
                make_frame(5_033_000, 5_033_000, 0, 11),
            ],
        )
        .unwrap();
        bin.send_at(&mut next, &ph_id, make_frame(1_000_000, 1_000_000, 0, 1), 1_000_000)
            .unwrap();
        assert_eq!(bin.placeholder_state(), PlaceholderState::On);
        // Only the placeholder frame was forwarded.
        assert_eq!(next.sent.len(), 1);
        assert_eq!(next.sent[0].1[0].data, vec![1]);

        // Send an I-frame on bridged stream -> switches placeholder Off.
        out.send(
            out_id,
            vec![make_frame(5_066_000, 5_066_000, BLOCK_FLAG_TYPE_I, 12)],
        )
        .unwrap();
        bin.send_at(&mut next, &ph_id, make_frame(1_066_000, 1_066_000, 0, 2), 1_066_000)
            .unwrap();
        assert_eq!(bin.placeholder_state(), PlaceholderState::Off);
        assert_eq!(next.sent.last().unwrap().1[0].data, vec![12]);

        // After placeholder_delay (200ms) with no bridged video, a placeholder I-frame restores On.
        let later = 1_066_000 + vlc_tick_from_ms(250);
        bin.send_at(&mut next, &ph_id, make_frame(later, later, BLOCK_FLAG_TYPE_I, 3), later)
            .unwrap();
        assert_eq!(bin.placeholder_state(), PlaceholderState::On);
        assert_eq!(next.sent.last().unwrap().1[0].data, vec![3]);
    }
}
