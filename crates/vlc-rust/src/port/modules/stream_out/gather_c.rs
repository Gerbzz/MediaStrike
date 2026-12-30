//! Pure-Rust port of `videolan/vlc` `modules/stream_out/gather.c`.
//!
//! Upstream provenance:
//! - File: `modules/stream_out/gather.c` ("Gathering stream output")
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>
//! - Copyright (C) 2003-2004 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! The `gather` stream output filter keeps closed elementary-stream outputs alive
//! across item/program transitions and reuses a compatible inactive downstream
//! output instead of tearing down and recreating the downstream muxer track.
//! When an output is reused, the very next outgoing frame is flagged with
//! [`BLOCK_FLAG_DISCONTINUITY`].

use crate::prelude::*;

/// Module description string (`N_("Gathering stream output")`).
pub const MODULE_DESCRIPTION: &str = "Gathering stream output";

/// Module capability string (`"sout filter"`).
pub const MODULE_CAPABILITY: &str = "sout filter";

/// Module capability priority (`50`).
pub const MODULE_PRIORITY: i32 = 50;

/// Module shortcut (`"gather"`).
pub const MODULE_SHORTCUT: &str = "gather";

/// Frame/block discontinuity flag (`BLOCK_FLAG_DISCONTINUITY` / `VLC_FRAME_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;

/// Audio parameters checked by `gather` when matching an inactive output (`audio_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct AudioFormat {
    pub rate: u32,
    pub channels: u32,
    pub blockalign: u32,
}

impl AudioFormat {
    pub const fn new(rate: u32, channels: u32, blockalign: u32) -> Self {
        Self {
            rate,
            channels,
            blockalign,
        }
    }
}

/// Video parameters checked by `gather` when matching an inactive output (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VideoFormat {
    pub width: u32,
    pub height: u32,
}

impl VideoFormat {
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }
}

/// Elementary stream format descriptor (`es_format_t`) for stream-output gathering.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub audio: AudioFormat,
    pub video: VideoFormat,
}

impl EsFormat {
    /// Creates an elementary stream format with the given category and codec FourCC.
    pub const fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            audio: AudioFormat {
                rate: 0,
                channels: 0,
                blockalign: 0,
            },
            video: VideoFormat {
                width: 0,
                height: 0,
            },
        }
    }

    /// Creates an audio elementary stream format.
    pub const fn audio(codec: VlcFourcc, rate: u32, channels: u32, blockalign: u32) -> Self {
        Self {
            cat: EsCategory::Audio,
            codec,
            audio: AudioFormat::new(rate, channels, blockalign),
            video: VideoFormat {
                width: 0,
                height: 0,
            },
        }
    }

    /// Creates a video elementary stream format.
    pub const fn video(codec: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            cat: EsCategory::Video,
            codec,
            audio: AudioFormat {
                rate: 0,
                channels: 0,
                blockalign: 0,
            },
            video: VideoFormat::new(width, height),
        }
    }

    /// Checks whether `other` can reuse an inactive downstream output opened with `self`,
    /// mirroring the compatibility checks in `Add()` of `modules/stream_out/gather.c`.
    pub fn is_gather_compatible(&self, other: &Self) -> bool {
        if self.cat != other.cat || self.codec != other.codec {
            return false;
        }
        match self.cat {
            EsCategory::Audio => {
                self.audio.rate == other.audio.rate
                    && self.audio.channels == other.audio.channels
                    && self.audio.blockalign == other.audio.blockalign
            }
            EsCategory::Video => {
                self.video.width == other.video.width && self.video.height == other.video.height
            }
            EsCategory::Spu | EsCategory::Data | EsCategory::Unknown => true,
        }
    }
}

/// Opaque handle returned by [`GatherStream::add`] (mirrors `sout_stream_id_sys_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct GatherId(pub u64);

/// Downstream stream output sink (`p_stream->p_next` operations: `sout_StreamIdAdd`,
/// `sout_StreamIdDel`, `sout_StreamIdSend`).
pub trait SoutStreamNext {
    type DownstreamId;

    fn add(&mut self, fmt: &EsFormat, es_id: &str) -> VlcResult<Self::DownstreamId>;
    fn del(&mut self, id: Self::DownstreamId);
    fn send(&mut self, id: &mut Self::DownstreamId, frame: VlcFrame) -> VlcResult<()>;
}

/// Internal per-ES entry (`sout_stream_id_sys_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GatherStreamEntry<D> {
    pub handle: GatherId,
    pub used: bool,
    pub stream_swap: bool,
    pub fmt: EsFormat,
    pub es_id: String,
    pub downstream_id: D,
}

/// Gathering stream output filter state (`sout_stream_sys_t`).
#[derive(Debug, Clone)]
pub struct GatherStream<D> {
    ids: Vec<GatherStreamEntry<D>>,
    next_handle: u64,
}

impl<D> Default for GatherStream<D> {
    fn default() -> Self {
        Self::open()
    }
}

impl<D> GatherStream<D> {
    /// Initializes a new gathering stream output instance (`Open()`).
    pub fn open() -> Self {
        Self {
            ids: Vec::new(),
            next_handle: 1,
        }
    }

    /// Returns the number of tracked downstream outputs (both active and cached inactive).
    pub fn total_count(&self) -> usize {
        self.ids.len()
    }

    /// Returns the number of currently active (`b_used == true`) outputs.
    pub fn active_count(&self) -> usize {
        self.ids.iter().filter(|entry| entry.used).count()
    }

    /// Returns an immutable slice of tracked entries.
    pub fn entries(&self) -> &[GatherStreamEntry<D>] {
        &self.ids
    }

    /// Looks up a tracked entry by its [`GatherId`].
    pub fn get(&self, id: GatherId) -> Option<&GatherStreamEntry<D>> {
        self.ids.iter().find(|entry| entry.handle == id)
    }

    /// Adds or reuses a downstream elementary stream output (`Add()`).
    ///
    /// 1. Searches existing inactive outputs for a format-compatible match; if found,
    ///    marks it `used = true` and `stream_swap = true` and returns its [`GatherId`].
    /// 2. Otherwise, closes and removes all inactive outputs of the same [`EsCategory`].
    /// 3. Opens a new downstream output via `next.add(fmt, es_id)` and appends it.
    pub fn add<N>(&mut self, next: &mut N, fmt: &EsFormat, es_id: &str) -> VlcResult<GatherId>
    where
        N: SoutStreamNext<DownstreamId = D>,
    {
        // Search a compatible unused output.
        for entry in &mut self.ids {
            if entry.used {
                continue;
            }
            if entry.fmt.is_gather_compatible(fmt) {
                entry.used = true;
                entry.stream_swap = true;
                return Ok(entry.handle);
            }
        }

        // Destroy all unused outputs from the same category.
        let mut kept = Vec::with_capacity(self.ids.len());
        for entry in self.ids.drain(..) {
            if !entry.used && entry.fmt.cat == fmt.cat {
                next.del(entry.downstream_id);
            } else {
                kept.push(entry);
            }
        }
        self.ids = kept;

        // Create new downstream output.
        let downstream_id = next.add(fmt, es_id)?;
        let handle = GatherId(self.next_handle);
        self.next_handle = self.next_handle.saturating_add(1);

        self.ids.push(GatherStreamEntry {
            handle,
            used: true,
            stream_swap: false,
            fmt: fmt.clone(),
            es_id: es_id.to_owned(),
            downstream_id,
        });

        Ok(handle)
    }

    /// Marks an output as unused without closing the downstream output (`Del()`).
    pub fn del(&mut self, id: GatherId) -> VlcResult<()> {
        let entry = self
            .ids
            .iter_mut()
            .find(|entry| entry.handle == id)
            .ok_or_else(|| VlcError::NotFound(format!("unknown gather stream id {}", id.0)))?;
        entry.used = false;
        Ok(())
    }

    /// Forwards a frame to the downstream output, setting [`BLOCK_FLAG_DISCONTINUITY`]
    /// on the first frame after an output is reused (`Send()`).
    pub fn send<N>(&mut self, next: &mut N, id: GatherId, mut frame: VlcFrame) -> VlcResult<()>
    where
        N: SoutStreamNext<DownstreamId = D>,
    {
        let entry = self
            .ids
            .iter_mut()
            .find(|entry| entry.handle == id)
            .ok_or_else(|| VlcError::NotFound(format!("unknown gather stream id {}", id.0)))?;

        if entry.stream_swap {
            entry.stream_swap = false;
            frame.flags |= BLOCK_FLAG_DISCONTINUITY;
        }

        next.send(&mut entry.downstream_id, frame)
    }

    /// Destroys all tracked downstream outputs and clears state (`Close()`).
    pub fn close<N>(&mut self, next: &mut N)
    where
        N: SoutStreamNext<DownstreamId = D>,
    {
        for entry in self.ids.drain(..) {
            next.del(entry.downstream_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockSoutNext {
        next_id: usize,
        added: Vec<(usize, EsFormat, String)>,
        deleted: Vec<usize>,
        sent: Vec<(usize, VlcFrame)>,
        fail_next_add: bool,
    }

    impl SoutStreamNext for MockSoutNext {
        type DownstreamId = usize;

        fn add(&mut self, fmt: &EsFormat, es_id: &str) -> VlcResult<Self::DownstreamId> {
            if self.fail_next_add {
                self.fail_next_add = false;
                return Err(VlcError::Generic("downstream add failed".into()));
            }
            self.next_id += 1;
            let id = self.next_id;
            self.added.push((id, fmt.clone(), es_id.to_owned()));
            Ok(id)
        }

        fn del(&mut self, id: Self::DownstreamId) {
            self.deleted.push(id);
        }

        fn send(&mut self, id: &mut Self::DownstreamId, frame: VlcFrame) -> VlcResult<()> {
            self.sent.push((*id, frame));
            Ok(())
        }
    }

    #[test]
    fn module_descriptor_constants_match_upstream() {
        assert_eq!(MODULE_DESCRIPTION, "Gathering stream output");
        assert_eq!(MODULE_CAPABILITY, "sout filter");
        assert_eq!(MODULE_PRIORITY, 50);
        assert_eq!(MODULE_SHORTCUT, "gather");
        assert_eq!(BLOCK_FLAG_DISCONTINUITY, 0x0001);
    }

    #[test]
    fn compatible_audio_output_is_reused_with_discontinuity_on_first_frame() {
        let mut next = MockSoutNext::default();
        let mut gather = GatherStream::open();

        let mp4a = VlcFourcc::from_bytes(*b"mp4a");
        let fmt = EsFormat::audio(mp4a, 48_000, 2, 0);

        let id1 = gather.add(&mut next, &fmt, "audio/0").unwrap();
        assert_eq!(next.added.len(), 1);
        assert_eq!(gather.active_count(), 1);

        let mut f1 = VlcFrame::new(vec![1, 2, 3]);
        f1.pts = vlc_tick_from_ms(10);
        gather.send(&mut next, id1, f1).unwrap();
        assert_eq!(next.sent[0].1.flags & BLOCK_FLAG_DISCONTINUITY, 0);

        // Deleting marks unused without closing downstream.
        gather.del(id1).unwrap();
        assert!(next.deleted.is_empty());
        assert_eq!(gather.active_count(), 0);
        assert_eq!(gather.total_count(), 1);

        // Adding a compatible stream reuses the same GatherId and flags streamswap.
        let id2 = gather.add(&mut next, &fmt, "audio/1").unwrap();
        assert_eq!(id2, id1);
        assert_eq!(next.added.len(), 1);
        assert_eq!(gather.active_count(), 1);

        gather
            .send(&mut next, id2, VlcFrame::new(vec![4, 5]))
            .unwrap();
        assert_ne!(next.sent[1].1.flags & BLOCK_FLAG_DISCONTINUITY, 0);

        // Subsequent frame does not keep the discontinuity flag set by streamswap.
        gather.send(&mut next, id2, VlcFrame::new(vec![6])).unwrap();
        assert_eq!(next.sent[2].1.flags & BLOCK_FLAG_DISCONTINUITY, 0);
    }

    #[test]
    fn incompatible_add_destroys_unused_same_category_only() {
        let mut next = MockSoutNext::default();
        let mut gather = GatherStream::open();

        let audio_48k = EsFormat::audio(VlcFourcc::from_bytes(*b"mp4a"), 48_000, 2, 0);
        let audio_44k = EsFormat::audio(VlcFourcc::from_bytes(*b"mp4a"), 44_100, 2, 0);
        let video_720p = EsFormat::video(VlcFourcc::from_bytes(*b"h264"), 1280, 720);

        let a_id = gather.add(&mut next, &audio_48k, "a0").unwrap();
        let v_id = gather.add(&mut next, &video_720p, "v0").unwrap();

        gather.del(a_id).unwrap();
        gather.del(v_id).unwrap();

        // Adding an incompatible audio stream must destroy unused audio (downstream id 1),
        // while keeping unused video (downstream id 2).
        let a2_id = gather.add(&mut next, &audio_44k, "a1").unwrap();
        assert_ne!(a2_id, a_id);
        assert_eq!(next.deleted, vec![1]);
        assert_eq!(gather.total_count(), 2);

        // The cached video output is still present and reusable.
        let v2_id = gather.add(&mut next, &video_720p, "v1").unwrap();
        assert_eq!(v2_id, v_id);
        assert_eq!(next.added.len(), 3);
    }

    #[test]
    fn active_output_is_not_reused_or_destroyed() {
        let mut next = MockSoutNext::default();
        let mut gather = GatherStream::open();

        let fmt = EsFormat::video(VlcFourcc::from_bytes(*b"hevc"), 1920, 1080);
        let id1 = gather.add(&mut next, &fmt, "v0").unwrap();
        let id2 = gather.add(&mut next, &fmt, "v1").unwrap();

        assert_ne!(id1, id2);
        assert!(next.deleted.is_empty());
        assert_eq!(gather.active_count(), 2);
        assert_eq!(gather.total_count(), 2);
    }

    #[test]
    fn close_and_error_paths_clean_up_properly() {
        let mut next = MockSoutNext::default();
        let mut gather = GatherStream::open();

        let spu_fmt = EsFormat::new(EsCategory::Spu, VlcFourcc::from_bytes(*b"subt"));
        let s1 = gather.add(&mut next, &spu_fmt, "s0").unwrap();

        next.fail_next_add = true;
        let err = gather.add(&mut next, &spu_fmt, "s1").unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert_eq!(gather.total_count(), 1);

        // Unknown ID yields NotFound.
        assert!(matches!(
            gather.del(GatherId(999)),
            Err(VlcError::NotFound(_))
        ));
        assert!(matches!(
            gather.send(&mut next, GatherId(999), VlcFrame::new(vec![])),
            Err(VlcError::NotFound(_))
        ));

        gather.del(s1).unwrap();
        gather.close(&mut next);
        assert_eq!(gather.total_count(), 0);
        assert_eq!(next.deleted, vec![1]);
    }
}
