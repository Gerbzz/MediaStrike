//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/plumbing/FakeESOutID.cpp`
//! (with paired interface declarations from `modules/demux/adaptive/plumbing/FakeESOutID.hpp`).
//!
//! Upstream copyright & license provenance:
//! Copyright © 2015 VideoLAN and VLC Authors
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`).

#[allow(unused_imports)]
use crate::prelude::*;
use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};

/// FourCC constant for H.264 / AVC (`VLC_CODEC_H264`).
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
/// FourCC constant for HEVC / H.265 (`VLC_CODEC_HEVC`).
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
/// FourCC constant for VC-1 (`VLC_CODEC_VC1`).
pub const VLC_CODEC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"VC-1");
/// FourCC constant for AV1 (`VLC_CODEC_AV1`).
pub const VLC_CODEC_AV1: VlcFourcc = VlcFourcc::from_bytes(*b"av01");

/// High-level elementary stream kind exposed by `FakeEsOutId::es_type` (`adaptive::EsType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum EsType {
    Video,
    Audio,
    Other,
}

/// Opaque handle representing an underlying VLC `es_out_id_t *`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct RealEsOutId(pub usize);

/// Global monotonic counter backing [`SrcId::make`].
static SRC_ID_NEXT: AtomicU32 = AtomicU32::new(0);

/// Source stream identifier (`adaptive::SrcID`) used to guard ES compatibility across switches.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct SrcId(u32);

impl SrcId {
    /// Allocates a new unique `SrcId` (`SrcID::make()`).
    pub fn make() -> Self {
        let next = SRC_ID_NEXT.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
        Self(next)
    }

    /// Returns the dummy sentinel `SrcId(0)` (`SrcID::dummy()`).
    pub const fn dummy() -> Self {
        Self(0)
    }

    /// Returns the underlying integer value.
    pub const fn raw(self) -> u32 {
        self.0
    }
}

impl Default for SrcId {
    fn default() -> Self {
        Self::dummy()
    }
}

/// Audio elementary stream parameters (`audio_format_t`) used in format similarity checks.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub channel_type: u32,
    pub rate: u32,
    pub channels: u8,
    pub physical_channels: u16,
    pub chan_mode: u16,
}

/// Video elementary stream parameters (`video_format_t`) used in format similarity checks.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub orientation: u32,
    pub multiview_mode: u32,
}

impl VideoFormat {
    /// Mirrors `video_format_IsSimilar` from `src/misc/es_format.c`.
    pub fn is_similar(&self, other: &Self) -> bool {
        if self.chroma != other.chroma {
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
        if (self.sar_num as u64) * (other.sar_den as u64)
            != (other.sar_num as u64) * (self.sar_den as u64)
        {
            return false;
        }
        if self.orientation != other.orientation || self.multiview_mode != other.multiview_mode {
            return false;
        }
        true
    }
}

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub profile: i32,
    pub level: i32,
    pub extra: Vec<u8>,
    pub audio: AudioFormat,
    pub video: VideoFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self::new(EsCategory::Unknown, VlcFourcc::default())
    }
}

impl EsFormat {
    /// Initializes an `EsFormat` matching `es_format_Init(fmt, i_cat, i_codec)`.
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            original_fourcc: VlcFourcc::default(),
            profile: -1,
            level: -1,
            extra: Vec::new(),
            audio: AudioFormat::default(),
            video: VideoFormat::default(),
        }
    }

    /// Mirrors `es_format_IsSimilar` from `src/misc/es_format.c`.
    pub fn is_similar(&self, other: &Self) -> bool {
        if self.cat != other.cat || self.codec != other.codec {
            return false;
        }

        match self.cat {
            EsCategory::Audio => {
                let a1 = &self.audio;
                let a2 = &other.audio;
                if a1.format.0 != 0 && a2.format.0 != 0 && a1.format != a2.format {
                    return false;
                }
                if a1.channel_type != a2.channel_type
                    || a1.rate != a2.rate
                    || a1.channels != a2.channels
                    || a1.physical_channels != a2.physical_channels
                    || a1.chan_mode != a2.chan_mode
                {
                    return false;
                }
                self.profile == other.profile
            }
            EsCategory::Video => {
                if self.profile != other.profile {
                    return false;
                }
                let mut v1 = self.video;
                let mut v2 = other.video;
                if v1.chroma.0 == 0 {
                    v1.chroma = self.codec;
                }
                if v2.chroma.0 == 0 {
                    v2.chroma = other.codec;
                }
                v1.is_similar(&v2)
            }
            EsCategory::Spu | EsCategory::Data | EsCategory::Unknown => true,
        }
    }
}

/// Sink interface implemented by `FakeESOut` to service `FakeEsOutId` lifecycle and data routing.
pub trait FakeEsOutSink {
    fn create_or_recycle_real_es_id(&mut self, es_id: &mut FakeEsOutId);
    fn recycle(&mut self, es_id: &mut FakeEsOutId);
    fn send_data(&mut self, es_id: &FakeEsOutId, block: VlcFrame);
}

/// Abstract fake ES output identifier interface (`adaptive::AbstractFakeESOutID`).
pub trait AbstractFakeEsOutId {
    fn real_es_id(&self) -> Option<RealEsOutId>;
    fn create(&mut self);
    fn release(&mut self);
    fn send_data(&self, block: VlcFrame);
    fn es_type(&self) -> EsType;
}

/// Pure-Rust port of `adaptive::FakeESOutID`.
#[derive(Clone)]
pub struct FakeEsOutId {
    fake_es_out: Option<Rc<RefCell<dyn FakeEsOutSink>>>,
    real_es_id: Option<RealEsOutId>,
    fmt: EsFormat,
    pending_delete: bool,
    src_id: SrcId,
}

impl fmt::Debug for FakeEsOutId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FakeEsOutId")
            .field("has_sink", &self.fake_es_out.is_some())
            .field("real_es_id", &self.real_es_id)
            .field("fmt", &self.fmt)
            .field("pending_delete", &self.pending_delete)
            .field("src_id", &self.src_id)
            .finish()
    }
}

impl FakeEsOutId {
    /// Creates an unbound `FakeEsOutId` with a freshly generated [`SrcId`]
    /// (`FakeESOutID(FakeESOut *, const es_format_t *)`).
    pub fn new(fmt: &EsFormat) -> Self {
        Self {
            fake_es_out: None,
            real_es_id: None,
            fmt: fmt.clone(),
            pending_delete: false,
            src_id: SrcId::make(),
        }
    }

    /// Creates an unbound `FakeEsOutId` with an explicit [`SrcId`]
    /// (`FakeESOutID(FakeESOut *, const es_format_t *, const SrcID &)`).
    pub fn with_src_id(fmt: &EsFormat, src_id: SrcId) -> Self {
        Self {
            fake_es_out: None,
            real_es_id: None,
            fmt: fmt.clone(),
            pending_delete: false,
            src_id,
        }
    }

    /// Creates a `FakeEsOutId` bound to a [`FakeEsOutSink`] with a fresh [`SrcId`].
    pub fn with_sink(sink: Rc<RefCell<dyn FakeEsOutSink>>, fmt: &EsFormat) -> Self {
        Self {
            fake_es_out: Some(sink),
            real_es_id: None,
            fmt: fmt.clone(),
            pending_delete: false,
            src_id: SrcId::make(),
        }
    }

    /// Creates a `FakeEsOutId` bound to a [`FakeEsOutSink`] with an explicit [`SrcId`].
    pub fn with_sink_and_src_id(
        sink: Rc<RefCell<dyn FakeEsOutSink>>,
        fmt: &EsFormat,
        src_id: SrcId,
    ) -> Self {
        Self {
            fake_es_out: Some(sink),
            real_es_id: None,
            fmt: fmt.clone(),
            pending_delete: false,
            src_id,
        }
    }

    /// Sets or clears the underlying real ES output identifier (`FakeESOutID::setRealESID`).
    pub fn set_real_es_id(&mut self, real_es_id: Option<RealEsOutId>) {
        self.real_es_id = real_es_id;
    }

    /// Returns the underlying real ES output identifier (`FakeESOutID::realESID`).
    pub fn real_es_id(&self) -> Option<RealEsOutId> {
        self.real_es_id
    }

    /// Returns the copied elementary stream format (`FakeESOutID::getFmt`).
    pub fn get_fmt(&self) -> &EsFormat {
        &self.fmt
    }

    /// Returns the associated [`SrcId`].
    pub fn src_id(&self) -> SrcId {
        self.src_id
    }

    /// Sends a media block through the bound sink (`FakeESOutID::sendData`).
    pub fn send_data(&self, block: VlcFrame) {
        if let Some(sink) = &self.fake_es_out {
            let sink = Rc::clone(sink);
            sink.borrow_mut().send_data(self, block);
        }
    }

    /// Sends a media block through an explicit sink reference.
    pub fn send_data_on(&self, sink: &mut dyn FakeEsOutSink, block: VlcFrame) {
        sink.send_data(self, block);
    }

    /// Maps the ES category to [`EsType`] (`FakeESOutID::esType`).
    pub fn es_type(&self) -> EsType {
        match self.fmt.cat {
            EsCategory::Video => EsType::Video,
            EsCategory::Audio => EsType::Audio,
            _ => EsType::Other,
        }
    }

    /// Requests real ES creation or recycling from the bound sink (`FakeESOutID::create`).
    pub fn create(&mut self) {
        if let Some(sink) = self.fake_es_out.as_ref().map(Rc::clone) {
            sink.borrow_mut().create_or_recycle_real_es_id(self);
        }
    }

    /// Requests real ES creation or recycling using an explicit sink reference.
    pub fn create_on(&mut self, sink: &mut dyn FakeEsOutSink) {
        sink.create_or_recycle_real_es_id(self);
    }

    /// Releases this fake ES back to the bound sink for recycling (`FakeESOutID::release`).
    pub fn release(&mut self) {
        if let Some(sink) = self.fake_es_out.as_ref().map(Rc::clone) {
            sink.borrow_mut().recycle(self);
        }
    }

    /// Releases this fake ES onto an explicit sink reference for recycling.
    pub fn release_on(&mut self, sink: &mut dyn FakeEsOutSink) {
        sink.recycle(self);
    }

    /// Checks whether `other` can reuse this ES output without recreating the decoder
    /// (`FakeESOutID::isCompatible`).
    pub fn is_compatible(&self, other: &FakeEsOutId) -> bool {
        if other.src_id != self.src_id {
            return false;
        }

        if other.fmt.cat != self.fmt.cat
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

        match self.fmt.codec {
            VLC_CODEC_H264 | VLC_CODEC_HEVC | VLC_CODEC_VC1 | VLC_CODEC_AV1 => {
                if !self.fmt.extra.is_empty()
                    && !other.fmt.extra.is_empty()
                    && self.fmt.extra.len() == other.fmt.extra.len()
                {
                    // Mirrors upstream `return !!memcmp(fmt.p_extra, p_other->fmt.p_extra, fmt.i_extra);`
                    self.fmt.extra != other.fmt.extra
                } else {
                    false
                }
            }
            _ => {
                if self.fmt.cat == EsCategory::Audio {
                    // Reject audio streams with different or unknown rates.
                    if self.fmt.audio.rate != other.fmt.audio.rate {
                        return false;
                    }
                    if !self.fmt.extra.is_empty()
                        && (self.fmt.extra.len() != other.fmt.extra.len()
                            || self.fmt.extra != other.fmt.extra)
                    {
                        return false;
                    }
                }
                other.fmt.is_similar(&self.fmt)
            }
        }
    }

    /// Marks this ID as already scheduled for deletion so delete is not issued twice
    /// (`FakeESOutID::setScheduledForDeletion`).
    pub fn set_scheduled_for_deletion(&mut self) {
        self.pending_delete = true;
    }

    /// Returns whether deletion has been scheduled (`FakeESOutID::scheduledForDeletion`).
    pub fn scheduled_for_deletion(&self) -> bool {
        self.pending_delete
    }
}

impl AbstractFakeEsOutId for FakeEsOutId {
    fn real_es_id(&self) -> Option<RealEsOutId> {
        self.real_es_id()
    }

    fn create(&mut self) {
        self.create();
    }

    fn release(&mut self) {
        self.release();
    }

    fn send_data(&self, block: VlcFrame) {
        self.send_data(block);
    }

    fn es_type(&self) -> EsType {
        self.es_type()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockSink {
        created: usize,
        recycled: usize,
        sent_bytes: Vec<usize>,
    }

    impl FakeEsOutSink for MockSink {
        fn create_or_recycle_real_es_id(&mut self, es_id: &mut FakeEsOutId) {
            self.created += 1;
            es_id.set_real_es_id(Some(RealEsOutId(self.created)));
        }

        fn recycle(&mut self, es_id: &mut FakeEsOutId) {
            self.recycled += 1;
            es_id.set_real_es_id(None);
        }

        fn send_data(&mut self, _es_id: &FakeEsOutId, block: VlcFrame) {
            self.sent_bytes.push(block.data.len());
        }
    }

    #[test]
    fn lifecycle_and_deletion_flags() {
        let sink = Rc::new(RefCell::new(MockSink::default()));
        let fmt = EsFormat::new(EsCategory::Video, VLC_CODEC_H264);
        let mut id = FakeEsOutId::with_sink(
            Rc::clone(&sink) as Rc<RefCell<dyn FakeEsOutSink>>,
            &fmt,
        );

        assert_eq!(id.es_type(), EsType::Video);
        assert_eq!(id.real_es_id(), None);
        assert!(!id.scheduled_for_deletion());

        id.create();
        assert_eq!(id.real_es_id(), Some(RealEsOutId(1)));
        id.send_data(VlcFrame::new(vec![1, 2, 3, 4]));

        id.set_scheduled_for_deletion();
        assert!(id.scheduled_for_deletion());

        id.release();
        assert_eq!(id.real_es_id(), None);

        let guard = sink.borrow();
        assert_eq!(guard.created, 1);
        assert_eq!(guard.recycled, 1);
        assert_eq!(guard.sent_bytes, vec![4]);
    }

    #[test]
    fn audio_compatibility_checks_rate_and_extradata() {
        let src = SrcId::make();
        let mut a = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));
        a.audio.rate = 48_000;
        a.audio.channels = 2;
        a.extra = vec![0x11, 0x90];

        let b = a.clone();
        let id_a = FakeEsOutId::with_src_id(&a, src);
        let id_b = FakeEsOutId::with_src_id(&b, src);
        assert!(id_a.is_compatible(&id_b));

        // Different SrcId must be incompatible.
        let id_diff_src = FakeEsOutId::new(&b);
        assert!(!id_a.is_compatible(&id_diff_src));

        // Different sample rate must be incompatible.
        let mut c = a.clone();
        c.audio.rate = 44_100;
        let id_c = FakeEsOutId::with_src_id(&c, src);
        assert!(!id_a.is_compatible(&id_c));

        // Different extradata for audio must be incompatible.
        let mut d = a;
        d.extra = vec![0x12, 0x10];
        let id_d = FakeEsOutId::with_src_id(&d, src);
        assert!(!id_a.is_compatible(&id_d));
    }

    #[test]
    fn video_codec_extradata_and_similarity_rules() {
        let src = SrcId::make();
        let mut h264_a = EsFormat::new(EsCategory::Video, VLC_CODEC_H264);
        h264_a.extra = vec![0x01, 0x64, 0x00, 0x1f];

        // No extradata -> incompatible for H264/HEVC/VC1/AV1.
        let h264_no_extra = EsFormat::new(EsCategory::Video, VLC_CODEC_H264);
        assert!(!FakeEsOutId::with_src_id(&h264_a, src)
            .is_compatible(&FakeEsOutId::with_src_id(&h264_no_extra, src)));

        // Non-annex-b video codec (e.g. VP9) delegates to es_format_IsSimilar.
        let mut vp9_a = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"VP90"));
        vp9_a.video.width = 1920;
        vp9_a.video.height = 1080;
        vp9_a.video.sar_num = 1;
        vp9_a.video.sar_den = 1;

        let mut vp9_b = vp9_a.clone();
        vp9_b.video.sar_num = 2;
        vp9_b.video.sar_den = 2;
        assert!(FakeEsOutId::with_src_id(&vp9_a, src)
            .is_compatible(&FakeEsOutId::with_src_id(&vp9_b, src)));

        let mut vp9_c = vp9_a.clone();
        vp9_c.video.width = 1280;
        assert!(!FakeEsOutId::with_src_id(&vp9_a, src)
            .is_compatible(&FakeEsOutId::with_src_id(&vp9_c, src)));
    }

    #[test]
    fn es_type_mapping_covers_video_audio_and_other() {
        let spu = FakeEsOutId::new(&EsFormat::new(EsCategory::Spu, VlcFourcc::from_bytes(*b"subt")));
        let data = FakeEsOutId::new(&EsFormat::new(EsCategory::Data, VlcFourcc::from_bytes(*b"ID3 ")));
        let audio = FakeEsOutId::new(&EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a")));

        assert_eq!(spu.es_type(), EsType::Other);
        assert_eq!(data.es_type(), EsType::Other);
        assert_eq!(audio.es_type(), EsType::Audio);
    }
}
