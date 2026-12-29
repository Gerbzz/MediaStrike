//! Pure-Rust port of `videolan/vlc` (`modules/demux/adaptive/plumbing/FakeESOutID.hpp`).
//!
//! Copyright (C) 2015 VideoLAN and VLC Authors
//!
//! Upstream provenance: GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// FourCC for H.264 / AVC elementary streams (`VLC_CODEC_H264`).
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
/// FourCC for H.265 / HEVC elementary streams (`VLC_CODEC_HEVC`).
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
/// FourCC for VC-1 elementary streams (`VLC_CODEC_VC1`).
pub const VLC_CODEC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"VC-1");
/// FourCC for AV1 elementary streams (`VLC_CODEC_AV1`).
pub const VLC_CODEC_AV1: VlcFourcc = VlcFourcc::from_bytes(*b"av01");

static NEXT_SRC_ID: AtomicU32 = AtomicU32::new(1);

/// Simplified elementary stream kind (`adaptive::EsType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EsType {
    Video,
    Audio,
    #[default]
    Other,
}

impl From<EsCategory> for EsType {
    fn from(cat: EsCategory) -> Self {
        match cat {
            EsCategory::Video => Self::Video,
            EsCategory::Audio => Self::Audio,
            EsCategory::Unknown | EsCategory::Spu | EsCategory::Data => Self::Other,
        }
    }
}

/// Unique source stream identifier (`adaptive::SrcID`).
///
/// Generated monotonically via [`SrcID::make`], with `0` reserved for
/// [`SrcID::dummy`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct SrcID {
    id: u32,
}

impl SrcID {
    /// Allocates a new non-dummy source identifier (`SrcID::make()`).
    pub fn make() -> Self {
        let id = NEXT_SRC_ID
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |cur| {
                let next = cur.wrapping_add(1);
                Some(if next == 0 { 1 } else { next })
            })
            .unwrap_or(1);
        Self { id }
    }

    /// Returns the sentinel dummy source identifier (`SrcID::dummy()`).
    pub const fn dummy() -> Self {
        Self { id: 0 }
    }

    /// Wraps a raw numeric identifier.
    pub const fn from_raw(id: u32) -> Self {
        Self { id }
    }

    /// Returns the raw numeric identifier.
    pub const fn raw(self) -> u32 {
        self.id
    }

    /// Returns `true` if this is the dummy sentinel (`0`).
    pub const fn is_dummy(self) -> bool {
        self.id == 0
    }
}

impl Default for SrcID {
    fn default() -> Self {
        Self::dummy()
    }
}

/// Opaque handle representing a downstream VLC elementary stream (`es_out_id_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct RealEsId(pub u64);

/// Audio stream parameters (`audio_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub channels: u8,
    pub physical_channels: u16,
    pub chan_mode: u8,
    pub channel_type: u8,
    pub bitspersample: u32,
    pub blockalign: u32,
}

impl AudioFormat {
    /// Mirrors audio similarity checks in `es_format_IsSimilar`.
    pub fn is_similar(&self, other: &Self) -> bool {
        if self.format.0 != 0 && other.format.0 != 0 && self.format != other.format {
            return false;
        }
        self.channel_type == other.channel_type
            && self.rate == other.rate
            && self.channels == other.channels
            && self.physical_channels == other.physical_channels
            && self.chan_mode == other.chan_mode
    }
}

/// Video stream parameters (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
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
    pub orientation: u8,
    pub multiview_mode: u8,
}

impl VideoFormat {
    /// Mirrors `video_format_IsSimilar` for resolved chromas and geometry.
    pub fn is_similar(&self, other: &Self, self_chroma: VlcFourcc, other_chroma: VlcFourcc) -> bool {
        if self_chroma != other_chroma {
            return false;
        }
        if self.width != other.width
            || self.height != other.height
            || self.visible_width != other.visible_width
            || self.visible_height != other.visible_height
            || self.x_offset != other.x_offset
            || self.y_offset != other.y_offset
        {
            return false;
        }
        if self.orientation != other.orientation || self.multiview_mode != other.multiview_mode {
            return false;
        }
        if self.sar.num != 0
            && self.sar.den != 0
            && other.sar.num != 0
            && other.sar.den != 0
            && u64::from(self.sar.num) * u64::from(other.sar.den)
                != u64::from(other.sar.num) * u64::from(self.sar.den)
        {
            return false;
        }
        true
    }
}

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub priority: i32,
    pub bitrate: u32,
    pub profile: i32,
    pub level: i32,
    pub extra: Vec<u8>,
    pub language: Option<String>,
    pub description: Option<String>,
    pub audio: AudioFormat,
    pub video: VideoFormat,
}

impl EsFormat {
    /// Creates an [`EsFormat`] with the given category and codec FourCC.
    pub fn new(category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            category,
            codec,
            ..Self::default()
        }
    }

    /// Mirrors `es_format_IsSimilar` from `src/misc/es_format.c`.
    pub fn is_similar(&self, other: &Self) -> bool {
        if self.category != other.category || self.codec != other.codec {
            return false;
        }

        match self.category {
            EsCategory::Audio => {
                self.profile == other.profile && self.audio.is_similar(&other.audio)
            }
            EsCategory::Video => {
                if self.profile != other.profile {
                    return false;
                }
                let c1 = if self.video.chroma.0 != 0 {
                    self.video.chroma
                } else {
                    self.codec
                };
                let c2 = if other.video.chroma.0 != 0 {
                    other.video.chroma
                } else {
                    other.codec
                };
                self.video.is_similar(&other.video, c1, c2)
            }
            EsCategory::Spu | EsCategory::Data | EsCategory::Unknown => true,
        }
    }
}

/// Callback sink representing `adaptive::FakeESOut` operations invoked by [`FakeESOutID`].
pub trait FakeEsOutSink {
    /// Creates or recycles a real downstream ES ID for `id` (`createOrRecycleRealEsID`).
    fn create_or_recycle_real_es_id(&mut self, id: &mut FakeESOutID);
    /// Marks `id` for recycling (`recycle`).
    fn recycle(&mut self, id: &mut FakeESOutID);
    /// Forwards an elementary stream frame through `FakeESOut` (`sendData`).
    fn send_data(&mut self, id: &FakeESOutID, frame: VlcFrame);
}

/// Abstract interface for fake ES output identifiers (`adaptive::AbstractFakeESOutID`).
pub trait AbstractFakeESOutID {
    /// Returns the bound real downstream ES ID, if any (`realESID`).
    fn real_es_id(&self) -> Option<RealEsId>;
    /// Requests creation or recycling of the downstream ES ID (`create`).
    fn create(&mut self);
    /// Requests recycling / release of the downstream ES ID (`release`).
    fn release(&mut self);
    /// Sends a demuxed frame to the downstream ES output (`sendData`).
    fn send_data(&mut self, frame: VlcFrame);
    /// Returns the simplified stream category (`esType`).
    fn es_type(&self) -> EsType;
}

/// Concrete fake ES output identifier (`adaptive::FakeESOutID`).
pub struct FakeESOutID {
    fakeesout: Option<Arc<Mutex<dyn FakeEsOutSink + Send>>>,
    p_real_es_id: Option<RealEsId>,
    fmt: EsFormat,
    pending_delete: bool,
    srcid: SrcID,
}

impl FakeESOutID {
    /// Constructs a [`FakeESOutID`] bound to `fakeesout` with a freshly generated [`SrcID`].
    pub fn new(fakeesout: Arc<Mutex<dyn FakeEsOutSink + Send>>, fmt: EsFormat) -> Self {
        Self {
            fakeesout: Some(fakeesout),
            p_real_es_id: None,
            fmt,
            pending_delete: false,
            srcid: SrcID::make(),
        }
    }

    /// Constructs a [`FakeESOutID`] bound to `fakeesout` with an explicit [`SrcID`].
    pub fn with_src_id(
        fakeesout: Arc<Mutex<dyn FakeEsOutSink + Send>>,
        fmt: EsFormat,
        srcid: SrcID,
    ) -> Self {
        Self {
            fakeesout: Some(fakeesout),
            p_real_es_id: None,
            fmt,
            pending_delete: false,
            srcid,
        }
    }

    /// Constructs an unbound [`FakeESOutID`] using a freshly generated [`SrcID`].
    ///
    /// Useful when callers drive lifecycle methods explicitly via [`Self::create_with`],
    /// [`Self::release_with`], and [`Self::send_data_with`].
    pub fn standalone(fmt: EsFormat) -> Self {
        Self {
            fakeesout: None,
            p_real_es_id: None,
            fmt,
            pending_delete: false,
            srcid: SrcID::make(),
        }
    }

    /// Constructs an unbound [`FakeESOutID`] with an explicit [`SrcID`].
    pub fn standalone_with_src_id(fmt: EsFormat, srcid: SrcID) -> Self {
        Self {
            fakeesout: None,
            p_real_es_id: None,
            fmt,
            pending_delete: false,
            srcid,
        }
    }

    /// Sets or clears the bound downstream `es_out_id_t` handle (`setRealESID`).
    pub fn set_real_es_id(&mut self, real_es_id: Option<RealEsId>) {
        self.p_real_es_id = real_es_id;
    }

    /// Returns the bound downstream `es_out_id_t` handle (`realESID`).
    pub fn real_es_id(&self) -> Option<RealEsId> {
        self.p_real_es_id
    }

    /// Returns the elementary stream format descriptor (`getFmt`).
    pub fn get_fmt(&self) -> &EsFormat {
        &self.fmt
    }

    /// Returns the source identifier associated with this ES ID.
    pub fn src_id(&self) -> SrcID {
        self.srcid
    }

    /// Returns the simplified stream category (`esType`).
    pub fn es_type(&self) -> EsType {
        EsType::from(self.fmt.category)
    }

    /// Delegates creation/recycling to the attached [`FakeEsOutSink`] (`create`).
    pub fn create(&mut self) {
        if let Some(sink) = self.fakeesout.clone() {
            if let Ok(mut guard) = sink.lock() {
                guard.create_or_recycle_real_es_id(self);
            }
        }
    }

    /// Delegates creation/recycling to an explicit [`FakeEsOutSink`].
    pub fn create_with(&mut self, sink: &mut dyn FakeEsOutSink) {
        sink.create_or_recycle_real_es_id(self);
    }

    /// Delegates recycling to the attached [`FakeEsOutSink`] (`release`).
    pub fn release(&mut self) {
        if let Some(sink) = self.fakeesout.clone() {
            if let Ok(mut guard) = sink.lock() {
                guard.recycle(self);
            }
        }
    }

    /// Delegates recycling to an explicit [`FakeEsOutSink`].
    pub fn release_with(&mut self, sink: &mut dyn FakeEsOutSink) {
        sink.recycle(self);
    }

    /// Sends a demuxed frame to the attached [`FakeEsOutSink`] (`sendData`).
    pub fn send_data(&mut self, frame: VlcFrame) {
        if let Some(sink) = self.fakeesout.clone() {
            if let Ok(mut guard) = sink.lock() {
                guard.send_data(self, frame);
            }
        }
    }

    /// Sends a demuxed frame to an explicit [`FakeEsOutSink`].
    pub fn send_data_with(&self, sink: &mut dyn FakeEsOutSink, frame: VlcFrame) {
        sink.send_data(self, frame);
    }

    /// Checks whether another [`FakeESOutID`] can reuse the same real ES (`isCompatible`).
    pub fn is_compatible(&self, other: &FakeESOutID) -> bool {
        if other.srcid != self.srcid {
            return false;
        }

        if other.fmt.category != self.fmt.category
            || self.fmt.codec != other.fmt.codec
            || self.fmt.original_fourcc != other.fmt.original_fourcc
        {
            return false;
        }

        if self.fmt.extra.is_empty() != other.fmt.extra.is_empty() {
            return false;
        }

        if self.fmt.profile != other.fmt.profile || self.fmt.level != other.fmt.level {
            return false;
        }

        if matches!(
            self.fmt.codec,
            VLC_CODEC_H264 | VLC_CODEC_HEVC | VLC_CODEC_VC1 | VLC_CODEC_AV1
        ) {
            if !self.fmt.extra.is_empty() && self.fmt.extra.len() == other.fmt.extra.len() {
                self.fmt.extra == other.fmt.extra
            } else {
                // No extradata (or different length); cannot verify codec config compatibility.
                false
            }
        } else {
            if self.fmt.category == EsCategory::Audio {
                // Reject audio streams with different or mismatched rates/extradata.
                if self.fmt.audio.rate != other.fmt.audio.rate {
                    return false;
                }
                if !self.fmt.extra.is_empty() && self.fmt.extra != other.fmt.extra {
                    return false;
                }
            }

            other.fmt.is_similar(&self.fmt)
        }
    }

    /// Marks this ID as already scheduled for deletion so delete is not queued twice.
    pub fn set_scheduled_for_deletion(&mut self) {
        self.pending_delete = true;
    }

    /// Returns `true` if deletion has already been scheduled for this ID.
    pub fn scheduled_for_deletion(&self) -> bool {
        self.pending_delete
    }
}

impl AbstractFakeESOutID for FakeESOutID {
    fn real_es_id(&self) -> Option<RealEsId> {
        FakeESOutID::real_es_id(self)
    }

    fn create(&mut self) {
        FakeESOutID::create(self);
    }

    fn release(&mut self) {
        FakeESOutID::release(self);
    }

    fn send_data(&mut self, frame: VlcFrame) {
        FakeESOutID::send_data(self, frame);
    }

    fn es_type(&self) -> EsType {
        FakeESOutID::es_type(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockSink {
        next_real_id: u64,
        created_count: usize,
        recycled_count: usize,
        sent_frames: Vec<(Option<RealEsId>, Vec<u8>)>,
    }

    impl FakeEsOutSink for MockSink {
        fn create_or_recycle_real_es_id(&mut self, id: &mut FakeESOutID) {
            self.created_count += 1;
            self.next_real_id += 1;
            id.set_real_es_id(Some(RealEsId(self.next_real_id)));
        }

        fn recycle(&mut self, id: &mut FakeESOutID) {
            self.recycled_count += 1;
            id.set_real_es_id(None);
        }

        fn send_data(&mut self, id: &FakeESOutID, frame: VlcFrame) {
            self.sent_frames.push((id.real_es_id(), frame.data));
        }
    }

    #[test]
    fn es_type_maps_from_es_category() {
        assert_eq!(EsType::from(EsCategory::Video), EsType::Video);
        assert_eq!(EsType::from(EsCategory::Audio), EsType::Audio);
        assert_eq!(EsType::from(EsCategory::Spu), EsType::Other);
        assert_eq!(EsType::from(EsCategory::Data), EsType::Other);
        assert_eq!(EsType::from(EsCategory::Unknown), EsType::Other);
    }

    #[test]
    fn src_id_and_deletion_state_transitions() {
        let dummy = SrcID::dummy();
        let a = SrcID::make();
        let b = SrcID::make();
        assert!(dummy.is_dummy());
        assert!(!a.is_dummy());
        assert_ne!(a, dummy);
        assert_ne!(a, b);

        let fmt = EsFormat::new(EsCategory::Spu, VlcFourcc::from_bytes(*b"subt"));
        let mut id = FakeESOutID::standalone_with_src_id(fmt, a);
        assert_eq!(id.src_id(), a);
        assert_eq!(id.es_type(), EsType::Other);
        assert_eq!(id.real_es_id(), None);
        assert!(!id.scheduled_for_deletion());

        id.set_scheduled_for_deletion();
        assert!(id.scheduled_for_deletion());
    }

    #[test]
    fn lifecycle_delegates_through_abstract_trait() {
        let sink = Arc::new(Mutex::new(MockSink::default()));
        let fmt = EsFormat::new(EsCategory::Video, VLC_CODEC_H264);
        let mut id = FakeESOutID::new(sink.clone(), fmt);

        let iface: &mut dyn AbstractFakeESOutID = &mut id;
        assert_eq!(iface.es_type(), EsType::Video);
        assert_eq!(iface.real_es_id(), None);

        iface.create();
        assert_eq!(iface.real_es_id(), Some(RealEsId(1)));

        iface.send_data(VlcFrame::new(vec![0x00, 0x00, 0x01, 0x65]));
        iface.release();
        assert_eq!(iface.real_es_id(), None);

        let guard = sink.lock().unwrap();
        assert_eq!(guard.created_count, 1);
        assert_eq!(guard.recycled_count, 1);
        assert_eq!(
            guard.sent_frames,
            vec![(Some(RealEsId(1)), vec![0x00, 0x00, 0x01, 0x65])]
        );
    }

    #[test]
    fn compatibility_checks_srcid_codec_extradata_and_audio_rate() {
        let src = SrcID::make();
        let other_src = SrcID::make();

        let mut h264_a = EsFormat::new(EsCategory::Video, VLC_CODEC_H264);
        h264_a.profile = 100;
        h264_a.level = 41;
        h264_a.extra = vec![1, 2, 3, 4];

        let mut h264_b = h264_a.clone();
        let id_a = FakeESOutID::standalone_with_src_id(h264_a, src);
        let id_b = FakeESOutID::standalone_with_src_id(h264_b.clone(), src);
        let id_diff_src = FakeESOutID::standalone_with_src_id(h264_b.clone(), other_src);

        assert!(id_a.is_compatible(&id_b));
        assert!(!id_a.is_compatible(&id_diff_src));

        h264_b.extra = vec![1, 2, 3, 5];
        let id_diff_extra = FakeESOutID::standalone_with_src_id(h264_b, src);
        assert!(!id_a.is_compatible(&id_diff_extra));

        let mut aac_a = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));
        aac_a.audio.rate = 48_000;
        aac_a.audio.channels = 2;
        aac_a.extra = vec![0x11, 0x90];

        let mut aac_b = aac_a.clone();
        let id_aac_a = FakeESOutID::standalone_with_src_id(aac_a, src);
        let id_aac_b = FakeESOutID::standalone_with_src_id(aac_b.clone(), src);
        assert!(id_aac_a.is_compatible(&id_aac_b));

        aac_b.audio.rate = 44_100;
        let id_aac_mismatch = FakeESOutID::standalone_with_src_id(aac_b, src);
        assert!(!id_aac_a.is_compatible(&id_aac_mismatch));
    }
}
