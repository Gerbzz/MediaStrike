//! Pure-Rust port of `videolan/vlc` `modules/demux/asf/asfpacket.h` (and its packet-demuxing
//! contract).
//!
//! Upstream provenance:
//! - File: `modules/demux/asf/asfpacket.h`
//! - Copyright © 2001-2004, 2011, 2014 VLC authors and VideoLAN
//! - Author: Laurent Aimar `<fenrir@via.ecp.fr>`
//! - License: LGPL-2.1-or-later

use crate::prelude::*;

/// Sentinel value for `AsfPacketSys::preroll_start` indicating that preroll starts from the
/// first packet's `send_time` when no index is available (`ASFPACKET_PREROLL_FROM_CURRENT`).
pub const ASFPACKET_PREROLL_FROM_CURRENT: VlcTick = -1;

/// Number of recent `(media_number, media_offset)` entries tracked per stream for Flip4Mac
/// payload deduplication (`ASFPACKET_DEDUPLICATE`).
pub const ASFPACKET_DEDUPLICATE: usize = 8;

/// Block flag bit indicating a keyframe / intra-frame (`BLOCK_FLAG_TYPE_I`).
pub const ASF_BLOCK_FLAG_TYPE_I: u32 = 0x0002;

/// DVR video frame extension flag indicating a split frame start fragment.
pub const ASF_EXTENSION_VIDEOFRAME_NEWFRAME: u32 = 0x08;
/// DVR video frame extension type value indicating an I-frame.
pub const ASF_EXTENSION_VIDEOFRAME_IFRAME: u32 = 0x01;
/// Bitmask for the DVR video frame extension type field.
pub const ASF_EXTENSION_VIDEOFRAME_TYPE_MASK: u32 = 0x07;

/// ASF GUID (`vlc_guid_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct AsfGuid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl AsfGuid {
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }

    pub fn from_le_bytes(bytes: &[u8; 16]) -> Self {
        Self {
            data1: u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
            data2: u16::from_le_bytes([bytes[4], bytes[5]]),
            data3: u16::from_le_bytes([bytes[6], bytes[7]]),
            data4: [
                bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14],
                bytes[15],
            ],
        }
    }
}

pub const MFASF_SAMPLEEXTENSION_OUTPUTCLEANPOINT_GUID: AsfGuid = AsfGuid::new(
    0xF72A3C6F,
    0x6EB4,
    0x4EBC,
    [0xB1, 0x92, 0x09, 0xAD, 0x97, 0x59, 0xE8, 0x28],
);

pub const MFASF_SAMPLEEXTENSION_PIXELASPECTRATIO_GUID: AsfGuid = AsfGuid::new(
    0x1B1EE554,
    0xF9EA,
    0x4BC8,
    [0x82, 0x1A, 0x37, 0x6B, 0x74, 0xE4, 0xC4, 0xB8],
);

pub const ASF_DVR_SAMPLEEXTENSION_VIDEOFRAME_GUID: AsfGuid = AsfGuid::new(
    0xDD6432CC,
    0xE229,
    0x40DB,
    [0x80, 0xF6, 0xD2, 0x63, 0x28, 0xD2, 0x76, 0x1F],
);

pub const ASF_DVR_SAMPLEEXTENSION_TIMING_REP_DATA_GUID: AsfGuid = AsfGuid::new(
    0xFD3CC02A,
    0x06DB,
    0x4CFA,
    [0x80, 0x1C, 0x72, 0x12, 0xD3, 0x87, 0x45, 0xE4],
);

/// Converts Microsoft `msftime_t` (100-nanosecond units) to `VlcTick` (microseconds).
pub const fn vlc_tick_from_msftime(msftime: i64) -> VlcTick {
    msftime / 10
}

/// Payload extension system descriptor (`asf_payload_extension_system_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AsfPayloadExtensionSystem {
    pub extension_id: AsfGuid,
    pub data_size: u16,
    pub info: Vec<u8>,
}

/// Stream properties metadata (`asf_object_stream_properties_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AsfStreamProperties {
    pub stream_type: AsfGuid,
    pub error_correction_type: AsfGuid,
    /// Time offset in 100-nanosecond (`msftime_t`) units.
    pub time_offset: i64,
    pub flags: u16,
    pub stream_number: u8,
    pub type_specific_data: Vec<u8>,
    pub error_correction_data: Vec<u8>,
}

/// Extended stream properties metadata (`asf_object_extended_stream_properties_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AsfExtendedStreamProperties {
    pub start_time: u64,
    pub end_time: u64,
    pub data_bitrate: u32,
    pub buffer_size: u32,
    pub initial_buffer_fullness: u32,
    pub alternate_data_bitrate: u32,
    pub alternate_buffer_size: u32,
    pub alternate_initial_buffer_fullness: u32,
    pub maximum_object_size: u32,
    pub flags: u32,
    pub stream_number: u16,
    pub language_index: u16,
    pub average_time_per_frame: i64,
    pub payload_extensions: Vec<AsfPayloadExtensionSystem>,
}

/// Deduplication history slot (`media_number`, `media_offset`) inside `AsfTrackInfo`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct AsfPacketDedupEntry {
    pub media_number: u32,
    pub media_offset: u32,
}

/// Per-stream ASF packet assembly and deduplication state (`asf_track_info_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct AsfTrackInfo {
    /// Gathered frame fragments being assembled into a complete access unit (`p_frame`).
    pub frame: Option<VlcFrame>,
    /// Stream properties object (`p_sp`).
    pub stream_properties: Option<AsfStreamProperties>,
    /// Extended stream properties object (`p_esp`).
    pub extended_stream_properties: Option<AsfExtendedStreamProperties>,
    /// Elementary stream category (`i_cat`).
    pub cat: EsCategory,
    /// Ring buffer of recent `(media_number, media_offset)` pairs for deduplication (`prev`).
    pub prev: [AsfPacketDedupEntry; ASFPACKET_DEDUPLICATE],
    /// Current ring-buffer write index (`i_pkt`).
    pub pkt: usize,
    /// Number of valid entries in `prev`, up to `ASFPACKET_DEDUPLICATE` (`i_pktcount`).
    pub pkt_count: usize,
}

impl Default for AsfTrackInfo {
    fn default() -> Self {
        Self::new()
    }
}

impl AsfTrackInfo {
    /// Creates an initialized `AsfTrackInfo` matching `ASFPacketTrackInit`.
    pub fn new() -> Self {
        let mut track = Self {
            frame: None,
            stream_properties: None,
            extended_stream_properties: None,
            cat: EsCategory::Unknown,
            prev: [AsfPacketDedupEntry::default(); ASFPACKET_DEDUPLICATE],
            pkt: 0,
            pkt_count: 0,
        };
        track.init();
        track
    }

    /// Initializes all fields of `AsfTrackInfo` (`ASFPacketTrackInit`).
    pub fn init(&mut self) {
        self.cat = EsCategory::Unknown;
        self.extended_stream_properties = None;
        self.stream_properties = None;
        self.frame = None;
        self.prev = [AsfPacketDedupEntry::default(); ASFPACKET_DEDUPLICATE];
        self.pkt_count = 0;
        self.pkt = 0;
    }

    /// Releases any buffered partial frame and resets deduplication counters (`ASFPacketTrackReset`).
    pub fn reset(&mut self) {
        self.frame = None;
        self.prev = [AsfPacketDedupEntry::default(); ASFPACKET_DEDUPLICATE];
        self.pkt_count = 0;
        self.pkt = 0;
    }

    /// Checks whether `(media_number, media_offset)` was already seen in the deduplication window.
    /// If not seen, records it in the ring buffer and returns `false`; otherwise returns `true`.
    pub fn is_duplicate_and_record(&mut self, media_number: u32, media_offset: u32) -> bool {
        let count = self.pkt_count.min(ASFPACKET_DEDUPLICATE);
        for entry in &self.prev[..count] {
            if entry.media_number == media_number && entry.media_offset == media_offset {
                return true;
            }
        }

        let dedup_index = if self.pkt_count < ASFPACKET_DEDUPLICATE {
            self.pkt = self.pkt_count;
            self.pkt_count += 1;
            self.pkt
        } else {
            self.pkt = self.pkt.wrapping_add(1) % ASFPACKET_DEDUPLICATE;
            self.pkt
        };

        self.prev[dedup_index] = AsfPacketDedupEntry {
            media_number,
            media_offset,
        };
        false
    }

    /// Appends a payload fragment onto `self.frame`, matching `block_ChainAppend`.
    pub fn append_fragment(&mut self, fragment: VlcFrame) {
        match &mut self.frame {
            Some(existing) => {
                existing.data.extend_from_slice(&fragment.data);
                existing.flags |= fragment.flags;
                if existing.pts == VLC_TICK_INVALID {
                    existing.pts = fragment.pts;
                }
                if existing.dts == VLC_TICK_INVALID {
                    existing.dts = fragment.dts;
                }
                existing.length = existing.length.saturating_add(fragment.length);
                existing.nb_samples = existing.nb_samples.saturating_add(fragment.nb_samples);
            }
            None => {
                self.frame = Some(fragment);
            }
        }
    }
}

/// Initializes a track descriptor (`ASFPacketTrackInit`).
pub fn asf_packet_track_init(track: &mut AsfTrackInfo) {
    track.init();
}

/// Resets buffered frame and deduplication state on a track descriptor (`ASFPacketTrackReset`).
pub fn asf_packet_track_reset(track: &mut AsfTrackInfo) {
    track.reset();
}

/// Byte-stream abstraction used by `demux_asf_packet` (mirroring VLC's `stream_t` peek/read/tell).
pub trait AsfPacketStream {
    /// Current byte offset in the stream (`vlc_stream_Tell`).
    fn tell(&self) -> u64;

    /// Peeks at least `len` bytes from the current position without advancing (`vlc_stream_Peek`).
    fn peek(&mut self, len: usize) -> VlcResult<&[u8]>;

    /// Advances the stream position by `len` bytes (`vlc_stream_Read(..., NULL, len)`).
    fn skip(&mut self, len: usize) -> VlcResult<()>;

    /// Reads exactly `len` bytes from the stream (`vlc_stream_Block`).
    fn read_bytes(&mut self, len: usize) -> VlcResult<Vec<u8>>;
}

/// In-memory slice-backed `AsfPacketStream` implementation.
#[derive(Debug, Clone)]
pub struct SlicePacketStream<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> SlicePacketStream<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    pub fn position(&self) -> usize {
        self.pos
    }
}

impl<'a> AsfPacketStream for SlicePacketStream<'a> {
    fn tell(&self) -> u64 {
        self.pos as u64
    }

    fn peek(&mut self, len: usize) -> VlcResult<&[u8]> {
        let end = self
            .pos
            .checked_add(len)
            .filter(|&e| e <= self.data.len())
            .ok_or(VlcError::Eof)?;
        Ok(&self.data[self.pos..end])
    }

    fn skip(&mut self, len: usize) -> VlcResult<()> {
        let end = self
            .pos
            .checked_add(len)
            .filter(|&e| e <= self.data.len())
            .ok_or(VlcError::Eof)?;
        self.pos = end;
        Ok(())
    }

    fn read_bytes(&mut self, len: usize) -> VlcResult<Vec<u8>> {
        let end = self
            .pos
            .checked_add(len)
            .filter(|&e| e <= self.data.len())
            .ok_or(VlcError::Eof)?;
        let out = self.data[self.pos..end].to_vec();
        self.pos = end;
        Ok(out)
    }
}

/// Callback interface replacing the C function pointers on `asf_packet_sys_t`.
pub trait AsfPacketCallbacks {
    /// Sends a completed frame for `stream_number` (`pf_send`).
    fn send(&mut self, stream_number: u8, frame: VlcFrame);

    /// Looks up mutable track info for `stream_number` (`pf_gettrackinfo`).
    fn get_track_info_mut(&mut self, stream_number: u8) -> Option<&mut AsfTrackInfo>;

    /// Optional hook to skip payloads for `stream_number` (`pf_doskip`).
    fn do_skip(&mut self, _stream_number: u8, _keyframe: bool) -> bool {
        false
    }

    /// Optional hook notified of packet send time (`pf_updatesendtime`).
    fn update_send_time(&mut self, _send_time: VlcTick) {}

    /// Optional hook notified of track presentation time after preroll (`pf_updatetime`).
    fn update_time(&mut self, _stream_number: u8, _track_time: VlcTick) {}

    /// Optional hook notified of pixel aspect ratio updates (`pf_setaspectratio`).
    fn set_aspect_ratio(&mut self, _stream_number: u8, _aspect_x: u8, _aspect_y: u8) {}
}

/// Outcome of a single `demux_asf_packet` call.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AsfPacketStatus {
    /// A packet was processed (or skipped under fixed-size error recovery): maps to `1` in C.
    PacketDemuxed,
    /// End of data chunk, EOF, or recoverable payload stop: maps to `0` in C.
    StopOrEof,
}

/// ASF packet demuxer state and callbacks (`asf_packet_sys_t`).
#[derive(Debug, Clone)]
pub struct AsfPacketSys<C: AsfPacketCallbacks> {
    /// Stream preroll duration (`*pi_preroll`).
    pub preroll: VlcTick,
    /// First packet send time or `ASFPACKET_PREROLL_FROM_CURRENT` (`*pi_preroll_start`).
    pub preroll_start: VlcTick,
    /// Enables Flip4Mac repeated-payload deduplication (`b_deduplicate`).
    pub deduplicate: bool,
    /// Enables Flip4Mac variable-size multi-packet buffer mode (`b_can_hold_multiple_packets`).
    pub can_hold_multiple_packets: bool,
    /// Demuxer callbacks.
    pub callbacks: C,
}

impl<C: AsfPacketCallbacks> AsfPacketSys<C> {
    pub fn new(preroll: VlcTick, callbacks: C) -> Self {
        Self {
            preroll,
            preroll_start: ASFPACKET_PREROLL_FROM_CURRENT,
            deduplicate: false,
            can_hold_multiple_packets: false,
            callbacks,
        }
    }
}

struct AsfPacketHeader {
    property: u8,
    length: u32,
    padding_length: u32,
    send_time: VlcTick,
    multiple: bool,
    length_type: u8,
    skip: usize,
    left: usize,
}

fn get_value_2b(var: &mut u32, p: &[u8], skip: &mut usize, limit: usize, bits: u8) -> bool {
    let bound = limit.min(p.len());
    let Some(left) = bound.checked_sub(*skip) else {
        return false;
    };
    match bits & 0x03 {
        1 => {
            if left < 1 {
                return false;
            }
            *var = p[*skip] as u32;
            *skip += 1;
            true
        }
        2 => {
            if left < 2 {
                return false;
            }
            *var = u16::from_le_bytes([p[*skip], p[*skip + 1]]) as u32;
            *skip += 2;
            true
        }
        3 => {
            if left < 4 {
                return false;
            }
            *var = u32::from_le_bytes([p[*skip], p[*skip + 1], p[*skip + 2], p[*skip + 3]]);
            *skip += 4;
            true
        }
        _ => true,
    }
}

fn parse_payload_extensions(
    ext_props: Option<&AsfExtendedStreamProperties>,
    stream_number_from_sp: u8,
    mut data: &[u8],
    keyframe: &mut bool,
    aspect_ratio_update: &mut Option<(u8, u8, u8)>,
) {
    let Some(esp) = ext_props else {
        return;
    };

    for ext in &esp.payload_extensions {
        let ext_size: usize = if ext.data_size == 0xFFFF {
            if data.len() < 2 {
                return;
            }
            // Mirrors upstream asfpacket.c variable-length handling.
            let _declared = u16::from_le_bytes([data[0], data[1]]);
            data = &data[2..];
            0
        } else {
            ext.data_size as usize
        };

        if data.len() < ext_size {
            return;
        }

        if ext.extension_id == MFASF_SAMPLEEXTENSION_OUTPUTCLEANPOINT_GUID {
            if ext_size != 1 {
                return;
            }
            *keyframe |= data[0] != 0;
        } else if ext.extension_id == ASF_DVR_SAMPLEEXTENSION_VIDEOFRAME_GUID {
            if ext_size != 4 {
                return;
            }
            let val = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
            let is_new_frame = (val & ASF_EXTENSION_VIDEOFRAME_NEWFRAME) != 0;
            *keyframe = is_new_frame;
            if is_new_frame {
                *keyframe |= (val & ASF_EXTENSION_VIDEOFRAME_TYPE_MASK)
                    == ASF_EXTENSION_VIDEOFRAME_IFRAME;
            }
        } else if ext.extension_id == MFASF_SAMPLEEXTENSION_PIXELASPECTRATIO_GUID {
            if ext_size != 2 {
                return;
            }
            *aspect_ratio_update = Some((stream_number_from_sp, data[0], data[1]));
        } else if ext.extension_id == ASF_DVR_SAMPLEEXTENSION_TIMING_REP_DATA_GUID && ext_size != 48
        {
            return;
        }

        data = &data[ext_size..];
    }
}

#[allow(clippy::too_many_arguments)]
fn demux_sub_payload<S: AsfPacketStream, C: AsfPacketCallbacks>(
    sys: &mut AsfPacketSys<C>,
    stream: &mut S,
    stream_number: u8,
    sub_payload_data_length: u32,
    pts: VlcTick,
    dts: VlcTick,
    media_object_number: u32,
    media_object_offset: u32,
    keyframe: bool,
    ignore_pts: bool,
) -> Result<(), ()> {
    if sys.deduplicate {
        let is_dup = sys
            .callbacks
            .get_track_info_mut(stream_number)
            .map(|tk| tk.is_duplicate_and_record(media_object_number, media_object_offset))
            .unwrap_or(false);
        if is_dup {
            return stream.skip(sub_payload_data_length as usize).map_err(|_| ());
        }
    }

    let pending_frame = if media_object_offset == 0 {
        sys.callbacks
            .get_track_info_mut(stream_number)
            .and_then(|tk| tk.frame.take())
    } else {
        None
    };

    if let Some(frame) = pending_frame {
        sys.callbacks.send(stream_number, frame);
    }

    let data = stream
        .read_bytes(sub_payload_data_length as usize)
        .map_err(|_| ())?;

    let mut frag = VlcFrame::new(data);
    frag.pts = if ignore_pts {
        VLC_TICK_INVALID
    } else {
        VLC_TICK_0 + pts
    };
    frag.dts = VLC_TICK_0 + dts;
    if keyframe {
        frag.flags |= ASF_BLOCK_FLAG_TYPE_I;
    }

    if let Some(tk) = sys.callbacks.get_track_info_mut(stream_number) {
        tk.append_fragment(frag);
    }

    Ok(())
}

fn demux_payload<S: AsfPacketStream, C: AsfPacketCallbacks>(
    sys: &mut AsfPacketSys<C>,
    stream: &mut S,
    pkt: &mut AsfPacketHeader,
) -> Result<(), ()> {
    if pkt.left == 0 || pkt.skip >= pkt.left {
        return Err(());
    }

    let (
        mut b_packet_keyframe,
        stream_number,
        media_object_number,
        mut media_object_offset,
        replicated_data_length,
        replicated_data_copy,
        compressed_delta_byte,
    ) = {
        let peek = stream.peek(pkt.left).map_err(|_| ())?;
        if peek.len() < pkt.left {
            return Err(());
        }
        let flags_byte = peek[pkt.skip];
        let keyframe = (flags_byte >> 7) != 0;
        let stream_num = flags_byte & 0x7f;
        pkt.skip += 1;

        let mut media_obj_num = 0u32;
        if !get_value_2b(
            &mut media_obj_num,
            peek,
            &mut pkt.skip,
            pkt.left,
            pkt.property >> 4,
        ) {
            return Err(());
        }

        let mut media_obj_off = 0u32;
        if !get_value_2b(
            &mut media_obj_off,
            peek,
            &mut pkt.skip,
            pkt.left,
            pkt.property >> 2,
        ) {
            return Err(());
        }

        let mut rep_len = 0u32;
        if !get_value_2b(
            &mut rep_len,
            peek,
            &mut pkt.skip,
            pkt.left,
            pkt.property,
        ) {
            return Err(());
        }

        if (pkt.left - pkt.skip) < rep_len as usize {
            return Err(());
        }

        let rep_copy = if rep_len > 7 {
            Some(peek[pkt.skip..pkt.skip + rep_len as usize].to_vec())
        } else {
            None
        };
        let comp_byte = if rep_len == 1 {
            Some(peek[pkt.skip])
        } else {
            None
        };

        (
            keyframe,
            stream_num,
            media_obj_num,
            media_obj_off,
            rep_len,
            rep_copy,
            comp_byte,
        )
    };

    if sys.preroll_start == ASFPACKET_PREROLL_FROM_CURRENT {
        sys.preroll_start = pkt.send_time;
    }

    let (track_cat, sp_time_offset, sp_stream_number) = {
        let Some(tkinfo) = sys.callbacks.get_track_info_mut(stream_number) else {
            return Ok(());
        };
        let time_off = tkinfo
            .stream_properties
            .as_ref()
            .map(|sp| (sp.time_offset, sp.stream_number));
        (
            tkinfo.cat,
            time_off.map(|(t, _)| t),
            time_off.map(|(_, n)| n).unwrap_or(stream_number),
        )
    };

    let mut ignore_pts = track_cat == EsCategory::Video;
    let mut pkt_time: VlcTick;
    let mut pkt_time_delta: VlcTick = 0;

    if replicated_data_length > 7 {
        let rep = replicated_data_copy.as_deref().unwrap_or(&[]);
        let ms_time = u32::from_le_bytes([rep[4], rep[5], rep[6], rep[7]]) as i64;
        pkt_time = vlc_tick_from_ms(ms_time);

        let mut aspect_update = None;
        if let Some(tkinfo) = sys.callbacks.get_track_info_mut(stream_number) {
            parse_payload_extensions(
                tkinfo.extended_stream_properties.as_ref(),
                sp_stream_number,
                &rep[8..],
                &mut b_packet_keyframe,
                &mut aspect_update,
            );
        }
        if let Some((sn, ax, ay)) = aspect_update {
            sys.callbacks.set_aspect_ratio(sn, ax, ay);
        }

        pkt_time -= sys.preroll;
        pkt.skip += replicated_data_length as usize;
    } else if replicated_data_length == 0 {
        pkt_time = pkt.send_time;
    } else if replicated_data_length == 1 {
        let delta_ms = compressed_delta_byte.unwrap_or(0) as i64;
        pkt_time_delta = vlc_tick_from_ms(delta_ms);
        ignore_pts = false;
        pkt_time = vlc_tick_from_ms(media_object_offset as i64);
        pkt_time -= sys.preroll;
        pkt.skip += 1;
        media_object_offset = 0;
    } else {
        let len_minus_skip = (pkt.length as usize).checked_sub(pkt.skip).ok_or(())?;
        if len_minus_skip < pkt.padding_length as usize {
            return Err(());
        }
        let skip_len = len_minus_skip - pkt.padding_length as usize;
        pkt.skip += skip_len;
        return Ok(());
    }

    if pkt.left == 0 || pkt.skip >= pkt.left {
        return Err(());
    }

    let preroll_done = pkt.send_time > (sys.preroll_start.saturating_add(sys.preroll));
    if pkt_time < 0 {
        pkt_time = 0;
    }

    let mut payload_data_length = 0u32;
    if pkt.multiple {
        let peek = stream.peek(pkt.left).map_err(|_| ())?;
        if peek.len() < pkt.left {
            return Err(());
        }
        if !get_value_2b(
            &mut payload_data_length,
            peek,
            &mut pkt.skip,
            pkt.left,
            pkt.length_type,
        ) {
            return Err(());
        }
    } else {
        let len_minus_skip = (pkt.length as usize).checked_sub(pkt.skip).ok_or(())?;
        if len_minus_skip < pkt.padding_length as usize {
            return Err(());
        }
        payload_data_length = (len_minus_skip - pkt.padding_length as usize) as u32;
    }

    if payload_data_length == 0 || (payload_data_length as usize) > pkt.left {
        return Err(());
    }

    if sys.callbacks.do_skip(stream_number, b_packet_keyframe) {
        pkt.skip += payload_data_length as usize;
        return Ok(());
    }

    if preroll_done {
        sys.callbacks.update_time(stream_number, pkt_time);
    }
    sys.callbacks.update_send_time(pkt.send_time);

    let mut subpayload_delta: VlcTick = 0;
    while payload_data_length > 0 && pkt.skip < pkt.left {
        let mut sub_payload_data_length = payload_data_length;
        if replicated_data_length == 1 {
            let peek = stream.peek(pkt.left).map_err(|_| ())?;
            if peek.len() < pkt.left {
                return Err(());
            }
            sub_payload_data_length = peek[pkt.skip] as u32;
            pkt.skip += 1;
            payload_data_length -= 1;
            if sub_payload_data_length > payload_data_length {
                pkt.skip += payload_data_length as usize;
                return Ok(());
            }
        }

        if pkt.skip > 0 {
            stream.skip(pkt.skip).map_err(|_| ())?;
        }

        let offset_ticks = sp_time_offset.map(vlc_tick_from_msftime).unwrap_or(0);
        let payload_pts = pkt_time + subpayload_delta - offset_ticks;
        let payload_dts = pkt_time - offset_ticks;

        if sub_payload_data_length > 0 {
            demux_sub_payload(
                sys,
                stream,
                stream_number,
                sub_payload_data_length,
                payload_pts,
                payload_dts,
                media_object_number,
                media_object_offset,
                b_packet_keyframe,
                ignore_pts,
            )?;
        }

        let consumed = pkt.skip + sub_payload_data_length as usize;
        pkt.left = pkt.left.saturating_sub(consumed);
        pkt.skip = 0;

        if pkt.left > 0 {
            let _ = stream.peek(pkt.left).map_err(|_| ())?;
        }

        payload_data_length = payload_data_length.saturating_sub(sub_payload_data_length);
        subpayload_delta = subpayload_delta.saturating_add(pkt_time_delta);
    }

    Ok(())
}

fn error_recovery<S: AsfPacketStream>(
    stream: &mut S,
    data_packet_min: u32,
    data_packet_max: u32,
) -> VlcResult<AsfPacketStatus> {
    if data_packet_min != data_packet_max {
        return Err(VlcError::Generic(
            "unsupported ASF packet header in variable-packet-size stream".to_string(),
        ));
    }
    if stream.skip(data_packet_min as usize).is_err() {
        return Ok(AsfPacketStatus::StopOrEof);
    }
    Ok(AsfPacketStatus::PacketDemuxed)
}

/// Demuxes a single ASF data packet from `stream` (`DemuxASFPacket`).
///
/// Returns `Ok(AsfPacketStatus::PacketDemuxed)` when a packet was processed (or skipped in
/// fixed-packet error recovery), `Ok(AsfPacketStatus::StopOrEof)` at end of data/EOF or
/// recoverable payload termination, and `Err(...)` on fatal variable-size packet header errors.
pub fn demux_asf_packet<S: AsfPacketStream, C: AsfPacketCallbacks>(
    sys: &mut AsfPacketSys<C>,
    stream: &mut S,
    data_packet_min: u32,
    data_packet_max: u32,
    data_begin: u64,
    data_end: u64,
) -> VlcResult<AsfPacketStatus> {
    let read_pos = stream.tell();
    let min_u64 = data_packet_min as u64;
    if read_pos < data_begin
        || (data_end != 0 && (min_u64 > data_end || read_pos > data_end - min_u64))
    {
        return Ok(AsfPacketStatus::StopOrEof);
    }

    let min_usize = data_packet_min as usize;
    let Ok(min_peek) = stream.peek(min_usize) else {
        return Ok(AsfPacketStatus::StopOrEof);
    };
    if min_peek.len() < min_usize {
        return Ok(AsfPacketStatus::StopOrEof);
    }

    let mut skip: usize = 0;

    // Parse error correction header if present.
    if (min_peek[0] & 0x80) != 0 {
        let error_correction_data_length = (min_peek[0] & 0x0f) as usize;
        let opaque_data_present = (min_peek[0] >> 4) & 0x01;
        let error_correction_length_type = (min_peek[0] >> 5) & 0x03;
        skip += 1;

        if error_correction_length_type != 0x00
            || opaque_data_present != 0
            || error_correction_data_length != 0x02
        {
            return error_recovery(stream, data_packet_min, data_packet_max);
        }

        skip += error_correction_data_length;
    }

    if skip + 2 >= min_usize {
        return error_recovery(stream, data_packet_min, data_packet_max);
    }

    let packet_flags = min_peek[skip];
    skip += 1;
    let property = min_peek[skip];
    skip += 1;
    let multiple = (packet_flags & 0x01) != 0;

    let mut pkt_length = if sys.can_hold_multiple_packets {
        data_packet_max
    } else {
        data_packet_min
    };
    let mut padding_length = 0u32;

    if !get_value_2b(
        &mut pkt_length,
        min_peek,
        &mut skip,
        min_usize,
        packet_flags >> 5,
    ) {
        return error_recovery(stream, data_packet_min, data_packet_max);
    }

    let mut _packet_sequence = 0u32;
    if !get_value_2b(
        &mut _packet_sequence,
        min_peek,
        &mut skip,
        min_usize,
        packet_flags >> 1,
    ) {
        return error_recovery(stream, data_packet_min, data_packet_max);
    }

    if !get_value_2b(
        &mut padding_length,
        min_peek,
        &mut skip,
        min_usize,
        packet_flags >> 3,
    ) {
        return error_recovery(stream, data_packet_min, data_packet_max);
    }

    if padding_length > pkt_length {
        return error_recovery(stream, data_packet_min, data_packet_max);
    }

    if pkt_length < data_packet_min {
        padding_length += data_packet_min - pkt_length;
        pkt_length = data_packet_min;
    }

    if skip + 6 > min_usize {
        return error_recovery(stream, data_packet_min, data_packet_max);
    }

    let send_time_ms = u32::from_le_bytes([
        min_peek[skip],
        min_peek[skip + 1],
        min_peek[skip + 2],
        min_peek[skip + 3],
    ]) as i64;
    let send_time = vlc_tick_from_ms(send_time_ms);
    skip += 4;
    // Skip 2-byte duration field.
    skip += 2;

    let mut read_length = pkt_length;
    if data_end != 0 && ((pkt_length as u64) > data_end || read_pos > data_end - pkt_length as u64)
    {
        if !sys.can_hold_multiple_packets {
            return Ok(AsfPacketStatus::StopOrEof);
        }
        read_length = (data_end - read_pos) as u32;
    }

    if pkt_length == 0 {
        return Ok(AsfPacketStatus::StopOrEof);
    }

    let mut payload_count: usize = 1;
    let mut length_type: u8 = 0x02;
    if multiple {
        if skip + 1 >= min_usize {
            return error_recovery(stream, data_packet_min, data_packet_max);
        }
        let Ok(full_peek) = stream.peek(read_length as usize) else {
            return Ok(AsfPacketStatus::StopOrEof);
        };
        if full_peek.len() < read_length as usize {
            return Ok(AsfPacketStatus::StopOrEof);
        }
        payload_count = (full_peek[skip] & 0x3f) as usize;
        length_type = (full_peek[skip] >> 6) & 0x03;
        skip += 1;
    } else {
        let Ok(full_peek) = stream.peek(read_length as usize) else {
            return Ok(AsfPacketStatus::StopOrEof);
        };
        if full_peek.len() < read_length as usize {
            return Ok(AsfPacketStatus::StopOrEof);
        }
    }

    let mut pkt = AsfPacketHeader {
        property,
        length: pkt_length,
        padding_length,
        send_time,
        multiple,
        length_type,
        skip,
        left: read_length as usize,
    };

    for _ in 0..payload_count {
        if sys.can_hold_multiple_packets && pkt.left == 0 {
            break;
        }
        if demux_payload(sys, stream, &mut pkt).is_err() {
            return Ok(AsfPacketStatus::StopOrEof);
        }
    }

    if pkt.left > 0 {
        let to_skip = if pkt.left > pkt.padding_length as usize && !sys.can_hold_multiple_packets {
            pkt.left
        } else if pkt.left < pkt.padding_length as usize {
            if sys.can_hold_multiple_packets {
                pkt.left
            } else {
                0
            }
        } else {
            pkt.padding_length as usize
        };

        if to_skip > 0 && stream.skip(to_skip).is_err() {
            return Ok(AsfPacketStatus::StopOrEof);
        }
    }

    Ok(AsfPacketStatus::PacketDemuxed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct TestCallbacks {
        tracks: HashMap<u8, AsfTrackInfo>,
        sent: Vec<(u8, VlcFrame)>,
        last_send_time: Option<VlcTick>,
        last_track_time: Option<(u8, VlcTick)>,
        last_aspect_ratio: Option<(u8, u8, u8)>,
    }

    impl AsfPacketCallbacks for TestCallbacks {
        fn send(&mut self, stream_number: u8, frame: VlcFrame) {
            self.sent.push((stream_number, frame));
        }

        fn get_track_info_mut(&mut self, stream_number: u8) -> Option<&mut AsfTrackInfo> {
            self.tracks.get_mut(&stream_number)
        }

        fn update_send_time(&mut self, send_time: VlcTick) {
            self.last_send_time = Some(send_time);
        }

        fn update_time(&mut self, stream_number: u8, track_time: VlcTick) {
            self.last_track_time = Some((stream_number, track_time));
        }

        fn set_aspect_ratio(&mut self, stream_number: u8, aspect_x: u8, aspect_y: u8) {
            self.last_aspect_ratio = Some((stream_number, aspect_x, aspect_y));
        }
    }

    #[test]
    fn track_init_and_reset_semantics() {
        let mut track = AsfTrackInfo::new();
        assert_eq!(track.cat, EsCategory::Unknown);
        assert_eq!(track.pkt, 0);
        assert_eq!(track.pkt_count, 0);
        assert!(track.frame.is_none());

        track.cat = EsCategory::Audio;
        track.stream_properties = Some(AsfStreamProperties {
            stream_number: 1,
            time_offset: 1000,
            ..Default::default()
        });
        track.append_fragment(VlcFrame::new(vec![1, 2, 3]));
        assert!(track.frame.is_some());
        assert!(!track.is_duplicate_and_record(10, 0));

        asf_packet_track_reset(&mut track);
        assert!(track.frame.is_none());
        assert_eq!(track.pkt, 0);
        assert_eq!(track.pkt_count, 0);
        // Reset preserves stream descriptors and category, matching ASFPacketTrackReset.
        assert_eq!(track.cat, EsCategory::Audio);
        assert!(track.stream_properties.is_some());

        asf_packet_track_init(&mut track);
        assert_eq!(track.cat, EsCategory::Unknown);
        assert!(track.stream_properties.is_none());
    }

    #[test]
    fn deduplicate_ring_buffer_eviction() {
        let mut track = AsfTrackInfo::new();
        for i in 0..ASFPACKET_DEDUPLICATE as u32 {
            assert!(!track.is_duplicate_and_record(i, i * 4));
        }
        assert!(track.is_duplicate_and_record(0, 0));
        assert!(track.is_duplicate_and_record(7, 28));

        // Recording a 9th entry wraps `pkt` from 7 to 0 (`(7 + 1) % 8 == 0`), evicting slot 0.
        assert!(!track.is_duplicate_and_record(100, 0));
        // Slot 1 is still retained until the next eviction; slot 0 `(0, 0)` was evicted.
        assert!(track.is_duplicate_and_record(1, 4));
        assert!(!track.is_duplicate_and_record(0, 0));
        // Re-recording `(0, 0)` overwrites slot 1 (`(0 + 1) % 8 == 1`), evicting `(1, 4)`.
        assert!(!track.is_duplicate_and_record(1, 4));
    }

    #[test]
    fn demux_multi_payload_packet_with_header_fields_and_padding() {
        // 40-byte fixed ASF packet exercising all variable-width header & payload length fields:
        // [0..3]: EC (0x82, 0x00, 0x00)
        // [3]: packet_flags = 0x4B (multiple=1, seq=1B, padding=1B, pkt_len=2B)
        // [4]: property = 0x55 (media_obj_num=1B, media_obj_off=1B, rep_len=1B)
        // [5..7]: pkt_length = 40 (LE u16)
        // [7]: packet_sequence = 7
        // [8]: padding_length = 5
        // [9..13]: send_time = 1000 ms (LE u32)
        // [13..15]: duration = 20 ms (LE u16)
        // [15]: multi-payload header = 0x42 (length_type=1B, payload_count=2)
        // [16..25]: payload 1 (stream 1, keyframe, obj=1, off=0, rep=0, len=4, data=0x11..0x44)
        // [25..35]: payload 2 (stream 1, continuation, obj=1, off=4, rep=0, len=5, data=0x55..0x99)
        // [35..40]: 5 bytes trailing padding
        let mut packet = vec![0u8; 40];
        packet[0] = 0x82;
        packet[3] = 0x4B;
        packet[4] = 0x55;
        packet[5..7].copy_from_slice(&40u16.to_le_bytes());
        packet[7] = 7;
        packet[8] = 5;
        packet[9..13].copy_from_slice(&1000u32.to_le_bytes());
        packet[13..15].copy_from_slice(&20u16.to_le_bytes());
        packet[15] = 0x42;
        // Payload 1
        packet[16] = 0x81;
        packet[17] = 1;
        packet[18] = 0;
        packet[19] = 0;
        packet[20] = 4;
        packet[21..25].copy_from_slice(&[0x11, 0x22, 0x33, 0x44]);
        // Payload 2
        packet[25] = 0x01;
        packet[26] = 1;
        packet[27] = 4;
        packet[28] = 0;
        packet[29] = 5;
        packet[30..35].copy_from_slice(&[0x55, 0x66, 0x77, 0x88, 0x99]);

        let mut callbacks = TestCallbacks::default();
        let mut tk = AsfTrackInfo::new();
        tk.cat = EsCategory::Audio;
        callbacks.tracks.insert(1, tk);

        let mut sys = AsfPacketSys::new(0, callbacks);
        let mut stream = SlicePacketStream::new(&packet);

        let status = demux_asf_packet(&mut sys, &mut stream, 40, 40, 0, 40).unwrap();
        assert_eq!(status, AsfPacketStatus::PacketDemuxed);
        assert_eq!(stream.tell(), 40);

        let tk_after = sys.callbacks.tracks.get(&1).unwrap();
        let frame = tk_after.frame.as_ref().expect("reassembled frame buffered");
        assert_eq!(
            frame.data,
            vec![0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99]
        );
        assert_eq!(frame.pts, VLC_TICK_0 + vlc_tick_from_ms(1000));
        assert_ne!(frame.flags & ASF_BLOCK_FLAG_TYPE_I, 0);
    }

    #[test]
    fn demux_single_payload_packet_with_send_time_and_padding() {
        // Build a 32-byte fixed ASF packet:
        // [0..3]: error correction (0x82, 0x00, 0x00)
        // [3]: packet_flags = 0x00 (single payload, no length/seq/padding fields)
        // [4]: property = 0x55 (media_obj_num=1B, media_obj_off=1B, rep_len=1B)
        // [5..9]: send_time = 250 ms (LE)
        // [9..11]: duration = 40 ms (LE)
        // [11]: stream_number = 1 | keyframe bit (0x81)
        // [12]: media_object_number = 5
        // [13]: media_object_offset = 0
        // [14]: replicated_data_length = 0 (use send_time)
        // [15..32]: 17 payload bytes
        let mut packet = vec![0u8; 32];
        packet[0] = 0x82;
        packet[3] = 0x00;
        packet[4] = 0x55;
        packet[5..9].copy_from_slice(&250u32.to_le_bytes());
        packet[9..11].copy_from_slice(&40u16.to_le_bytes());
        packet[11] = 0x81;
        packet[12] = 5;
        packet[13] = 0;
        packet[14] = 0;
        for (idx, b) in packet[15..32].iter_mut().enumerate() {
            *b = (idx as u8) + 0xA0;
        }

        let mut callbacks = TestCallbacks::default();
        let mut tk = AsfTrackInfo::new();
        tk.cat = EsCategory::Audio;
        callbacks.tracks.insert(1, tk);

        let mut sys = AsfPacketSys::new(0, callbacks);
        let mut stream = SlicePacketStream::new(&packet);

        let status = demux_asf_packet(&mut sys, &mut stream, 32, 32, 0, 32).unwrap();
        assert_eq!(status, AsfPacketStatus::PacketDemuxed);
        assert_eq!(stream.tell(), 32);
        assert_eq!(sys.preroll_start, vlc_tick_from_ms(250));
        assert_eq!(sys.callbacks.last_send_time, Some(vlc_tick_from_ms(250)));

        let tk_after = sys.callbacks.tracks.get(&1).unwrap();
        let frame = tk_after.frame.as_ref().expect("fragment buffered");
        assert_eq!(frame.data.len(), 17);
        assert_eq!(frame.data[0], 0xA0);
        assert_eq!(frame.pts, VLC_TICK_0 + vlc_tick_from_ms(250));
        assert_ne!(frame.flags & ASF_BLOCK_FLAG_TYPE_I, 0);
    }

    #[test]
    fn variable_packet_header_error_returns_err() {
        // Unsupported EC flags (0x81 -> length 1 instead of 2) with min != max triggers fatal Err.
        let packet = vec![0x81u8; 32];
        let mut sys = AsfPacketSys::new(0, TestCallbacks::default());
        let mut stream = SlicePacketStream::new(&packet);

        let res = demux_asf_packet(&mut sys, &mut stream, 32, 64, 0, 32);
        assert!(res.is_err());
    }

    #[test]
    fn demux_replicated_extensions_and_flush_previous_frame() {
        // Packet with replicated_data_length = 10 (8 header bytes + 2B pixel aspect ratio extension).
        // [0..3]: EC (0x82, 0x00, 0x00)
        // [3]: packet_flags = 0x00
        // [4]: property = 0x55 (1B obj_num, 1B obj_off, 1B rep_len)
        // [5..9]: send_time = 500 ms (past preroll_start 100 ms + preroll 200 ms)
        // [9..11]: duration = 33 ms
        // [11]: stream = 2 | keyframe (0x82)
        // [12]: media_object_number = 2
        // [13]: media_object_offset = 0 (triggers flushing previously buffered frame!)
        // [14]: replicated_data_length = 10
        // [15..19]: object size (unused here)
        // [19..23]: presentation time = 600 ms
        // [23..25]: pixel aspect ratio extension (16:9)
        // [25..32]: 7 payload bytes
        let mut packet = vec![0u8; 32];
        packet[0] = 0x82;
        packet[4] = 0x55;
        packet[5..9].copy_from_slice(&500u32.to_le_bytes());
        packet[9..11].copy_from_slice(&33u16.to_le_bytes());
        packet[11] = 0x82;
        packet[12] = 2;
        packet[13] = 0;
        packet[14] = 10;
        packet[19..23].copy_from_slice(&600u32.to_le_bytes());
        packet[23] = 16;
        packet[24] = 9;
        packet[25..32].copy_from_slice(&[1, 2, 3, 4, 5, 6, 7]);

        let mut callbacks = TestCallbacks::default();
        let mut tk = AsfTrackInfo::new();
        tk.cat = EsCategory::Video;
        tk.frame = Some(VlcFrame::new(vec![0xFF, 0xFE]));
        tk.stream_properties = Some(AsfStreamProperties {
            stream_number: 2,
            time_offset: 0,
            ..Default::default()
        });
        tk.extended_stream_properties = Some(AsfExtendedStreamProperties {
            payload_extensions: vec![AsfPayloadExtensionSystem {
                extension_id: MFASF_SAMPLEEXTENSION_PIXELASPECTRATIO_GUID,
                data_size: 2,
                info: Vec::new(),
            }],
            ..Default::default()
        });
        callbacks.tracks.insert(2, tk);

        let mut sys = AsfPacketSys::new(vlc_tick_from_ms(200), callbacks);
        sys.preroll_start = vlc_tick_from_ms(100);
        let mut stream = SlicePacketStream::new(&packet);

        let status = demux_asf_packet(&mut sys, &mut stream, 32, 32, 0, 32).unwrap();
        assert_eq!(status, AsfPacketStatus::PacketDemuxed);
        assert_eq!(stream.position(), 32);

        // Previous frame was flushed via callbacks.send().
        assert_eq!(sys.callbacks.sent.len(), 1);
        assert_eq!(sys.callbacks.sent[0].0, 2);
        assert_eq!(sys.callbacks.sent[0].1.data, vec![0xFF, 0xFE]);

        // Aspect ratio and track time callbacks fired.
        assert_eq!(sys.callbacks.last_aspect_ratio, Some((2, 16, 9)));
        assert_eq!(
            sys.callbacks.last_track_time,
            Some((2, vlc_tick_from_ms(600 - 200)))
        );

        // New video fragment buffered with PTS ignored (VLC_TICK_INVALID) and DTS set.
        let tk_after = sys.callbacks.tracks.get(&2).unwrap();
        let new_frame = tk_after.frame.as_ref().unwrap();
        assert_eq!(new_frame.data, vec![1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(new_frame.pts, VLC_TICK_INVALID);
        assert_eq!(new_frame.dts, VLC_TICK_0 + vlc_tick_from_ms(400));
    }
}
