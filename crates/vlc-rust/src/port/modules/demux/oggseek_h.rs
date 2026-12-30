//! Pure-Rust port of `videolan/vlc` `modules/demux/oggseek.h`.
//!
//! Ogg seeking declarations, index structures, and constants for the VLC Ogg demuxer.
//!
//! # Provenance
//! - Upstream file: `modules/demux/oggseek.h` (`videolan/vlc`)
//! - Upstream copyright: Copyright (C) 2008 - 2010 Gabriel Finch `<salsaman@gmail.com>`
//! - Upstream license: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Compile-time debug flag mirroring `#define OGG_SEEK_DEBUG` (disabled by default upstream).
pub const OGG_SEEK_DEBUG: bool = false;

/// Fixed Ogg page header size in bytes prior to the segment table (`PAGE_HEADER_BYTES`).
pub const PAGE_HEADER_BYTES: usize = 27;

/// Default read chunk size in bytes when scanning for Ogg pages (`OGGSEEK_BYTES_TO_READ`).
pub const OGGSEEK_BYTES_TO_READ: usize = 8500;

/// Maximum byte window scanned while looking up a logical stream serial number
/// (`OGGSEEK_SERIALNO_MAX_LOOKUP_BYTES`).
pub const OGGSEEK_SERIALNO_MAX_LOOKUP_BYTES: usize = OGGSEEK_BYTES_TO_READ * 25;

/// Executes `$body` only when [`OGG_SEEK_DEBUG`] is enabled (`OggDebug`).
#[allow(unused_macros)]
macro_rules! ogg_debug {
    ($($body:tt)*) => {
        if $crate::port::modules::demux::oggseek_h::OGG_SEEK_DEBUG {
            $($body)*
        }
    };
}

/// Executes `$body` only when [`OGG_SEEK_DEBUG`] is disabled (`OggNoDebug`).
#[allow(unused_macros)]
macro_rules! ogg_no_debug {
    ($($body:tt)*) => {
        if !$crate::port::modules::demux::oggseek_h::OGG_SEEK_DEBUG {
            $($body)*
        }
    };
}

/// Linked-list seek index node mapping a stream timestamp/granule value to an Ogg page offset
/// (`struct oggseek_index_entry`).
///
/// Typedef'd to `demux_index_entry_t` in upstream `modules/demux/ogg.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggseekIndexEntry {
    /// Next entry in the index chain (`p_next`).
    pub next: Option<Box<OggseekIndexEntry>>,
    /// Highest granulepos for Theora, or sync frame timestamp for Dirac (`i_value`).
    pub value: VlcTick,
    /// Byte offset of the Ogg page in the stream (`i_pagepos`).
    pub pagepos: i64,
}

/// Alias matching upstream `typedef struct oggseek_index_entry demux_index_entry_t`.
pub type DemuxIndexEntry = OggseekIndexEntry;

impl OggseekIndexEntry {
    /// Creates a new standalone index entry (`next = None`).
    pub const fn new(value: VlcTick, pagepos: i64) -> Self {
        Self {
            next: None,
            value,
            pagepos,
        }
    }

    /// Counts the number of entries reachable from this node (including `self`).
    pub fn len(&self) -> usize {
        let mut count = 0usize;
        let mut cur = Some(self);
        while let Some(node) = cur {
            count += 1;
            cur = node.next.as_deref();
        }
        count
    }

    /// Returns `false` because a concrete `OggseekIndexEntry` node always represents at least one entry.
    pub const fn is_empty(&self) -> bool {
        false
    }

    /// Finds the entry whose `value` matches `target` exactly, if present.
    pub fn find_exact(&self, target: VlcTick) -> Option<&Self> {
        let mut cur = Some(self);
        while let Some(node) = cur {
            if node.value == target {
                return Some(node);
            }
            if node.value > target {
                return None;
            }
            cur = node.next.as_deref();
        }
        None
    }

    /// Finds the entry with the greatest `value <= target`, assuming ascending `value` order.
    pub fn find_floor(&self, target: VlcTick) -> Option<&Self> {
        let mut best: Option<&Self> = None;
        let mut cur = Some(self);
        while let Some(node) = cur {
            if node.value <= target {
                best = Some(node);
                cur = node.next.as_deref();
            } else {
                break;
            }
        }
        best
    }
}

/// Logical stream index state required by [`oggseek_index_add`] (`logical_stream_t` index view).
pub trait OggLogicalStreamIndex {
    /// Returns the head of the stream's seek index chain, if any.
    fn index_head(&self) -> Option<&DemuxIndexEntry>;

    /// Returns a mutable reference to the head slot of the stream's seek index chain.
    fn index_head_mut(&mut self) -> &mut Option<Box<DemuxIndexEntry>>;
}

/// Standalone logical-stream index container implementing [`OggLogicalStreamIndex`].
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct LogicalStreamIndex {
    pub head: Option<Box<DemuxIndexEntry>>,
}

impl LogicalStreamIndex {
    /// Creates an empty logical stream index.
    pub const fn new() -> Self {
        Self { head: None }
    }
}

impl OggLogicalStreamIndex for LogicalStreamIndex {
    fn index_head(&self) -> Option<&DemuxIndexEntry> {
        self.head.as_deref()
    }

    fn index_head_mut(&mut self) -> &mut Option<Box<DemuxIndexEntry>> {
        &mut self.head
    }
}

impl Drop for LogicalStreamIndex {
    fn drop(&mut self) {
        oggseek_index_entries_free(self.head.take());
    }
}

/// Seeking and page-reading contract declared in `modules/demux/oggseek.h`.
pub trait OggSeekDemuxer {
    /// Logical stream type (`logical_stream_t`).
    type Stream: OggLogicalStreamIndex;

    /// Blind-seeks to an absolute timestamp (`Oggseek_BlindSeektoAbsoluteTime`).
    fn blind_seek_to_absolute_time(
        &mut self,
        stream: &mut Self::Stream,
        time: VlcTick,
        fast_seek: bool,
    ) -> VlcResult<()>;

    /// Blind-seeks to a normalized position in `[0.0, 1.0]` (`Oggseek_BlindSeektoPosition`).
    fn blind_seek_to_position(
        &mut self,
        stream: &mut Self::Stream,
        position: f64,
        fast_seek: bool,
    ) -> VlcResult<()>;

    /// Seeks to an absolute timestamp using the stream index and bisection (`Oggseek_SeektoAbsolutetime`).
    fn seek_to_absolute_time(
        &mut self,
        stream: &mut Self::Stream,
        time: VlcTick,
    ) -> VlcResult<()>;

    /// Probes the end of the Ogg stream (`Oggseek_ProbeEnd`).
    fn probe_end(&mut self) -> VlcResult<()>;

    /// Reads the next Ogg page from the stream, returning the byte count read (`oggseek_read_page`).
    fn read_page(&mut self) -> VlcResult<i64>;
}

/// Dispatches `Oggseek_BlindSeektoAbsoluteTime` to `demux`.
pub fn oggseek_blind_seek_to_absolute_time<D: OggSeekDemuxer + ?Sized>(
    demux: &mut D,
    stream: &mut D::Stream,
    time: VlcTick,
    fast_seek: bool,
) -> VlcResult<()> {
    demux.blind_seek_to_absolute_time(stream, time, fast_seek)
}

/// Dispatches `Oggseek_BlindSeektoPosition` to `demux`.
pub fn oggseek_blind_seek_to_position<D: OggSeekDemuxer + ?Sized>(
    demux: &mut D,
    stream: &mut D::Stream,
    position: f64,
    fast_seek: bool,
) -> VlcResult<()> {
    demux.blind_seek_to_position(stream, position, fast_seek)
}

/// Dispatches `Oggseek_SeektoAbsolutetime` to `demux`.
pub fn oggseek_seek_to_absolute_time<D: OggSeekDemuxer + ?Sized>(
    demux: &mut D,
    stream: &mut D::Stream,
    time: VlcTick,
) -> VlcResult<()> {
    demux.seek_to_absolute_time(stream, time)
}

/// Inserts or updates a seek index entry `(value, pagepos)` sorted by `value` (`OggSeek_IndexAdd`).
///
/// Returns `None` if `value == VLC_TICK_INVALID` or `pagepos < 0`.
pub fn oggseek_index_add<S: OggLogicalStreamIndex + ?Sized>(
    stream: &mut S,
    value: VlcTick,
    pagepos: i64,
) -> Option<&DemuxIndexEntry> {
    if value == VLC_TICK_INVALID || pagepos < 0 {
        return None;
    }

    let mut cur = stream.index_head_mut();
    while cur.as_ref().is_some_and(|node| node.value < value) {
        let slot = cur;
        cur = match slot {
            Some(node) => &mut node.next,
            None => unreachable!(),
        };
    }

    if cur.as_ref().is_some_and(|node| node.value == value) {
        if let Some(node) = cur.as_mut() {
            node.pagepos = pagepos;
        }
    } else {
        let next = cur.take();
        *cur = Some(Box::new(DemuxIndexEntry {
            next,
            value,
            pagepos,
        }));
    }

    cur.as_deref()
}

/// Dispatches `Oggseek_ProbeEnd` to `demux`.
pub fn oggseek_probe_end<D: OggSeekDemuxer + ?Sized>(demux: &mut D) -> VlcResult<()> {
    demux.probe_end()
}

/// Iteratively frees a linked chain of [`DemuxIndexEntry`] nodes (`oggseek_index_entries_free`).
pub fn oggseek_index_entries_free(mut head: Option<Box<DemuxIndexEntry>>) {
    while let Some(mut node) = head {
        head = node.next.take();
    }
}

/// Dispatches `oggseek_read_page` to `demux`.
pub fn oggseek_read_page<D: OggSeekDemuxer + ?Sized>(demux: &mut D) -> VlcResult<i64> {
    demux.read_page()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_upstream() {
        assert!(!OGG_SEEK_DEBUG);
        assert_eq!(PAGE_HEADER_BYTES, 27);
        assert_eq!(OGGSEEK_BYTES_TO_READ, 8500);
        assert_eq!(OGGSEEK_SERIALNO_MAX_LOOKUP_BYTES, 212_500);
    }

    #[test]
    fn index_add_orders_updates_and_validates() {
        let mut idx = LogicalStreamIndex::new();

        assert!(oggseek_index_add(&mut idx, VLC_TICK_INVALID, 100).is_none());
        assert!(oggseek_index_add(&mut idx, vlc_tick_from_sec(1), -1).is_none());

        let e3 = oggseek_index_add(&mut idx, vlc_tick_from_sec(3), 3000).expect("insert 3s");
        assert_eq!(e3.pagepos, 3000);

        let e1 = oggseek_index_add(&mut idx, vlc_tick_from_sec(1), 1000).expect("insert 1s");
        assert_eq!(e1.pagepos, 1000);

        let e2 = oggseek_index_add(&mut idx, vlc_tick_from_sec(2), 2000).expect("insert 2s");
        assert_eq!(e2.pagepos, 2000);

        let e2_upd =
            oggseek_index_add(&mut idx, vlc_tick_from_sec(2), 2048).expect("update 2s");
        assert_eq!(e2_upd.pagepos, 2048);

        let head = idx.index_head().expect("non-empty index");
        assert_eq!(head.len(), 3);
        assert_eq!(head.find_exact(vlc_tick_from_sec(2)).map(|e| e.pagepos), Some(2048));
        assert_eq!(head.find_floor(vlc_tick_from_ms(2500)).map(|e| e.pagepos), Some(2048));
        assert!(head.find_exact(vlc_tick_from_sec(4)).is_none());
    }

    #[test]
    fn index_entries_free_handles_long_chains() {
        let mut head: Option<Box<DemuxIndexEntry>> = None;
        for i in (1..=2000i64).rev() {
            let mut node = Box::new(DemuxIndexEntry::new(vlc_tick_from_ms(i), i * 64));
            node.next = head;
            head = Some(node);
        }
        assert_eq!(head.as_deref().map(|n| n.len()), Some(2000));
        oggseek_index_entries_free(head);
    }

    #[test]
    fn demuxer_wrappers_dispatch_cleanly() {
        struct MockDemuxer {
            last_time: VlcTick,
            last_pos: f64,
            probed: bool,
            page_bytes: i64,
        }

        impl OggSeekDemuxer for MockDemuxer {
            type Stream = LogicalStreamIndex;

            fn blind_seek_to_absolute_time(
                &mut self,
                _stream: &mut Self::Stream,
                time: VlcTick,
                _fast_seek: bool,
            ) -> VlcResult<()> {
                self.last_time = time;
                Ok(())
            }

            fn blind_seek_to_position(
                &mut self,
                _stream: &mut Self::Stream,
                position: f64,
                _fast_seek: bool,
            ) -> VlcResult<()> {
                self.last_pos = position;
                Ok(())
            }

            fn seek_to_absolute_time(
                &mut self,
                _stream: &mut Self::Stream,
                time: VlcTick,
            ) -> VlcResult<()> {
                self.last_time = time;
                Ok(())
            }

            fn probe_end(&mut self) -> VlcResult<()> {
                self.probed = true;
                Ok(())
            }

            fn read_page(&mut self) -> VlcResult<i64> {
                Ok(self.page_bytes)
            }
        }

        let mut demux = MockDemuxer {
            last_time: VLC_TICK_INVALID,
            last_pos: 0.0,
            probed: false,
            page_bytes: PAGE_HEADER_BYTES as i64 + 128,
        };
        let mut stream = LogicalStreamIndex::new();

        oggseek_blind_seek_to_absolute_time(&mut demux, &mut stream, vlc_tick_from_sec(5), true)
            .expect("blind seek time");
        assert_eq!(demux.last_time, vlc_tick_from_sec(5));

        oggseek_blind_seek_to_position(&mut demux, &mut stream, 0.5, false)
            .expect("blind seek pos");
        assert!((demux.last_pos - 0.5).abs() < f64::EPSILON);

        oggseek_seek_to_absolute_time(&mut demux, &mut stream, vlc_tick_from_sec(10))
            .expect("seek time");
        assert_eq!(demux.last_time, vlc_tick_from_sec(10));

        oggseek_probe_end(&mut demux).expect("probe end");
        assert!(demux.probed);

        assert_eq!(oggseek_read_page(&mut demux).expect("read page"), 155);
    }
}
