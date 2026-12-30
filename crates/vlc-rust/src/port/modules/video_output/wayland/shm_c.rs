//! Pure-Rust port of `videolan/vlc` `modules/video_output/wayland/shm.c`.
//!
//! Upstream file: `modules/video_output/wayland/shm.c`
//! Copyright © 2014, 2017 Rémi Denis-Courmont (VLC upstream C implementation)
//!
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (`LGPL-2.1-or-later`).

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::prelude::*;

/// Maximum number of picture buffers referenced in upstream `shm.c`.
pub const MAX_PICTURES: usize = 4;

/// Wayland `WL_SHM_FORMAT_ARGB8888` pixel format constant.
pub const WL_SHM_FORMAT_ARGB8888: u32 = 0;

/// Wayland `WL_SHM_FORMAT_XRGB8888` pixel format constant.
pub const WL_SHM_FORMAT_XRGB8888: u32 = 1;

/// VLC BGRX fourcc (`VLC_CODEC_BGRX`).
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");

/// Module descriptor metadata matching `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub shortcut: &'static str,
}

/// Static module descriptor for the Wayland SHM video output plugin.
pub const MODULE_DESCRIPTOR: VlcModuleDescriptor = VlcModuleDescriptor {
    shortname: "WL SHM",
    description: "Wayland shared memory video output",
    subcategory: "SUBCAT_VIDEO_VOUT",
    capability: "vout display",
    score: 170,
    shortcut: "wl",
};

/// VLC window backend type (`vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcWindowType {
    Wayland,
    Other,
}

/// VLC window embedding descriptor (`vlc_window_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub display_id: u64,
    pub surface_id: u64,
}

/// Picture orientation (`video_orientation_t` in `include/vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoOrientation {
    #[default]
    TopLeft = 0,
    TopRight = 1,
    BottomLeft = 2,
    BottomRight = 3,
    LeftTop = 4,
    LeftBottom = 5,
    RightTop = 6,
    RightBottom = 7,
}

impl VideoOrientation {
    /// Returns `true` if this orientation swaps horizontal and vertical axes (`ORIENT_IS_SWAP`).
    pub const fn is_swap(self) -> bool {
        ((self as u8) & 4) != 0
    }

    /// Maps VLC orientation to Wayland `wl_output_transform`.
    pub const fn to_wl_transform(self) -> WlOutputTransform {
        TRANSFORMS[self as usize]
    }
}

/// Wayland `wl_output_transform` enumeration.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum WlOutputTransform {
    Normal = 0,
    Rot90 = 1,
    Rot180 = 2,
    Rot270 = 3,
    Flipped = 4,
    Flipped90 = 5,
    Flipped180 = 6,
    Flipped270 = 7,
}

/// Lookup table mapping `video_orientation_t` to `wl_output_transform` in `Open()`.
pub const TRANSFORMS: [WlOutputTransform; 8] = [
    WlOutputTransform::Normal,     // ORIENT_TOP_LEFT
    WlOutputTransform::Flipped,    // ORIENT_TOP_RIGHT
    WlOutputTransform::Flipped180, // ORIENT_BOTTOM_LEFT
    WlOutputTransform::Rot180,     // ORIENT_BOTTOM_RIGHT
    WlOutputTransform::Flipped270, // ORIENT_LEFT_TOP
    WlOutputTransform::Rot90,      // ORIENT_LEFT_BOTTOM
    WlOutputTransform::Rot270,     // ORIENT_RIGHT_TOP
    WlOutputTransform::Flipped90,  // ORIENT_RIGHT_BOTTOM
];

/// Converts an integer to Wayland 24.8 fixed-point (`wl_fixed_from_int`).
pub const fn wl_fixed_from_int(value: i32) -> i32 {
    value.wrapping_shl(8)
}

/// Video format description (`video_format_t` subset used by `shm.c`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub orientation: VideoOrientation,
}

impl VideoFormat {
    /// Applies rotation to `ORIENT_TOP_LEFT` (`video_format_ApplyRotation`).
    pub fn apply_rotation(&self) -> Self {
        let mut out = self.clone();
        if self.orientation.is_swap() {
            out.width = self.height;
            out.visible_width = self.visible_height;
            out.height = self.width;
            out.visible_height = self.visible_width;
            out.x_offset = self.y_offset;
            out.y_offset = self.x_offset;
            out.sar_num = self.sar_den;
            out.sar_den = self.sar_num;
        }
        out.orientation = VideoOrientation::TopLeft;
        out
    }
}

/// Placement rectangle inside the display window (`vout_display_place_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Display configuration (`vout_display_cfg_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct VoutDisplayCfg {
    pub display_width: u32,
    pub display_height: u32,
    pub window: VlcWindow,
}

/// Picture plane layout (`plane_t` subset used by `shm.c`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct PicturePlane {
    pub pitch: usize,
    pub lines: usize,
}

/// Backing shared-memory descriptor (`struct picture_buffer_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct PictureBuffer {
    pub fd: i32,
    pub offset: usize,
}

impl Default for PictureBuffer {
    fn default() -> Self {
        Self { fd: -1, offset: 0 }
    }
}

/// Video picture (`picture_t`) with atomic reference hold count.
#[derive(Debug)]
pub struct Picture {
    pub plane: PicturePlane,
    pub pic_sys: PictureBuffer,
    hold_count: AtomicUsize,
}

impl Picture {
    pub fn new(plane: PicturePlane, pic_sys: PictureBuffer) -> Self {
        Self {
            plane,
            pic_sys,
            hold_count: AtomicUsize::new(1),
        }
    }

    /// Increments the picture reference count (`picture_Hold`).
    pub fn hold(&self) -> usize {
        self.hold_count.fetch_add(1, Ordering::AcqRel) + 1
    }

    /// Decrements the picture reference count (`picture_Release`).
    pub fn release(&self) -> usize {
        self.hold_count
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |c| Some(c.saturating_sub(1)))
            .unwrap_or(0)
            .saturating_sub(1)
    }

    /// Returns the current hold count.
    pub fn refcount(&self) -> usize {
        self.hold_count.load(Ordering::Acquire)
    }
}

/// Opaque Wayland object handle wrappers.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WlEventQueueId(pub u64);

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WlRegistryId(pub u64);

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WlShmId(pub u64);

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WlShmPoolId(pub u64);

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WlBufferId(pub u64);

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WpViewporterId(pub u64);

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WpViewportId(pub u64);

/// Per-buffer listener payload (`struct buffer_data`).
#[derive(Debug, Clone)]
pub struct BufferData {
    pub picture: Arc<Picture>,
    pub counter: Arc<AtomicUsize>,
}

impl BufferData {
    /// Executes `buffer_release_cb`: releases picture, decrements active buffer counter,
    /// and destroys the Wayland buffer.
    pub fn release_cb(&self, wl: &mut dyn WaylandClient, buffer: WlBufferId) {
        self.picture.release();
        self.counter
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |c| Some(c.saturating_sub(1)))
            .ok();
        wl.buffer_destroy(buffer);
    }
}

/// Formats a `wl_shm` format advertisement message matching `shm_format_cb`.
pub fn format_shm_format_message(format: u32) -> String {
    let bytes = format.to_ne_bytes();
    if format >= 0x2020_2020 {
        let chars: String = bytes.iter().map(|&b| b as char).collect();
        format!("format {chars:.4} (0x{format:08x})")
    } else {
        format!("format {format:4} (0x{format:08x})")
    }
}

/// Safe abstraction over Wayland client & viewporter protocol calls used by `shm.c`.
pub trait WaylandClient {
    fn create_queue(&mut self, display_id: u64) -> Option<WlEventQueueId>;
    fn event_queue_destroy(&mut self, queue: WlEventQueueId);
    fn registry_get(&mut self, display_id: u64, queue: WlEventQueueId) -> Option<WlRegistryId>;
    fn registry_destroy(&mut self, registry: WlRegistryId);
    fn shm_get(&mut self, registry: WlRegistryId) -> Option<WlShmId>;
    fn shm_destroy(&mut self, shm: WlShmId);
    fn interface_get_version(&self, registry: WlRegistryId, interface: &str) -> u32;
    fn bind_viewporter(&mut self, registry: WlRegistryId) -> Option<WpViewporterId>;
    fn viewporter_destroy(&mut self, viewporter: WpViewporterId);
    fn viewporter_get_viewport(
        &mut self,
        viewporter: WpViewporterId,
        surface_id: u64,
    ) -> Option<WpViewportId>;
    fn viewport_destroy(&mut self, viewport: WpViewportId);
    fn viewport_set_source(
        &mut self,
        viewport: WpViewportId,
        x_fixed: i32,
        y_fixed: i32,
        width_fixed: i32,
        height_fixed: i32,
    );
    fn viewport_set_destination(&mut self, viewport: WpViewportId, width: u32, height: u32);
    fn shm_add_listener(&mut self, shm: WlShmId);
    fn shm_create_pool(&mut self, shm: WlShmId, fd: i32, size: usize) -> Option<WlShmPoolId>;
    fn shm_pool_create_buffer(
        &mut self,
        pool: WlShmPoolId,
        offset: usize,
        width: u32,
        height: u32,
        stride: usize,
        format: u32,
    ) -> Option<WlBufferId>;
    fn shm_pool_destroy(&mut self, pool: WlShmPoolId);
    fn buffer_add_listener(&mut self, buffer: WlBufferId, data: BufferData);
    fn buffer_destroy(&mut self, buffer: WlBufferId);
    fn surface_attach(&mut self, surface_id: u64, buffer: Option<WlBufferId>, x: i32, y: i32);
    fn surface_damage(&mut self, surface_id: u64, x: i32, y: i32, width: u32, height: u32);
    fn surface_commit(&mut self, surface_id: u64);
    fn surface_set_buffer_transform(&mut self, surface_id: u64, transform: WlOutputTransform);
    fn display_flush(&mut self, display_id: u64);
    fn display_roundtrip_queue(
        &mut self,
        display_id: u64,
        queue: WlEventQueueId,
        shm_logs: &mut Vec<String>,
    );
}

/// Private driver state (`vout_display_sys_t`).
#[derive(Debug)]
pub struct VoutDisplaySys {
    pub embed: VlcWindow,
    pub eventq: WlEventQueueId,
    pub shm: WlShmId,
    pub viewporter: Option<WpViewporterId>,
    pub viewport: Option<WpViewportId>,
    pub active_buffers: Arc<AtomicUsize>,
}

/// Pure-Rust Wayland SHM video output instance corresponding to `vout_display_t`.
#[derive(Debug)]
pub struct WaylandShmDisplay {
    pub sys: VoutDisplaySys,
    pub cfg: VoutDisplayCfg,
    pub source: VideoFormat,
    pub fmt: VideoFormat,
    pub place: VoutDisplayPlace,
    pub shm_format_logs: Vec<String>,
    pub debug_logs: Vec<String>,
}

impl WaylandShmDisplay {
    /// Opens the Wayland SHM display (`Open` in `shm.c`).
    pub fn open(
        cfg: VoutDisplayCfg,
        source: VideoFormat,
        fmtp: &mut VideoFormat,
        wl: &mut dyn WaylandClient,
    ) -> VlcResult<Self> {
        // Compile-time / runtime invariant mirroring upstream static_assert.
        const _: () = assert!(std::mem::size_of::<VoutDisplaySys>() >= MAX_PICTURES);

        if cfg.window.window_type != VlcWindowType::Wayland {
            return Err(VlcError::Generic("window is not a Wayland window".into()));
        }

        let display_id = cfg.window.display_id;
        let surface_id = cfg.window.surface_id;

        let eventq = wl
            .create_queue(display_id)
            .ok_or_else(|| VlcError::Generic("failed to create Wayland event queue".into()))?;

        let registry = match wl.registry_get(display_id, eventq) {
            Some(reg) => reg,
            None => {
                wl.event_queue_destroy(eventq);
                return Err(VlcError::Generic("failed to obtain Wayland registry".into()));
            }
        };

        let shm = match wl.shm_get(registry) {
            Some(s) => s,
            None => {
                wl.registry_destroy(registry);
                wl.event_queue_destroy(eventq);
                return Err(VlcError::Generic("failed to obtain wl_shm".into()));
            }
        };

        let viewporter = wl.bind_viewporter(registry);
        wl.shm_add_listener(shm);

        let mut shm_format_logs = Vec::new();
        wl.display_roundtrip_queue(display_id, eventq, &mut shm_format_logs);

        let viewport = viewporter.and_then(|vp| wl.viewporter_get_viewport(vp, surface_id));

        if wl.interface_get_version(registry, "wl_compositor") >= 2 {
            let transform = fmtp.orientation.to_wl_transform();
            wl.surface_set_buffer_transform(surface_id, transform);
        } else {
            *fmtp = fmtp.apply_rotation();
        }

        fmtp.chroma = VLC_CODEC_BGRX;

        wl.registry_destroy(registry);

        let sys = VoutDisplaySys {
            embed: cfg.window,
            eventq,
            shm,
            viewporter,
            viewport,
            active_buffers: Arc::new(AtomicUsize::new(0)),
        };

        let place = VoutDisplayPlace {
            x: 0,
            y: 0,
            width: cfg.display_width,
            height: cfg.display_height,
        };

        Ok(Self {
            sys,
            cfg,
            source,
            fmt: fmtp.clone(),
            place,
            shm_format_logs,
            debug_logs: Vec::new(),
        })
    }

    /// Prepares a picture for Wayland presentation (`Prepare` in `shm.c`).
    pub fn prepare(
        &mut self,
        pic: &Arc<Picture>,
        _has_subpic: bool,
        _date: VlcTick,
        wl: &mut dyn WaylandClient,
    ) {
        if pic.pic_sys.fd == -1 {
            return;
        }

        let mut offset = pic.pic_sys.offset;
        let stride = pic.plane.pitch;
        let size = pic.plane.lines.saturating_mul(stride);

        let Some(pool) = wl.shm_create_pool(self.sys.shm, pic.pic_sys.fd, offset.saturating_add(size)) else {
            return;
        };

        if self.sys.viewport.is_none() {
            // Poor man's crop when wp_viewport is unavailable.
            offset = offset
                .saturating_add(4usize.saturating_mul(self.fmt.x_offset as usize))
                .saturating_add(pic.plane.pitch.saturating_mul(self.fmt.y_offset as usize));
        }

        let buf = wl.shm_pool_create_buffer(
            pool,
            offset,
            self.fmt.visible_width,
            self.fmt.visible_height,
            stride,
            WL_SHM_FORMAT_XRGB8888,
        );
        wl.shm_pool_destroy(pool);

        let Some(buf) = buf else {
            return;
        };

        pic.hold();

        let data = BufferData {
            picture: Arc::clone(pic),
            counter: Arc::clone(&self.sys.active_buffers),
        };
        wl.buffer_add_listener(buf, data);
        wl.surface_attach(self.sys.embed.surface_id, Some(buf), 0, 0);
        wl.surface_damage(
            self.sys.embed.surface_id,
            0,
            0,
            self.cfg.display_width,
            self.cfg.display_height,
        );
        wl.display_flush(self.sys.embed.display_id);

        self.sys.active_buffers.fetch_add(1, Ordering::AcqRel);
    }

    /// Commits the surface and dispatches the display event queue (`Display` in `shm.c`).
    pub fn display(&mut self, _pic: &Picture, wl: &mut dyn WaylandClient) {
        wl.surface_commit(self.sys.embed.surface_id);
        wl.display_roundtrip_queue(
            self.sys.embed.display_id,
            self.sys.eventq,
            &mut self.shm_format_logs,
        );
    }

    /// Recomputes picture dimensions when no `wp_viewport` is available (`ResetPictures` in `shm.c`).
    pub fn reset_pictures(&self, fmt: &mut VideoFormat) -> VlcResult<()> {
        if self.sys.viewport.is_some() {
            return Err(VlcError::Generic(
                "ResetPictures called while wp_viewport is active".into(),
            ));
        }

        let src = self.source.apply_rotation();
        if src.visible_width == 0 || src.visible_height == 0 {
            return Err(VlcError::InvalidArg(
                "source visible dimensions must be non-zero".into(),
            ));
        }

        fmt.width = ((src.width as u64 * self.place.width as u64) / src.visible_width as u64) as u32;
        fmt.height =
            ((src.height as u64 * self.place.height as u64) / src.visible_height as u64) as u32;
        fmt.visible_width = self.place.width;
        fmt.visible_height = self.place.height;
        fmt.x_offset =
            ((src.x_offset as u64 * self.place.width as u64) / src.visible_width as u64) as u32;
        fmt.y_offset =
            ((src.y_offset as u64 * self.place.height as u64) / src.visible_height as u64) as u32;

        Ok(())
    }

    /// Updates `wp_viewport` source and destination rectangles (`UpdateViewport` in `shm.c`).
    pub fn update_viewport(&self, wl: &mut dyn WaylandClient) -> VlcResult<()> {
        let Some(viewport) = self.sys.viewport else {
            return Err(VlcError::Generic("wp_viewport not bound".into()));
        };

        let fmt = self.source.apply_rotation();
        wl.viewport_set_source(
            viewport,
            wl_fixed_from_int(fmt.x_offset as i32),
            wl_fixed_from_int(fmt.y_offset as i32),
            wl_fixed_from_int(fmt.visible_width as i32),
            wl_fixed_from_int(fmt.visible_height as i32),
        );
        wl.viewport_set_destination(viewport, self.place.width, self.place.height);
        Ok(())
    }

    /// Handles display resize (`SetDisplaySize` in `shm.c`).
    pub fn set_display_size(
        &mut self,
        width: u32,
        height: u32,
        wl: &mut dyn WaylandClient,
    ) -> VlcResult<()> {
        self.cfg.display_width = width;
        self.cfg.display_height = height;
        self.update_viewport(wl)
    }

    /// Handles video placement updates (`PlacementChanged` in `shm.c`).
    pub fn placement_changed(
        &mut self,
        place: Option<VoutDisplayPlace>,
        wl: &mut dyn WaylandClient,
    ) -> VlcResult<()> {
        if let Some(p) = place {
            self.place = p;
        }
        self.update_viewport(wl)
    }

    /// Handles source aspect/crop updates (`AspectChanged` in `shm.c`).
    pub fn aspect_changed(
        &mut self,
        source: Option<VideoFormat>,
        wl: &mut dyn WaylandClient,
    ) -> VlcResult<()> {
        if let Some(src) = source {
            self.source = src;
        }
        self.placement_changed(None, wl)
    }

    /// Detaches surface, waits for active buffers to be released, and tears down Wayland objects (`Close` in `shm.c`).
    pub fn close(mut self, wl: &mut dyn WaylandClient) -> VlcResult<()> {
        wl.surface_attach(self.sys.embed.surface_id, None, 0, 0);
        wl.surface_commit(self.sys.embed.surface_id);

        let mut remaining = self.sys.active_buffers.load(Ordering::Acquire);
        let mut max_rounds = remaining.saturating_add(4);
        while remaining > 0 {
            if max_rounds == 0 {
                return Err(VlcError::Timeout);
            }
            max_rounds -= 1;
            self.debug_logs
                .push(format!("{remaining} buffer(s) still active"));
            wl.display_roundtrip_queue(
                self.sys.embed.display_id,
                self.sys.eventq,
                &mut self.shm_format_logs,
            );
            remaining = self.sys.active_buffers.load(Ordering::Acquire);
        }
        self.debug_logs.push("no active buffers left".to_string());

        if let Some(viewport) = self.sys.viewport {
            wl.viewport_destroy(viewport);
        }
        if let Some(viewporter) = self.sys.viewporter {
            wl.viewporter_destroy(viewporter);
        }
        wl.shm_destroy(self.sys.shm);
        wl.display_flush(self.sys.embed.display_id);
        wl.event_queue_destroy(self.sys.eventq);
        Ok(())
    }
}

/// In-memory deterministic Wayland client implementation for testing and simulation.
#[derive(Debug, Default)]
pub struct MockWaylandClient {
    next_id: u64,
    pub compositor_version: u32,
    pub has_viewporter: bool,
    pub has_shm: bool,
    pub advertised_shm_formats: Vec<u32>,
    pub attached_buffers: Vec<(u64, Option<WlBufferId>, i32, i32)>,
    pub damaged_rects: Vec<(u64, i32, i32, u32, u32)>,
    pub committed_surfaces: Vec<u64>,
    pub buffer_transforms: Vec<(u64, WlOutputTransform)>,
    pub viewport_sources: Vec<(WpViewportId, i32, i32, i32, i32)>,
    pub viewport_destinations: Vec<(WpViewportId, u32, u32)>,
    pub created_buffers: Vec<(usize, u32, u32, usize, u32)>,
    pub destroyed_buffers: Vec<WlBufferId>,
    pub destroyed_pools: Vec<WlShmPoolId>,
    pub active_queues: usize,
    pub active_registries: usize,
    pub active_shms: usize,
    pub active_viewporters: usize,
    pub active_viewports: usize,
    pending_listeners: HashMap<WlBufferId, BufferData>,
    shm_listener_attached: bool,
}

impl MockWaylandClient {
    pub fn new(compositor_version: u32, has_viewporter: bool) -> Self {
        Self {
            next_id: 1,
            compositor_version,
            has_viewporter,
            has_shm: true,
            advertised_shm_formats: vec![WL_SHM_FORMAT_ARGB8888, WL_SHM_FORMAT_XRGB8888],
            ..Self::default()
        }
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
}

impl WaylandClient for MockWaylandClient {
    fn create_queue(&mut self, _display_id: u64) -> Option<WlEventQueueId> {
        self.active_queues += 1;
        Some(WlEventQueueId(self.alloc_id()))
    }

    fn event_queue_destroy(&mut self, _queue: WlEventQueueId) {
        self.active_queues = self.active_queues.saturating_sub(1);
    }

    fn registry_get(&mut self, _display_id: u64, _queue: WlEventQueueId) -> Option<WlRegistryId> {
        self.active_registries += 1;
        Some(WlRegistryId(self.alloc_id()))
    }

    fn registry_destroy(&mut self, _registry: WlRegistryId) {
        self.active_registries = self.active_registries.saturating_sub(1);
    }

    fn shm_get(&mut self, _registry: WlRegistryId) -> Option<WlShmId> {
        if !self.has_shm {
            return None;
        }
        self.active_shms += 1;
        Some(WlShmId(self.alloc_id()))
    }

    fn shm_destroy(&mut self, _shm: WlShmId) {
        self.active_shms = self.active_shms.saturating_sub(1);
    }

    fn interface_get_version(&self, _registry: WlRegistryId, interface: &str) -> u32 {
        match interface {
            "wl_compositor" => self.compositor_version,
            "wp_viewporter" if self.has_viewporter => 1,
            "wl_shm" if self.has_shm => 1,
            _ => 0,
        }
    }

    fn bind_viewporter(&mut self, _registry: WlRegistryId) -> Option<WpViewporterId> {
        if !self.has_viewporter {
            return None;
        }
        self.active_viewporters += 1;
        Some(WpViewporterId(self.alloc_id()))
    }

    fn viewporter_destroy(&mut self, _viewporter: WpViewporterId) {
        self.active_viewporters = self.active_viewporters.saturating_sub(1);
    }

    fn viewporter_get_viewport(
        &mut self,
        _viewporter: WpViewporterId,
        _surface_id: u64,
    ) -> Option<WpViewportId> {
        self.active_viewports += 1;
        Some(WpViewportId(self.alloc_id()))
    }

    fn viewport_destroy(&mut self, _viewport: WpViewportId) {
        self.active_viewports = self.active_viewports.saturating_sub(1);
    }

    fn viewport_set_source(
        &mut self,
        viewport: WpViewportId,
        x_fixed: i32,
        y_fixed: i32,
        width_fixed: i32,
        height_fixed: i32,
    ) {
        self.viewport_sources
            .push((viewport, x_fixed, y_fixed, width_fixed, height_fixed));
    }

    fn viewport_set_destination(&mut self, viewport: WpViewportId, width: u32, height: u32) {
        self.viewport_destinations.push((viewport, width, height));
    }

    fn shm_add_listener(&mut self, _shm: WlShmId) {
        self.shm_listener_attached = true;
    }

    fn shm_create_pool(&mut self, _shm: WlShmId, fd: i32, size: usize) -> Option<WlShmPoolId> {
        if fd < 0 || size == 0 {
            return None;
        }
        Some(WlShmPoolId(self.alloc_id()))
    }

    fn shm_pool_create_buffer(
        &mut self,
        _pool: WlShmPoolId,
        offset: usize,
        width: u32,
        height: u32,
        stride: usize,
        format: u32,
    ) -> Option<WlBufferId> {
        self.created_buffers
            .push((offset, width, height, stride, format));
        Some(WlBufferId(self.alloc_id()))
    }

    fn shm_pool_destroy(&mut self, pool: WlShmPoolId) {
        self.destroyed_pools.push(pool);
    }

    fn buffer_add_listener(&mut self, buffer: WlBufferId, data: BufferData) {
        self.pending_listeners.insert(buffer, data);
    }

    fn buffer_destroy(&mut self, buffer: WlBufferId) {
        self.destroyed_buffers.push(buffer);
    }

    fn surface_attach(&mut self, surface_id: u64, buffer: Option<WlBufferId>, x: i32, y: i32) {
        self.attached_buffers.push((surface_id, buffer, x, y));
    }

    fn surface_damage(&mut self, surface_id: u64, x: i32, y: i32, width: u32, height: u32) {
        self.damaged_rects.push((surface_id, x, y, width, height));
    }

    fn surface_commit(&mut self, surface_id: u64) {
        self.committed_surfaces.push(surface_id);
    }

    fn surface_set_buffer_transform(&mut self, surface_id: u64, transform: WlOutputTransform) {
        self.buffer_transforms.push((surface_id, transform));
    }

    fn display_flush(&mut self, _display_id: u64) {}

    fn display_roundtrip_queue(
        &mut self,
        _display_id: u64,
        _queue: WlEventQueueId,
        shm_logs: &mut Vec<String>,
    ) {
        if self.shm_listener_attached {
            self.shm_listener_attached = false;
            for &fmt in &self.advertised_shm_formats {
                shm_logs.push(format_shm_format_message(fmt));
            }
        }
        let pending: Vec<(WlBufferId, BufferData)> = self.pending_listeners.drain().collect();
        for (buf, data) in pending {
            data.release_cb(self, buf);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_cfg(window_type: VlcWindowType) -> VoutDisplayCfg {
        VoutDisplayCfg {
            display_width: 1280,
            display_height: 720,
            window: VlcWindow {
                window_type,
                display_id: 1,
                surface_id: 42,
            },
        }
    }

    fn sample_format(orientation: VideoOrientation) -> VideoFormat {
        VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"I420"),
            width: 1920,
            height: 1080,
            x_offset: 16,
            y_offset: 8,
            visible_width: 1900,
            visible_height: 1060,
            sar_num: 1,
            sar_den: 1,
            orientation,
        }
    }

    #[test]
    fn test_shm_format_formatting_and_transforms() {
        assert_eq!(
            format_shm_format_message(WL_SHM_FORMAT_XRGB8888),
            "format    1 (0x00000001)"
        );
        let nv12 = u32::from_ne_bytes(*b"NV12");
        assert_eq!(
            format_shm_format_message(nv12),
            format!("format NV12 (0x{nv12:08x})")
        );
        assert_eq!(
            VideoOrientation::LeftBottom.to_wl_transform(),
            WlOutputTransform::Rot90
        );
        assert_eq!(
            VideoOrientation::RightTop.to_wl_transform(),
            WlOutputTransform::Rot270
        );
        assert!(VideoOrientation::LeftBottom.is_swap());
        assert!(!VideoOrientation::BottomRight.is_swap());
        assert_eq!(wl_fixed_from_int(16), 4096);
    }

    #[test]
    fn test_open_rejects_non_wayland_and_rotates_on_v1_compositor() {
        let mut wl = MockWaylandClient::new(1, false);
        let mut fmt = sample_format(VideoOrientation::LeftBottom);

        let err = WaylandShmDisplay::open(
            sample_cfg(VlcWindowType::Other),
            fmt.clone(),
            &mut fmt,
            &mut wl,
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));

        let display = WaylandShmDisplay::open(
            sample_cfg(VlcWindowType::Wayland),
            sample_format(VideoOrientation::LeftBottom),
            &mut fmt,
            &mut wl,
        )
        .expect("Wayland v1 open should succeed");

        assert_eq!(fmt.chroma, VLC_CODEC_BGRX);
        assert_eq!(fmt.orientation, VideoOrientation::TopLeft);
        assert_eq!(fmt.width, 1080);
        assert_eq!(fmt.height, 1920);
        assert_eq!(fmt.visible_width, 1060);
        assert_eq!(fmt.visible_height, 1900);
        assert_eq!(fmt.x_offset, 8);
        assert_eq!(fmt.y_offset, 16);
        assert!(wl.buffer_transforms.is_empty());
        assert_eq!(display.shm_format_logs.len(), 2);

        display.close(&mut wl).expect("clean close");
        assert_eq!(wl.active_queues, 0);
        assert_eq!(wl.active_registries, 0);
        assert_eq!(wl.active_shms, 0);
    }

    #[test]
    fn test_prepare_poor_mans_crop_and_reset_pictures_without_viewporter() {
        let mut wl = MockWaylandClient::new(2, false);
        let source = sample_format(VideoOrientation::TopLeft);
        let mut fmt = source.clone();

        let mut disp = WaylandShmDisplay::open(
            sample_cfg(VlcWindowType::Wayland),
            source,
            &mut fmt,
            &mut wl,
        )
        .expect("open without viewporter");

        assert_eq!(
            wl.buffer_transforms,
            vec![(42, WlOutputTransform::Normal)]
        );
        assert!(disp.update_viewport(&mut wl).is_err());

        let mut reset_fmt = fmt.clone();
        disp.reset_pictures(&mut reset_fmt).expect("reset_pictures");
        assert_eq!(reset_fmt.visible_width, 1280);
        assert_eq!(reset_fmt.visible_height, 720);

        let pic = Arc::new(Picture::new(
            PicturePlane {
                pitch: 1920 * 4,
                lines: 1080,
            },
            PictureBuffer { fd: 7, offset: 64 },
        ));
        disp.prepare(&pic, false, VLC_TICK_0, &mut wl);
        assert_eq!(disp.sys.active_buffers.load(Ordering::Acquire), 1);
        assert_eq!(pic.refcount(), 2);
        // Poor man's crop offset: 64 + 4*16 + (1920*4)*8 = 61568
        assert_eq!(wl.created_buffers[0].0, 64 + 4 * 16 + (1920 * 4) * 8);
        assert_eq!(wl.destroyed_pools.len(), 1);

        disp.display(&pic, &mut wl);
        assert_eq!(disp.sys.active_buffers.load(Ordering::Acquire), 0);
        assert_eq!(pic.refcount(), 1);
        assert_eq!(wl.destroyed_buffers.len(), 1);

        disp.close(&mut wl).expect("close");
    }

    #[test]
    fn test_viewporter_updates_and_close_cleanup() {
        let mut wl = MockWaylandClient::new(4, true);
        let source = sample_format(VideoOrientation::RightTop);
        let mut fmt = source.clone();

        let mut disp = WaylandShmDisplay::open(
            sample_cfg(VlcWindowType::Wayland),
            source,
            &mut fmt,
            &mut wl,
        )
        .expect("open with viewporter");

        assert!(disp.sys.viewport.is_some());
        assert_eq!(
            wl.buffer_transforms,
            vec![(42, WlOutputTransform::Rot270)]
        );

        disp.set_display_size(800, 600, &mut wl)
            .expect("set_display_size with viewport");
        disp.placement_changed(
            Some(VoutDisplayPlace {
                x: 10,
                y: 20,
                width: 640,
                height: 480,
            }),
            &mut wl,
        )
        .expect("placement_changed");

        let last_src = wl.viewport_sources.last().copied().unwrap();
        assert_eq!(
            (last_src.1, last_src.2, last_src.3, last_src.4),
            (
                wl_fixed_from_int(8),
                wl_fixed_from_int(16),
                wl_fixed_from_int(1060),
                wl_fixed_from_int(1900),
            )
        );
        let last_dst = wl.viewport_destinations.last().copied().unwrap();
        assert_eq!((last_dst.1, last_dst.2), (640, 480));

        disp.close(&mut wl).expect("close");
        assert_eq!(wl.active_viewports, 0);
        assert_eq!(wl.active_viewporters, 0);
        assert_eq!(wl.active_shms, 0);
        assert_eq!(wl.active_queues, 0);
    }
}
