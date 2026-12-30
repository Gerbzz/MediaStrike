//! Pure-Rust port of `videolan/vlc` `modules/spu/mosaic.h`.
//!
//! Upstream provenance:
//! - File: `modules/spu/mosaic.h` (~47 LOC)
//! - Copyright (C) 2004-2008 VLC authors and VideoLAN
//! - Authors: Antoine Cellerier <dionoea@videolan.org>,
//!            Christophe Massiot <massiot@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Defines the shared mosaic bridge structures (`BridgedEs` / `bridged_es_t`,
//! `Bridge` / `bridge_t`) and the instance-level lookup helper (`get_bridge` /
//! `GetBridge`) used to pass decoded pictures and placement metadata between
//! `stream_out_bridge` and the `mosaic` SPU/video sub-filter.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Name of the VLC instance variable holding the shared mosaic bridge struct
/// (`"mosaic-struct"` in upstream `GetBridge`).
pub const MOSAIC_BRIDGE_VAR: &str = "mosaic-struct";

/// Default alpha opacity for a bridged elementary stream (fully opaque: 255).
pub const DEFAULT_BRIDGE_ALPHA: i32 = 255;

/// Minimal self-contained elementary stream format (`es_format_t`) used by
/// [`BridgedEs`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub sar: VlcRational,
    pub frame_rate: VlcRational,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            id: -1,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::new(0, 1),
        }
    }
}

impl EsFormat {
    /// Creates a new video elementary stream format with the given chroma and
    /// dimensions.
    pub fn new_video(codec: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            category: EsCategory::Video,
            codec,
            width,
            height,
            visible_width: width,
            visible_height: height,
            ..Self::default()
        }
    }
}

/// Self-contained picture payload held inside a [`PictureChain`]
/// (`picture_t` / `vlc_picture_chain_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct MosaicPicture {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub date: VlcTick,
    pub planes: Vec<Vec<u8>>,
    pub force_display: bool,
}

impl MosaicPicture {
    /// Creates a new picture at the given presentation timestamp.
    pub fn new(chroma: VlcFourcc, width: u32, height: u32, date: VlcTick) -> Self {
        Self {
            chroma,
            width,
            height,
            date,
            planes: Vec::new(),
            force_display: false,
        }
    }

    /// Creates a picture backed by explicit plane buffers.
    pub fn with_planes(
        chroma: VlcFourcc,
        width: u32,
        height: u32,
        date: VlcTick,
        planes: Vec<Vec<u8>>,
    ) -> Self {
        Self {
            chroma,
            width,
            height,
            date,
            planes,
            force_display: false,
        }
    }
}

/// FIFO picture queue mirroring VLC's `vlc_picture_chain_t`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PictureChain {
    queue: VecDeque<MosaicPicture>,
}

impl PictureChain {
    /// Creates an empty picture chain (`vlc_picture_chain_Init`).
    pub fn new() -> Self {
        Self {
            queue: VecDeque::new(),
        }
    }

    /// Appends a picture to the tail of the chain (`vlc_picture_chain_Append`).
    pub fn push_back(&mut self, pic: MosaicPicture) {
        self.queue.push_back(pic);
    }

    /// Pops the oldest picture from the head of the chain (`vlc_picture_chain_Pop`).
    pub fn pop_front(&mut self) -> Option<MosaicPicture> {
        self.queue.pop_front()
    }

    /// Peeks at the oldest picture without removing it (`vlc_picture_chain_Peek`).
    pub fn peek_front(&self) -> Option<&MosaicPicture> {
        self.queue.front()
    }

    /// Returns `true` if no pictures are queued (`vlc_picture_chain_IsEmpty`).
    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// Returns the number of queued pictures.
    pub fn len(&self) -> usize {
        self.queue.len()
    }

    /// Discards all queued pictures.
    pub fn clear(&mut self) {
        self.queue.clear();
    }

    /// Drops pictures strictly older than `cutoff` while keeping at least the
    /// latest picture whose timestamp is `<= cutoff` when `keep_latest` is set.
    pub fn drain_expired(&mut self, cutoff: VlcTick, keep_latest: bool) -> usize {
        let mut dropped = 0usize;
        while let Some(front) = self.queue.front() {
            if front.date > cutoff {
                break;
            }
            if keep_latest && self.queue.get(1).is_none_or(|next| next.date > cutoff) {
                break;
            }
            self.queue.pop_front();
            dropped += 1;
        }
        dropped
    }
}

/// Bridged elementary stream descriptor (`bridged_es_t` in `modules/spu/mosaic.h`).
#[derive(Debug, Clone, PartialEq)]
pub struct BridgedEs {
    /// Elementary stream format (`fmt`).
    pub fmt: EsFormat,
    /// Queued pictures awaiting compositing (`pictures`).
    pub pictures: PictureChain,
    /// Whether this ES slot is currently unused/empty (`b_empty`).
    pub b_empty: bool,
    /// Identifier matching the mosaic order/coordinate entry (`psz_id`).
    pub psz_id: Option<String>,
    /// Overlay alpha value (`i_alpha`, typically 0..=255).
    pub i_alpha: i32,
    /// Horizontal placement coordinate in pixels (`i_x`).
    pub i_x: i32,
    /// Vertical placement coordinate in pixels (`i_y`).
    pub i_y: i32,
}

impl Default for BridgedEs {
    fn default() -> Self {
        Self {
            fmt: EsFormat::default(),
            pictures: PictureChain::new(),
            b_empty: true,
            psz_id: None,
            i_alpha: DEFAULT_BRIDGE_ALPHA,
            i_x: 0,
            i_y: 0,
        }
    }
}

impl BridgedEs {
    /// Creates an active `BridgedEs` slot for the given stream identifier and format.
    pub fn new(id: impl Into<String>, fmt: EsFormat) -> Self {
        Self {
            fmt,
            pictures: PictureChain::new(),
            b_empty: false,
            psz_id: Some(id.into()),
            i_alpha: DEFAULT_BRIDGE_ALPHA,
            i_x: 0,
            i_y: 0,
        }
    }

    /// Creates an empty, reusable `BridgedEs` slot.
    pub fn empty() -> Self {
        Self::default()
    }

    /// Returns the stream identifier if present.
    pub fn id(&self) -> Option<&str> {
        self.psz_id.as_deref()
    }

    /// Updates placement coordinates and alpha (`i_x`, `i_y`, `i_alpha`).
    pub fn set_placement(&mut self, x: i32, y: i32, alpha: i32) {
        self.i_x = x;
        self.i_y = y;
        self.i_alpha = alpha.clamp(0, 255);
    }

    /// Marks this slot empty and drops any buffered pictures.
    pub fn reset(&mut self) {
        self.pictures.clear();
        self.b_empty = true;
        self.psz_id = None;
        self.i_alpha = DEFAULT_BRIDGE_ALPHA;
        self.i_x = 0;
        self.i_y = 0;
    }
}

/// Shared mosaic bridge table (`bridge_t` in `modules/spu/mosaic.h`).
///
/// Upstream stores `bridged_es_t **pp_es` and `int i_es_num`. Here `pp_es` owns
/// the bridged elementary stream entries and [`Bridge::i_es_num`] returns the
/// current count.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bridge {
    /// Array of bridged elementary stream entries (`pp_es`).
    pub pp_es: Vec<BridgedEs>,
}

impl Bridge {
    /// Creates an empty mosaic bridge (`i_es_num == 0`).
    pub fn new() -> Self {
        Self { pp_es: Vec::new() }
    }

    /// Returns the number of ES slots (`i_es_num`).
    pub fn i_es_num(&self) -> usize {
        self.pp_es.len()
    }

    /// Registers a new bridged ES, reusing the first empty slot (`b_empty == true`)
    /// if available, or appending a new slot otherwise. Returns the slot index.
    pub fn insert_es(&mut self, es: BridgedEs) -> usize {
        if let Some((idx, slot)) = self
            .pp_es
            .iter_mut()
            .enumerate()
            .find(|(_, slot)| slot.b_empty)
        {
            *slot = es;
            idx
        } else {
            self.pp_es.push(es);
            self.pp_es.len() - 1
        }
    }

    /// Finds an active (`!b_empty`) bridged ES by its `psz_id`.
    pub fn find_by_id(&self, id: &str) -> Option<&BridgedEs> {
        self.pp_es
            .iter()
            .find(|es| !es.b_empty && es.psz_id.as_deref() == Some(id))
    }

    /// Mutably finds an active (`!b_empty`) bridged ES by its `psz_id`.
    pub fn find_by_id_mut(&mut self, id: &str) -> Option<&mut BridgedEs> {
        self.pp_es
            .iter_mut()
            .find(|es| !es.b_empty && es.psz_id.as_deref() == Some(id))
    }

    /// Marks the slot matching `id` as empty and clears its queued pictures.
    /// Returns `true` if a matching active slot was found.
    pub fn remove_by_id(&mut self, id: &str) -> bool {
        if let Some(es) = self.find_by_id_mut(id) {
            es.reset();
            true
        } else {
            false
        }
    }

    /// Returns the number of non-empty bridged elementary streams.
    pub fn active_count(&self) -> usize {
        self.pp_es.iter().filter(|es| !es.b_empty).count()
    }
}

/// Thread-safe handle to a shared [`Bridge`] instance.
pub type BridgeHandle = Arc<Mutex<Bridge>>;

/// Minimal safe object/instance variable store mirroring VLC's `vlc_object_instance`
/// address table for `"mosaic-struct"`.
#[derive(Debug, Default, Clone)]
pub struct MosaicInstanceRegistry {
    bridges: HashMap<String, BridgeHandle>,
}

impl MosaicInstanceRegistry {
    /// Creates an empty instance variable registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Binds a [`BridgeHandle`] under `var_name` (equivalent to `var_SetAddress`).
    pub fn set_bridge(&mut self, var_name: impl Into<String>, handle: BridgeHandle) {
        self.bridges.insert(var_name.into(), handle);
    }

    /// Looks up a [`BridgeHandle`] by variable name (equivalent to `var_GetAddress`).
    pub fn get_var(&self, var_name: &str) -> Option<BridgeHandle> {
        self.bridges.get(var_name).cloned()
    }

    /// Removes the `"mosaic-struct"` variable binding if present.
    pub fn remove_bridge(&mut self) -> Option<BridgeHandle> {
        self.bridges.remove(MOSAIC_BRIDGE_VAR)
    }
}

/// Safe Rust equivalent of `GetBridge(vlc_object_t *p_object)` from `modules/spu/mosaic.h`.
///
/// Looks up `"mosaic-struct"` in the VLC instance registry. Returns
/// `Err(VlcError::NoVar)` if no bridge has been registered yet.
pub fn get_bridge(instance: &MosaicInstanceRegistry) -> VlcResult<BridgeHandle> {
    instance
        .get_var(MOSAIC_BRIDGE_VAR)
        .ok_or(VlcError::NoVar)
}

/// Looks up `"mosaic-struct"` in the instance registry, or creates and stores a
/// new empty [`Bridge`] if none is registered yet.
pub fn get_or_create_bridge(instance: &mut MosaicInstanceRegistry) -> BridgeHandle {
    if let Some(existing) = instance.get_var(MOSAIC_BRIDGE_VAR) {
        return existing;
    }
    let created = Arc::new(Mutex::new(Bridge::new()));
    instance.set_bridge(MOSAIC_BRIDGE_VAR, Arc::clone(&created));
    created
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_bridge_returns_no_var_until_registered_then_shares_state() {
        let mut registry = MosaicInstanceRegistry::new();
        assert_eq!(get_bridge(&registry).unwrap_err(), VlcError::NoVar);

        let handle = get_or_create_bridge(&mut registry);
        {
            let mut bridge = handle.lock().expect("bridge lock");
            let fmt = EsFormat::new_video(VlcFourcc::from_bytes(*b"I420"), 320, 240);
            let mut es = BridgedEs::new("cam1", fmt);
            es.set_placement(10, 20, 200);
            bridge.insert_es(es);
        }

        let fetched = get_bridge(&registry).expect("bridge should be registered");
        let bridge = fetched.lock().expect("bridge lock");
        assert_eq!(bridge.i_es_num(), 1);
        let es = bridge.find_by_id("cam1").expect("cam1 should exist");
        assert_eq!(es.i_x, 10);
        assert_eq!(es.i_y, 20);
        assert_eq!(es.i_alpha, 200);
        assert!(!es.b_empty);
    }

    #[test]
    fn bridge_reuses_empty_slots_after_removal() {
        let mut bridge = Bridge::new();
        let fmt = EsFormat::new_video(VlcFourcc::from_bytes(*b"RGBA"), 640, 480);

        let idx_a = bridge.insert_es(BridgedEs::new("a", fmt.clone()));
        let idx_b = bridge.insert_es(BridgedEs::new("b", fmt.clone()));
        assert_eq!((idx_a, idx_b), (0, 1));
        assert_eq!(bridge.active_count(), 2);

        assert!(bridge.remove_by_id("a"));
        assert!(!bridge.remove_by_id("nonexistent"));
        assert_eq!(bridge.active_count(), 1);
        assert!(bridge.find_by_id("a").is_none());

        let idx_c = bridge.insert_es(BridgedEs::new("c", fmt));
        assert_eq!(idx_c, 0);
        assert_eq!(bridge.i_es_num(), 2);
        assert_eq!(bridge.active_count(), 2);
        assert!(bridge.find_by_id("c").is_some());
    }

    #[test]
    fn picture_chain_fifo_and_expired_drain() {
        let mut chain = PictureChain::new();
        assert!(chain.is_empty());

        let chroma = VlcFourcc::from_bytes(*b"I420");
        chain.push_back(MosaicPicture::new(chroma, 128, 72, vlc_tick_from_ms(10)));
        chain.push_back(MosaicPicture::new(chroma, 128, 72, vlc_tick_from_ms(20)));
        chain.push_back(MosaicPicture::new(chroma, 128, 72, vlc_tick_from_ms(40)));
        assert_eq!(chain.len(), 3);

        // With keep_latest=true at cutoff=25ms, 10ms is dropped and 20ms is kept.
        let dropped = chain.drain_expired(vlc_tick_from_ms(25), true);
        assert_eq!(dropped, 1);
        assert_eq!(chain.len(), 2);
        assert_eq!(chain.peek_front().unwrap().date, vlc_tick_from_ms(20));

        let first = chain.pop_front().unwrap();
        assert_eq!(first.date, vlc_tick_from_ms(20));
        assert_eq!(chain.len(), 1);
    }
}
