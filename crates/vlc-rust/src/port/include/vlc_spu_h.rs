//! Pure-Rust port of `videolan/vlc` header `include/vlc_spu.h` (`spu_t` definition and functions).
//!
//! Upstream provenance:
//! - File: `include/vlc_spu.h`
//! - Copyright (C) 1999-2010 VLC authors and VideoLAN, Copyright (C) 2010 Laurent Aimar
//! - Authors: Gildas Bazin, Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::collections::{BTreeMap, VecDeque};

use crate::prelude::*;

/// Channel ID reserved for default/OSD subpictures.
pub const SPU_CHANNEL_DEFAULT: usize = 0;

/// Invalid channel sentinel mirroring C `ssize_t` error return (`-1`).
pub const SPU_CHANNEL_INVALID: isize = -1;

/// Object descriptor header mirroring `struct vlc_object_t` embedded in `spu_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcObject {
    pub object_name: String,
    pub object_type: String,
    pub parent_name: Option<String>,
}

impl Default for VlcObject {
    fn default() -> Self {
        Self {
            object_name: String::from("spu"),
            object_type: String::from("spu_t"),
            parent_name: None,
        }
    }
}

pub type vlc_object_t = VlcObject;

/// Lightweight video output thread descriptor mirroring `vout_thread_t` passed to `spu_Create`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VoutThread {
    pub name: String,
    pub id: u64,
}

pub type vout_thread_t = VoutThread;

/// Display rectangle of the video inside the output window (`struct vout_display_place_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl VoutDisplayPlace {
    pub const fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self { x, y, width, height }
    }
}

pub type vout_display_place_t = VoutDisplayPlace;

/// Video picture format descriptor (`video_format_t`) used as `p_fmt_dst` / `p_fmt_src` in `spu_Render`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub sar: VlcRational,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
        }
    }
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
        }
    }

    pub fn effective_width(&self) -> u32 {
        if self.visible_width > 0 {
            self.visible_width
        } else {
            self.width
        }
    }

    pub fn effective_height(&self) -> u32 {
        if self.visible_height > 0 {
            self.visible_height
        } else {
            self.height
        }
    }
}

pub type video_format_t = VideoFormat;

/// A single graphic or text region inside a `Subpicture` (`subpicture_region_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubpictureRegion {
    pub fmt: VideoFormat,
    pub x: i32,
    pub y: i32,
    pub align: u32,
    pub alpha: u8,
    pub absolute: bool,
    pub in_window: bool,
    pub text: Option<String>,
    pub pixels: Vec<u8>,
}

impl Default for SubpictureRegion {
    fn default() -> Self {
        Self {
            fmt: VideoFormat::default(),
            x: 0,
            y: 0,
            align: 0,
            alpha: 255,
            absolute: false,
            in_window: false,
            text: None,
            pixels: Vec::new(),
        }
    }
}

/// Input subpicture unit (`subpicture_t`) submitted to `spu_PutSubpicture`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subpicture {
    pub channel: usize,
    pub order: i64,
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemer: bool,
    pub fade: bool,
    pub subtitle: bool,
    pub original_picture_width: u32,
    pub original_picture_height: u32,
    pub regions: Vec<SubpictureRegion>,
}

impl Default for Subpicture {
    fn default() -> Self {
        Self {
            channel: SPU_CHANNEL_DEFAULT,
            order: 0,
            start: VLC_TICK_INVALID,
            stop: VLC_TICK_INVALID,
            ephemer: false,
            fade: false,
            subtitle: true,
            original_picture_width: 0,
            original_picture_height: 0,
            regions: Vec::new(),
        }
    }
}

impl Subpicture {
    /// Returns `true` when this subpicture should be visible at the given clock timestamp.
    pub fn is_visible_at(&self, now: VlcTick) -> bool {
        if self.start == VLC_TICK_INVALID || now == VLC_TICK_INVALID || now < self.start {
            return false;
        }
        if self.ephemer {
            return self.stop == VLC_TICK_INVALID || now < self.stop;
        }
        self.stop == VLC_TICK_INVALID || now < self.stop
    }

    /// Returns `true` when a non-ephemeral subpicture has expired at `now`.
    pub fn is_expired_at(&self, now: VlcTick) -> bool {
        if now == VLC_TICK_INVALID || self.stop == VLC_TICK_INVALID {
            return false;
        }
        !self.ephemer && self.stop <= now
    }
}

pub type subpicture_t = Subpicture;

/// A positioned region in the final rendered subpicture output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedSubpictureRegion {
    pub source_channel: usize,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub alpha: u8,
    pub chroma: VlcFourcc,
    pub text: Option<String>,
    pub pixels: Vec<u8>,
}

/// Rendered composite subpicture returned by `spu_Render` (`struct vlc_render_subpicture`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcRenderSubpicture {
    pub chroma: VlcFourcc,
    pub pts: VlcTick,
    pub dst_format: VideoFormat,
    pub regions: Vec<RenderedSubpictureRegion>,
}

pub type vlc_render_subpicture = VlcRenderSubpicture;

/// Per-channel subpicture queue maintained inside `spu_t`.
#[derive(Debug, Clone, Default)]
struct SpuChannel {
    id: usize,
    entries: VecDeque<Subpicture>,
}

/// Subpicture unit descriptor (`struct spu_t`).
///
/// Manages registered SPU channels, queued OSD/subtitle subpictures, and active
/// sub-source / sub-filter chains.
#[derive(Debug, Clone)]
pub struct Spu {
    /// Embedded VLC object header (`struct vlc_object_t obj`).
    pub obj: VlcObject,
    vout: Option<VoutThread>,
    channels: BTreeMap<usize, SpuChannel>,
    next_channel_id: usize,
    next_order: i64,
    sources: Vec<String>,
    filters: Vec<String>,
    destroyed: bool,
}

pub type spu_t = Spu;

impl Spu {
    /// Creates a new SPU unit associated with `parent` and an optional `vout`.
    pub fn create(parent: Option<&VlcObject>, vout: Option<VoutThread>) -> VlcResult<Self> {
        let mut obj = VlcObject::default();
        if let Some(p) = parent {
            obj.parent_name = Some(p.object_name.clone());
        }
        let mut channels = BTreeMap::new();
        channels.insert(
            SPU_CHANNEL_DEFAULT,
            SpuChannel {
                id: SPU_CHANNEL_DEFAULT,
                entries: VecDeque::new(),
            },
        );
        Ok(Self {
            obj,
            vout,
            channels,
            next_channel_id: SPU_CHANNEL_DEFAULT + 1,
            next_order: 1,
            sources: Vec::new(),
            filters: Vec::new(),
            destroyed: false,
        })
    }

    /// Marks the SPU unit destroyed and clears all channels, sources, and filters.
    pub fn destroy(&mut self) {
        self.channels.clear();
        self.sources.clear();
        self.filters.clear();
        self.vout = None;
        self.destroyed = true;
    }

    /// Returns `true` if `destroy` has been called on this SPU instance.
    pub fn is_destroyed(&self) -> bool {
        self.destroyed
    }

    /// Returns the attached `VoutThread`, if any.
    pub fn vout(&self) -> Option<&VoutThread> {
        self.vout.as_ref()
    }

    /// Registers a new SPU channel and returns its assigned channel ID.
    pub fn register_channel(&mut self) -> VlcResult<usize> {
        if self.destroyed {
            return Err(VlcError::NoObj);
        }
        let mut candidate = self.next_channel_id.max(SPU_CHANNEL_DEFAULT + 1);
        while self.channels.contains_key(&candidate) {
            candidate = candidate
                .checked_add(1)
                .ok_or_else(|| VlcError::Generic(String::from("SPU channel space exhausted")))?;
        }
        self.channels.insert(
            candidate,
            SpuChannel {
                id: candidate,
                entries: VecDeque::new(),
            },
        );
        self.next_channel_id = candidate.saturating_add(1);
        Ok(candidate)
    }

    /// Unregisters a previously registered SPU channel and discards its subpictures.
    pub fn unregister_channel(&mut self, channel: usize) -> VlcResult<()> {
        if self.destroyed {
            return Err(VlcError::NoObj);
        }
        if channel == SPU_CHANNEL_DEFAULT {
            self.clear_channel(channel);
            return Ok(());
        }
        if self.channels.remove(&channel).is_none() {
            return Err(VlcError::NotFound(format!("SPU channel {channel} not registered")));
        }
        Ok(())
    }

    /// Clears all subpictures associated with `channel`.
    pub fn clear_channel(&mut self, channel: usize) {
        if let Some(ch) = self.channels.get_mut(&channel) {
            ch.entries.clear();
        }
    }

    /// Enqueues a subpicture into the SPU core on `subpic.channel`.
    pub fn put_subpicture(&mut self, mut subpic: Subpicture) -> VlcResult<()> {
        if self.destroyed {
            return Err(VlcError::NoObj);
        }
        let ch = self.channels.get_mut(&subpic.channel).ok_or_else(|| {
            VlcError::InvalidArg(format!("unregistered SPU channel {}", subpic.channel))
        })?;
        if subpic.order <= 0 {
            subpic.order = self.next_order;
            self.next_order = self.next_order.saturating_add(1);
        }
        // Ephemeral subpictures supersede older ephemeral entries on the same channel once started.
        if subpic.ephemer && subpic.start != VLC_TICK_INVALID {
            ch.entries
                .retain(|existing| !(existing.ephemer && existing.start <= subpic.start));
        }
        ch.entries.push_back(subpic);
        Ok(())
    }

    /// Returns the total number of queued subpictures across all active channels.
    pub fn queued_subpicture_count(&self) -> usize {
        self.channels.values().map(|c| c.entries.len()).sum()
    }

    /// Returns the number of queued subpictures on a specific channel.
    pub fn channel_subpicture_count(&self, channel: usize) -> usize {
        self.channels.get(&channel).map_or(0, |c| c.entries.len())
    }

    /// Returns `true` if `channel` is currently registered.
    pub fn has_channel(&self, channel: usize) -> bool {
        self.channels.contains_key(&channel)
    }

    /// Updates the sub-sources module chain from a colon/comma-delimited list.
    pub fn change_sources(&mut self, sources: Option<&str>) {
        self.sources = parse_module_chain(sources);
    }

    /// Updates the sub-filters module chain from a colon/comma-delimited list.
    pub fn change_filters(&mut self, filters: Option<&str>) {
        self.filters = parse_module_chain(filters);
    }

    /// Returns the currently configured sub-sources list.
    pub fn sources(&self) -> &[String] {
        &self.sources
    }

    /// Returns the currently configured sub-filters list.
    pub fn filters(&self) -> &[String] {
        &self.filters
    }

    /// Renders OSD and subtitles visible at `(system_now, pts)` into a single composite
    /// `VlcRenderSubpicture`, or returns `None` when no subpicture is visible.
    pub fn render(
        &mut self,
        chroma_list: Option<&[VlcFourcc]>,
        fmt_dst: &VideoFormat,
        fmt_src: &VideoFormat,
        spu_in_full_window: bool,
        video_position: Option<&VoutDisplayPlace>,
        system_now: VlcTick,
        pts: VlcTick,
        ignore_osd: bool,
    ) -> Option<VlcRenderSubpicture> {
        if self.destroyed {
            return None;
        }

        let target_place = resolve_target_place(fmt_dst, spu_in_full_window, video_position);
        let preferred_chroma = select_output_chroma(chroma_list, fmt_dst.chroma);

        let mut selected: Vec<(i64, usize, Subpicture)> = Vec::new();
        for ch in self.channels.values_mut() {
            // Purge expired non-ephemeral subpictures using their respective clock.
            ch.entries.retain(|spu| {
                let ref_now = if spu.subtitle { pts } else { system_now };
                !spu.is_expired_at(ref_now)
            });

            // Keep only the latest started ephemeral entry if a newer one is already active.
            let latest_ephemer_order = ch
                .entries
                .iter()
                .filter(|spu| {
                    let ref_now = if spu.subtitle { pts } else { system_now };
                    spu.ephemer && spu.is_visible_at(ref_now)
                })
                .map(|spu| spu.order)
                .max();

            for spu in &ch.entries {
                if ignore_osd && !spu.subtitle {
                    continue;
                }
                let ref_now = if spu.subtitle { pts } else { system_now };
                if !spu.is_visible_at(ref_now) {
                    continue;
                }
                if spu.ephemer {
                    if let Some(max_ord) = latest_ephemer_order {
                        if spu.order < max_ord {
                            continue;
                        }
                    }
                }
                selected.push((spu.order, ch.id, spu.clone()));
            }
        }

        if selected.is_empty() {
            return None;
        }

        selected.sort_by_key(|(order, ch_id, _)| (*order, *ch_id));

        let mut rendered_regions = Vec::new();
        for (_, ch_id, spu) in selected {
            let src_w = if spu.original_picture_width > 0 {
                spu.original_picture_width
            } else {
                fmt_src.effective_width()
            };
            let src_h = if spu.original_picture_height > 0 {
                spu.original_picture_height
            } else {
                fmt_src.effective_height()
            };

            for region in spu.regions {
                let place = if region.in_window {
                    VoutDisplayPlace::new(
                        0,
                        0,
                        fmt_dst.effective_width(),
                        fmt_dst.effective_height(),
                    )
                } else {
                    target_place
                };
                let (scaled_x, scaled_y, scaled_w, scaled_h) =
                    scale_region_coords(&region, src_w, src_h, place);
                let region_chroma = if region.fmt.chroma != VlcFourcc::default() {
                    region.fmt.chroma
                } else {
                    preferred_chroma
                };
                rendered_regions.push(RenderedSubpictureRegion {
                    source_channel: ch_id,
                    x: scaled_x,
                    y: scaled_y,
                    width: scaled_w,
                    height: scaled_h,
                    alpha: region.alpha,
                    chroma: region_chroma,
                    text: region.text,
                    pixels: region.pixels,
                });
            }
        }

        if rendered_regions.is_empty() {
            return None;
        }

        let mut out_fmt = fmt_dst.clone();
        out_fmt.chroma = preferred_chroma;

        Some(VlcRenderSubpicture {
            chroma: preferred_chroma,
            pts,
            dst_format: out_fmt,
            regions: rendered_regions,
        })
    }
}

fn parse_module_chain(spec: Option<&str>) -> Vec<String> {
    match spec {
        Some(raw) => raw
            .split([':', ','])
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect(),
        None => Vec::new(),
    }
}

fn resolve_target_place(
    fmt_dst: &VideoFormat,
    spu_in_full_window: bool,
    video_position: Option<&VoutDisplayPlace>,
) -> VoutDisplayPlace {
    if spu_in_full_window {
        return VoutDisplayPlace::new(
            0,
            0,
            fmt_dst.effective_width(),
            fmt_dst.effective_height(),
        );
    }
    match video_position {
        Some(pos) if pos.width > 0 && pos.height > 0 => *pos,
        _ => VoutDisplayPlace::new(
            0,
            0,
            fmt_dst.effective_width(),
            fmt_dst.effective_height(),
        ),
    }
}

fn select_output_chroma(chroma_list: Option<&[VlcFourcc]>, fallback: VlcFourcc) -> VlcFourcc {
    if let Some(list) = chroma_list {
        if list.contains(&fallback) && fallback != VlcFourcc::default() {
            return fallback;
        }
        if let Some(&first) = list.iter().find(|&&c| c != VlcFourcc::default()) {
            return first;
        }
    }
    if fallback != VlcFourcc::default() {
        fallback
    } else {
        VlcFourcc::from_bytes(*b"RGBA")
    }
}

fn scale_region_coords(
    region: &SubpictureRegion,
    src_w: u32,
    src_h: u32,
    place: VoutDisplayPlace,
) -> (i32, i32, u32, u32) {
    let raw_w = region.fmt.effective_width();
    let raw_h = region.fmt.effective_height();

    if src_w == 0 || src_h == 0 || place.width == 0 || place.height == 0 {
        return (place.x.saturating_add(region.x), place.y.saturating_add(region.y), raw_w, raw_h);
    }

    let scaled_x = place.x.saturating_add(
        ((region.x as i64).saturating_mul(place.width as i64) / src_w as i64) as i32,
    );
    let scaled_y = place.y.saturating_add(
        ((region.y as i64).saturating_mul(place.height as i64) / src_h as i64) as i32,
    );
    let scaled_w = ((raw_w as u64).saturating_mul(place.width as u64) / src_w as u64) as u32;
    let scaled_h = ((raw_h as u64).saturating_mul(place.height as u64) / src_h as u64) as u32;

    (
        scaled_x,
        scaled_y,
        if raw_w > 0 { scaled_w.max(1) } else { 0 },
        if raw_h > 0 { scaled_h.max(1) } else { 0 },
    )
}

/// C-compatible free-function wrapper for `spu_Create(obj, vout)`.
pub fn spu_Create(parent: Option<&VlcObject>, vout: Option<VoutThread>) -> VlcResult<Spu> {
    Spu::create(parent, vout)
}

/// C-compatible free-function wrapper for `spu_Destroy(spu)`.
pub fn spu_Destroy(spu: &mut Spu) {
    spu.destroy();
}

/// C-compatible free-function wrapper for `spu_PutSubpicture(spu, subpic)`.
pub fn spu_PutSubpicture(spu: &mut Spu, subpic: Subpicture) -> VlcResult<()> {
    spu.put_subpicture(subpic)
}

/// C-compatible free-function wrapper for `spu_Render(...)`.
#[allow(clippy::too_many_arguments)]
pub fn spu_Render(
    spu: &mut Spu,
    chroma_list: Option<&[VlcFourcc]>,
    fmt_dst: &VideoFormat,
    fmt_src: &VideoFormat,
    spu_in_full_window: bool,
    video_position: Option<&VoutDisplayPlace>,
    system_now: VlcTick,
    pts: VlcTick,
    ignore_osd: bool,
) -> Option<VlcRenderSubpicture> {
    spu.render(
        chroma_list,
        fmt_dst,
        fmt_src,
        spu_in_full_window,
        video_position,
        system_now,
        pts,
        ignore_osd,
    )
}

/// C-compatible free-function wrapper for `spu_RegisterChannel(spu)`.
pub fn spu_RegisterChannel(spu: &mut Spu) -> isize {
    match spu.register_channel() {
        Ok(id) => isize::try_from(id).unwrap_or(SPU_CHANNEL_INVALID),
        Err(_) => SPU_CHANNEL_INVALID,
    }
}

/// C-compatible free-function wrapper for `spu_UnregisterChannel(spu, channel)`.
pub fn spu_UnregisterChannel(spu: &mut Spu, channel: usize) -> VlcResult<()> {
    spu.unregister_channel(channel)
}

/// C-compatible free-function wrapper for `spu_ClearChannel(spu, channel)`.
pub fn spu_ClearChannel(spu: &mut Spu, channel: usize) {
    spu.clear_channel(channel);
}

/// C-compatible free-function wrapper for `spu_ChangeSources(spu, sources)`.
pub fn spu_ChangeSources(spu: &mut Spu, sources: Option<&str>) {
    spu.change_sources(sources);
}

/// C-compatible free-function wrapper for `spu_ChangeFilters(spu, filters)`.
pub fn spu_ChangeFilters(spu: &mut Spu, filters: Option<&str>) {
    spu.change_filters(filters);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_region(x: i32, y: i32, w: u32, h: u32, text: &str) -> SubpictureRegion {
        SubpictureRegion {
            fmt: VideoFormat::new(VlcFourcc::from_bytes(*b"RGBA"), w, h),
            x,
            y,
            text: Some(String::from(text)),
            ..SubpictureRegion::default()
        }
    }

    #[test]
    fn create_register_clear_unregister_channels() {
        let parent = VlcObject {
            object_name: String::from("vout"),
            ..VlcObject::default()
        };
        let mut spu = spu_Create(Some(&parent), Some(VoutThread { name: String::from("main"), id: 1 }))
            .expect("spu_Create should succeed");
        assert_eq!(spu.obj.parent_name.as_deref(), Some("vout"));
        assert!(spu.has_channel(SPU_CHANNEL_DEFAULT));

        let ch1 = spu_RegisterChannel(&mut spu);
        let ch2 = spu_RegisterChannel(&mut spu);
        assert!(ch1 >= 1);
        assert_eq!(ch2, ch1 + 1);

        let sub = Subpicture {
            channel: ch1 as usize,
            start: vlc_tick_from_sec(1),
            stop: vlc_tick_from_sec(5),
            regions: vec![make_region(10, 20, 100, 30, "hello")],
            ..Subpicture::default()
        };
        spu_PutSubpicture(&mut spu, sub).expect("put on registered channel");
        assert_eq!(spu.channel_subpicture_count(ch1 as usize), 1);

        spu_ClearChannel(&mut spu, ch1 as usize);
        assert_eq!(spu.channel_subpicture_count(ch1 as usize), 0);
        assert!(spu.has_channel(ch1 as usize));

        spu_UnregisterChannel(&mut spu, ch1 as usize).expect("unregister succeeds");
        assert!(!spu.has_channel(ch1 as usize));

        spu_Destroy(&mut spu);
        assert!(spu.is_destroyed());
        assert_eq!(spu_RegisterChannel(&mut spu), SPU_CHANNEL_INVALID);
    }

    #[test]
    fn render_filters_by_pts_osd_and_scales_to_video_position() {
        let mut spu = spu_Create(None, None).unwrap();
        let sub_ch = spu_RegisterChannel(&mut spu) as usize;

        // Subtitle on registered channel active in [2s, 4s).
        spu_PutSubpicture(
            &mut spu,
            Subpicture {
                channel: sub_ch,
                start: vlc_tick_from_sec(2),
                stop: vlc_tick_from_sec(4),
                subtitle: true,
                regions: vec![make_region(100, 50, 200, 40, "Subtitle")],
                ..Subpicture::default()
            },
        )
        .unwrap();

        // Ephemeral OSD on default channel using system_now.
        spu_PutSubpicture(
            &mut spu,
            Subpicture {
                channel: SPU_CHANNEL_DEFAULT,
                start: vlc_tick_from_sec(10),
                stop: VLC_TICK_INVALID,
                ephemer: true,
                subtitle: false,
                regions: vec![make_region(10, 10, 80, 20, "OSD")],
                ..Subpicture::default()
            },
        )
        .unwrap();

        let fmt_src = VideoFormat::new(VlcFourcc::from_bytes(*b"I420"), 1000, 500);
        let fmt_dst = VideoFormat::new(VlcFourcc::from_bytes(*b"RGBA"), 1920, 1080);
        let pos = VoutDisplayPlace::new(100, 40, 2000, 1000);
        let chromas = [VlcFourcc::from_bytes(*b"YUVA"), VlcFourcc::from_bytes(*b"RGBA")];

        // With ignore_osd = true at pts = 3s, only subtitle renders and scales 2x inside pos.
        let rendered = spu_Render(
            &mut spu,
            Some(&chromas),
            &fmt_dst,
            &fmt_src,
            false,
            Some(&pos),
            vlc_tick_from_sec(11),
            vlc_tick_from_sec(3),
            true,
        )
        .expect("subtitle should render");
        assert_eq!(rendered.chroma, VlcFourcc::from_bytes(*b"RGBA"));
        assert_eq!(rendered.regions.len(), 1);
        assert_eq!(rendered.regions[0].text.as_deref(), Some("Subtitle"));
        assert_eq!(rendered.regions[0].x, 100 + 200);
        assert_eq!(rendered.regions[0].y, 40 + 100);
        assert_eq!(rendered.regions[0].width, 400);
        assert_eq!(rendered.regions[0].height, 80);

        // At pts = 5s (subtitle expired) and ignore_osd = false, OSD renders.
        let osd_only = spu_Render(
            &mut spu,
            Some(&chromas),
            &fmt_dst,
            &fmt_src,
            true,
            Some(&pos),
            vlc_tick_from_sec(11),
            vlc_tick_from_sec(5),
            false,
        )
        .expect("OSD should render");
        assert_eq!(osd_only.regions.len(), 1);
        assert_eq!(osd_only.regions[0].text.as_deref(), Some("OSD"));
        assert_eq!(spu.channel_subpicture_count(sub_ch), 0);
    }

    #[test]
    fn sources_and_filters_parse_and_clear() {
        let mut spu = spu_Create(None, None).unwrap();
        spu_ChangeSources(&mut spu, Some("marq : logo , rss "));
        spu_ChangeFilters(&mut spu, Some("subsdelay:audiobargraph_v"));
        assert_eq!(spu.sources(), &["marq", "logo", "rss"]);
        assert_eq!(spu.filters(), &["subsdelay", "audiobargraph_v"]);

        spu_ChangeSources(&mut spu, None);
        spu_ChangeFilters(&mut spu, Some(""));
        assert!(spu.sources().is_empty());
        assert!(spu.filters().is_empty());
    }
}
