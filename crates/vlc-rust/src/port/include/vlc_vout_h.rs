//! Pure-Rust port of `videolan/vlc` `include/vlc_vout.h` (common video output definitions).
//!
//! Upstream provenance:
//! - Source: `include/vlc_vout.h` in `videolan/vlc`
//! - Copyright (C) 1999 - 2008 VLC authors and VideoLAN
//! - Authors: Vincent Seguin, Samuel Hocevar, Olivier Aubert
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::collections::{BTreeSet, VecDeque};

use crate::prelude::*;

/// Horizontal alignment flag: align to the left edge (`VOUT_ALIGN_LEFT`).
pub const VOUT_ALIGN_LEFT: u32 = 0x0001;
/// Horizontal alignment flag: align to the right edge (`VOUT_ALIGN_RIGHT`).
pub const VOUT_ALIGN_RIGHT: u32 = 0x0002;
/// Horizontal alignment bitmask (`VOUT_ALIGN_HMASK`).
pub const VOUT_ALIGN_HMASK: u32 = 0x0003;
/// Vertical alignment flag: align to the top edge (`VOUT_ALIGN_TOP`).
pub const VOUT_ALIGN_TOP: u32 = 0x0004;
/// Vertical alignment flag: align to the bottom edge (`VOUT_ALIGN_BOTTOM`).
pub const VOUT_ALIGN_BOTTOM: u32 = 0x0008;
/// Vertical alignment bitmask (`VOUT_ALIGN_VMASK`).
pub const VOUT_ALIGN_VMASK: u32 = 0x000C;

/// Invalid subpicture channel identifier (`VOUT_SPU_CHANNEL_INVALID`).
pub const VOUT_SPU_CHANNEL_INVALID: isize = -1;
/// Default OSD subpicture channel; automatically cleared (`VOUT_SPU_CHANNEL_OSD`).
pub const VOUT_SPU_CHANNEL_OSD: usize = 0;
/// OSD horizontal slider subpicture channel (`VOUT_SPU_CHANNEL_OSD_HSLIDER`).
pub const VOUT_SPU_CHANNEL_OSD_HSLIDER: usize = 1;
/// OSD vertical slider subpicture channel (`VOUT_SPU_CHANNEL_OSD_VSLIDER`).
pub const VOUT_SPU_CHANNEL_OSD_VSLIDER: usize = 2;
/// Video fade effect subpicture channel (`VOUT_SPU_CHANNEL_VIDEO_FADE`).
pub const VOUT_SPU_CHANNEL_VIDEO_FADE: usize = 3;
/// Number of reserved OSD subpicture channels (`VOUT_SPU_CHANNEL_OSD_COUNT`).
pub const VOUT_SPU_CHANNEL_OSD_COUNT: usize = 4;

/// Bitflag wrapper for `VOUT_ALIGN_*` alignment masks.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VoutAlign(pub u32);

impl VoutAlign {
    /// Creates an alignment value masked to valid horizontal and vertical flags.
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits & (VOUT_ALIGN_HMASK | VOUT_ALIGN_VMASK))
    }

    /// Returns the raw alignment bits.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns only the horizontal alignment bits.
    pub const fn horizontal(self) -> u32 {
        self.0 & VOUT_ALIGN_HMASK
    }

    /// Returns only the vertical alignment bits.
    pub const fn vertical(self) -> u32 {
        self.0 & VOUT_ALIGN_VMASK
    }

    /// Returns `true` if left-aligned.
    pub const fn is_left(self) -> bool {
        (self.0 & VOUT_ALIGN_HMASK) == VOUT_ALIGN_LEFT
    }

    /// Returns `true` if right-aligned.
    pub const fn is_right(self) -> bool {
        (self.0 & VOUT_ALIGN_HMASK) == VOUT_ALIGN_RIGHT
    }

    /// Returns `true` if top-aligned.
    pub const fn is_top(self) -> bool {
        (self.0 & VOUT_ALIGN_VMASK) == VOUT_ALIGN_TOP
    }

    /// Returns `true` if bottom-aligned.
    pub const fn is_bottom(self) -> bool {
        (self.0 & VOUT_ALIGN_VMASK) == VOUT_ALIGN_BOTTOM
    }
}

/// Video output or SPU channel order (`enum vlc_vout_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcVoutOrder {
    /// No specific order (`VLC_VOUT_ORDER_NONE`).
    #[default]
    None = 0,
    /// Primary vout or main SPU channel (`VLC_VOUT_ORDER_PRIMARY`).
    Primary = 1,
    /// Secondary vout or secondary SPU channel (`VLC_VOUT_ORDER_SECONDARY`).
    Secondary = 2,
}

impl TryFrom<i32> for VlcVoutOrder {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::None),
            1 => Ok(Self::Primary),
            2 => Ok(Self::Secondary),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid vlc_vout_order value: {value}"
            ))),
        }
    }
}

/// Stereoscopic display mode (`vlc_stereoscopic_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcStereoscopicMode {
    /// Automatic stereoscopic output (`VIDEO_STEREO_OUTPUT_AUTO`).
    #[default]
    Auto = 0,
    /// Full stereoscopic output (`VIDEO_STEREO_OUTPUT_STEREO`).
    Stereo = 1,
    /// Left eye only (`VIDEO_STEREO_OUTPUT_LEFT_ONLY`).
    LeftOnly = 2,
    /// Right eye only (`VIDEO_STEREO_OUTPUT_RIGHT_ONLY`).
    RightOnly = 3,
    /// Side-by-side stereoscopic layout (`VIDEO_STEREO_OUTPUT_SIDE_BY_SIDE`).
    SideBySide = 4,
}

/// Maximum stereoscopic display mode variant (`VIDEO_STEREO_OUTPUT_MAX`).
pub const VIDEO_STEREO_OUTPUT_MAX: VlcStereoscopicMode = VlcStereoscopicMode::SideBySide;

impl TryFrom<i32> for VlcStereoscopicMode {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Auto),
            1 => Ok(Self::Stereo),
            2 => Ok(Self::LeftOnly),
            3 => Ok(Self::RightOnly),
            4 => Ok(Self::SideBySide),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid vlc_stereoscopic_mode_t value: {value}"
            ))),
        }
    }
}

/// Video format descriptor associated with pictures and snapshots (`video_format_t` subset).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VoutVideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
    pub frame_rate: VlcRational,
}

/// Video picture passed into a video output thread (`picture_t` representation).
#[derive(Debug, Clone, PartialEq)]
pub struct VoutPicture {
    pub format: VoutVideoFormat,
    pub pts: VlcTick,
    pub planes: Vec<Vec<u8>>,
    pub force: bool,
    pub order: VlcVoutOrder,
}

impl VoutPicture {
    /// Creates a new picture with the given format, presentation timestamp, and plane buffers.
    pub fn new(format: VoutVideoFormat, pts: VlcTick, planes: Vec<Vec<u8>>) -> Self {
        Self {
            format,
            pts,
            planes,
            force: false,
            order: VlcVoutOrder::Primary,
        }
    }
}

/// Subpicture overlay passed into a video output thread (`subpicture_t` representation).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VoutSubpicture {
    pub channel: usize,
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemeral: bool,
    pub subtitle: bool,
    pub alignment: VoutAlign,
    pub order: VlcVoutOrder,
    pub payload: Vec<u8>,
}

impl VoutSubpicture {
    /// Creates a subpicture targeted at `channel`.
    pub fn new(channel: usize, start: VlcTick, stop: VlcTick, payload: Vec<u8>) -> Self {
        Self {
            channel,
            start,
            stop,
            ephemeral: false,
            subtitle: false,
            alignment: VoutAlign::default(),
            order: VlcVoutOrder::Primary,
            payload,
        }
    }
}

/// Result of a snapshot capture request (`vout_GetSnapshot`).
#[derive(Debug, Clone, PartialEq)]
pub struct VoutSnapshot {
    /// Encoded image frame when an image format was requested.
    pub image: Option<VlcFrame>,
    /// Raw picture snapshot prior to encoding.
    pub picture: Option<VoutPicture>,
    /// Format of the picture used for the snapshot.
    pub format: VoutVideoFormat,
}

/// Video output thread descriptor (`struct vout_thread_t`).
#[derive(Debug, Clone)]
pub struct VoutThread {
    /// Object name mirroring the embedded `vlc_object_t`.
    pub name: String,
    /// Object identifier mirroring the embedded `vlc_object_t`.
    pub object_id: u64,
    /// Whether `vout_Close` has been called on this thread.
    pub closed: bool,
    /// Primary/secondary display ordering for this vout.
    pub order: VlcVoutOrder,
    /// Active stereoscopic output mode.
    pub stereoscopic_mode: VlcStereoscopicMode,
    /// Pending pictures queued in display order.
    pictures: VecDeque<VoutPicture>,
    /// Most recently displayed presentation timestamp.
    last_displayed_pts: VlcTick,
    /// Queued subpictures across OSD and registered SPU channels.
    subpictures: Vec<VoutSubpicture>,
    /// Dynamically registered SPU channel IDs (`>= VOUT_SPU_CHANNEL_OSD_COUNT`).
    registered_spu_channels: BTreeSet<usize>,
    /// Monotonic allocator cursor for SPU channel IDs.
    next_spu_channel: usize,
}

impl Default for VoutThread {
    fn default() -> Self {
        Self::new("vout", 0)
    }
}

impl VoutThread {
    /// Creates a new open video output thread descriptor.
    pub fn new(name: impl Into<String>, object_id: u64) -> Self {
        Self {
            name: name.into(),
            object_id,
            closed: false,
            order: VlcVoutOrder::Primary,
            stereoscopic_mode: VlcStereoscopicMode::Auto,
            pictures: VecDeque::new(),
            last_displayed_pts: VLC_TICK_INVALID,
            subpictures: Vec::new(),
            registered_spu_channels: BTreeSet::new(),
            next_spu_channel: VOUT_SPU_CHANNEL_OSD_COUNT,
        }
    }

    /// Returns the number of pending pictures in the output queue.
    pub fn pending_picture_count(&self) -> usize {
        self.pictures.len()
    }

    /// Returns a slice-accessible view of queued subpictures.
    pub fn subpictures(&self) -> &[VoutSubpicture] {
        &self.subpictures
    }

    /// Returns the last displayed PTS recorded by this vout.
    pub const fn last_displayed_pts(&self) -> VlcTick {
        self.last_displayed_pts
    }

    /// Advances the displayed state to the next queued picture, updating `last_displayed_pts`.
    pub fn display_next_picture(&mut self) -> Option<VoutPicture> {
        if self.closed {
            return None;
        }
        let pic = self.pictures.pop_front()?;
        if pic.pts != VLC_TICK_INVALID {
            self.last_displayed_pts = pic.pts;
        }
        Some(pic)
    }

    /// Checks whether `channel` is an OSD channel or currently registered SPU channel.
    pub fn is_spu_channel_valid(&self, channel: usize) -> bool {
        channel < VOUT_SPU_CHANNEL_OSD_COUNT || self.registered_spu_channels.contains(&channel)
    }
}

/// Closes and releases a video output thread (`vout_Close`).
pub fn vout_close(vout: &mut VoutThread) {
    vout.closed = true;
    vout.pictures.clear();
    vout.subpictures.clear();
    vout.registered_spu_channels.clear();
}

/// Captures a snapshot from the video output thread (`vout_GetSnapshot`).
///
/// When `image_format` is `Some(fmt)`, an encoded `VlcFrame` payload is populated
/// with the concatenated picture plane bytes and `pts` metadata. Returns `Err(VlcError::Timeout)`
/// if no picture is currently available or `timeout < 0`, and `Err(VlcError::NoObj)` if closed.
pub fn vout_get_snapshot(
    vout: &VoutThread,
    image_format: Option<&str>,
    timeout: VlcTick,
) -> VlcResult<VoutSnapshot> {
    if vout.closed {
        return Err(VlcError::NoObj);
    }
    if timeout < 0 {
        return Err(VlcError::InvalidArg("negative snapshot timeout".to_string()));
    }
    let picture = vout.pictures.back().cloned().ok_or(VlcError::Timeout)?;
    let format = picture.format.clone();
    let image = match image_format {
        Some(fmt) => {
            if fmt.is_empty() {
                return Err(VlcError::InvalidArg(
                    "snapshot format string must not be empty".to_string(),
                ));
            }
            let total_len: usize = picture.planes.iter().map(Vec::len).sum();
            let mut bytes = Vec::with_capacity(total_len);
            for plane in &picture.planes {
                bytes.extend_from_slice(plane);
            }
            let mut frame = VlcFrame::new(bytes);
            frame.pts = picture.pts;
            Some(frame)
        }
        None => None,
    };

    Ok(VoutSnapshot {
        image,
        picture: Some(picture),
        format,
    })
}

/// Sends a picture to the video output thread (`vout_PutPicture`).
pub fn vout_put_picture(vout: &mut VoutThread, picture: VoutPicture) -> VlcResult<()> {
    if vout.closed {
        return Err(VlcError::NoObj);
    }
    if vout.last_displayed_pts == VLC_TICK_INVALID && picture.pts != VLC_TICK_INVALID {
        vout.last_displayed_pts = picture.pts;
    }
    vout.pictures.push_back(picture);
    Ok(())
}

/// Sends a subpicture to the video output thread (`vout_PutSubpicture`).
pub fn vout_put_subpicture(vout: &mut VoutThread, subpicture: VoutSubpicture) -> VlcResult<()> {
    if vout.closed {
        return Err(VlcError::NoObj);
    }
    if !vout.is_spu_channel_valid(subpicture.channel) {
        return Err(VlcError::InvalidArg(format!(
            "unregistered SPU channel: {}",
            subpicture.channel
        )));
    }
    if subpicture.channel == VOUT_SPU_CHANNEL_OSD {
        vout.subpictures
            .retain(|existing| existing.channel != VOUT_SPU_CHANNEL_OSD);
    }
    vout.subpictures.push(subpicture);
    Ok(())
}

/// Registers a new dynamic subpicture channel and returns its ID (`vout_RegisterSubpictureChannel`).
pub fn vout_register_subpicture_channel(vout: &mut VoutThread) -> VlcResult<usize> {
    if vout.closed {
        return Err(VlcError::NoObj);
    }
    let mut candidate = vout.next_spu_channel.max(VOUT_SPU_CHANNEL_OSD_COUNT);
    while vout.registered_spu_channels.contains(&candidate) {
        candidate = candidate
            .checked_add(1)
            .ok_or_else(|| VlcError::Generic("SPU channel ID space exhausted".to_string()))?;
    }
    vout.registered_spu_channels.insert(candidate);
    vout.next_spu_channel = candidate.saturating_add(1);
    Ok(candidate)
}

/// Unregisters a previously registered dynamic subpicture channel (`vout_UnregisterSubpictureChannel`).
pub fn vout_unregister_subpicture_channel(
    vout: &mut VoutThread,
    channel: usize,
) -> VlcResult<()> {
    if channel < VOUT_SPU_CHANNEL_OSD_COUNT {
        return Err(VlcError::InvalidArg(format!(
            "cannot unregister reserved OSD channel: {channel}"
        )));
    }
    if !vout.registered_spu_channels.remove(&channel) {
        return Err(VlcError::NotFound(format!(
            "SPU channel {channel} is not registered"
        )));
    }
    vout_flush_subpicture_channel(vout, channel);
    Ok(())
}

/// Flushes all pending subpictures belonging to `channel` (`vout_FlushSubpictureChannel`).
pub fn vout_flush_subpicture_channel(vout: &mut VoutThread, channel: usize) {
    vout.subpictures.retain(|spu| spu.channel != channel);
}

/// Ensures that all ready/displayed pictures have at most `date` (`vout_Flush`).
///
/// When `date == VLC_TICK_INVALID`, all pending pictures are cleared.
/// Returns the last displayed PTS prior to the flush.
pub fn vout_flush(vout: &mut VoutThread, date: VlcTick) -> VlcTick {
    let prev_displayed = vout.last_displayed_pts;
    if date == VLC_TICK_INVALID {
        vout.pictures.clear();
    } else {
        vout.pictures
            .retain(|pic| pic.pts != VLC_TICK_INVALID && pic.pts <= date);
    }
    prev_displayed
}

/// Empties all pending pictures in the video output thread (`vout_FlushAll`).
pub fn vout_flush_all(vout: &mut VoutThread) -> VlcTick {
    vout_flush(vout, VLC_TICK_INVALID)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_format() -> VoutVideoFormat {
        VoutVideoFormat {
            chroma: VlcFourcc::from_bytes(*b"I420"),
            width: 1920,
            height: 1080,
            visible_width: 1920,
            visible_height: 1080,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::new(60, 1),
        }
    }

    #[test]
    fn alignment_flags_and_masks() {
        let align = VoutAlign::from_bits(VOUT_ALIGN_RIGHT | VOUT_ALIGN_BOTTOM | 0xF000);
        assert_eq!(align.horizontal(), VOUT_ALIGN_RIGHT);
        assert_eq!(align.vertical(), VOUT_ALIGN_BOTTOM);
        assert!(align.is_right());
        assert!(!align.is_left());
        assert!(align.is_bottom());
        assert!(!align.is_top());
        assert_eq!(align.bits(), VOUT_ALIGN_RIGHT | VOUT_ALIGN_BOTTOM);
    }

    #[test]
    fn order_and_stereoscopic_mode_conversions() {
        assert_eq!(VlcVoutOrder::try_from(0), Ok(VlcVoutOrder::None));
        assert_eq!(VlcVoutOrder::try_from(1), Ok(VlcVoutOrder::Primary));
        assert_eq!(VlcVoutOrder::try_from(2), Ok(VlcVoutOrder::Secondary));
        assert!(VlcVoutOrder::try_from(3).is_err());

        assert_eq!(
            VlcStereoscopicMode::try_from(4),
            Ok(VIDEO_STEREO_OUTPUT_MAX)
        );
        assert!(VlcStereoscopicMode::try_from(-1).is_err());
        assert_eq!(VOUT_SPU_CHANNEL_INVALID, -1);
        assert_eq!(VOUT_SPU_CHANNEL_OSD_COUNT, 4);
    }

    #[test]
    fn picture_queue_flush_and_flush_all() {
        let mut vout = VoutThread::new("test-vout", 42);
        let fmt = sample_format();
        vout_put_picture(&mut vout, VoutPicture::new(fmt.clone(), vlc_tick_from_ms(10), vec![vec![1]]))
            .expect("put pic 10ms");
        vout_put_picture(&mut vout, VoutPicture::new(fmt.clone(), vlc_tick_from_ms(20), vec![vec![2]]))
            .expect("put pic 20ms");
        vout_put_picture(&mut vout, VoutPicture::new(fmt, vlc_tick_from_ms(30), vec![vec![3]]))
            .expect("put pic 30ms");

        assert_eq!(vout.pending_picture_count(), 3);
        let displayed = vout.display_next_picture().expect("display first picture");
        assert_eq!(displayed.pts, vlc_tick_from_ms(10));

        let last_pts = vout_flush(&mut vout, vlc_tick_from_ms(20));
        assert_eq!(last_pts, vlc_tick_from_ms(10));
        assert_eq!(vout.pending_picture_count(), 1);

        let cleared_pts = vout_flush_all(&mut vout);
        assert_eq!(cleared_pts, vlc_tick_from_ms(10));
        assert_eq!(vout.pending_picture_count(), 0);
    }

    #[test]
    fn subpicture_channel_lifecycle() {
        let mut vout = VoutThread::default();
        let ch = vout_register_subpicture_channel(&mut vout).expect("register spu channel");
        assert!(ch >= VOUT_SPU_CHANNEL_OSD_COUNT);

        vout_put_subpicture(
            &mut vout,
            VoutSubpicture::new(ch, VLC_TICK_0, vlc_tick_from_sec(1), vec![0xAA]),
        )
        .expect("put subpicture on registered channel");
        vout_put_subpicture(
            &mut vout,
            VoutSubpicture::new(VOUT_SPU_CHANNEL_OSD, VLC_TICK_0, vlc_tick_from_sec(1), vec![0x01]),
        )
        .expect("put osd subpicture");
        assert_eq!(vout.subpictures().len(), 2);

        vout_flush_subpicture_channel(&mut vout, ch);
        assert_eq!(vout.subpictures().len(), 1);

        vout_unregister_subpicture_channel(&mut vout, ch).expect("unregister channel");
        assert!(
            vout_put_subpicture(
                &mut vout,
                VoutSubpicture::new(ch, VLC_TICK_0, vlc_tick_from_sec(1), vec![0xBB]),
            )
            .is_err()
        );
    }

    #[test]
    fn snapshot_and_close_behavior() {
        let mut vout = VoutThread::new("snap-vout", 7);
        assert_eq!(
            vout_get_snapshot(&vout, Some("png"), vlc_tick_from_ms(100)),
            Err(VlcError::Timeout)
        );

        let pic = VoutPicture::new(
            sample_format(),
            vlc_tick_from_ms(50),
            vec![vec![1, 2], vec![3, 4]],
        );
        vout_put_picture(&mut vout, pic).expect("queue snapshot source");

        let snap = vout_get_snapshot(&vout, Some("png"), vlc_tick_from_ms(100))
            .expect("capture snapshot");
        assert_eq!(snap.format.width, 1920);
        let frame = snap.image.expect("encoded snapshot frame");
        assert_eq!(frame.data, vec![1, 2, 3, 4]);
        assert_eq!(frame.pts, vlc_tick_from_ms(50));

        vout_close(&mut vout);
        assert!(vout.closed);
        assert_eq!(
            vout_get_snapshot(&vout, None, 0),
            Err(VlcError::NoObj)
        );
    }
}
