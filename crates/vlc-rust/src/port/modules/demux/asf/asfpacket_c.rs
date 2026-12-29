//! Pure-Rust port of `videolan/vlc` `modules/demux/asf/asfpacket.c` (and its packet-level
//! interfaces from `modules/demux/asf/asfpacket.h` / `modules/demux/asf/libasf_guid.h`).
//!
//! Copyright © 2001-2004, 2011, 2014 VLC authors and VideoLAN
//! Upstream author: Laurent Aimar <fenrir@via.ecp.fr>
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use crate::prelude::*;

/// Sentinel indicating preroll start time should be initialized from the first packet's send time.
pub const ASFPACKET_PREROLL_FROM_CURRENT: VlcTick = -1;

/// Size of the Flip4Mac per-track payload deduplication ring buffer.
pub const ASFPACKET_DEDUPLICATE: usize = 8;

/// Intra-frame flag matching `BLOCK_FLAG_TYPE_I` / `VLC_FRAME_FLAG_TYPE_I`.
pub const VLC_FRAME_FLAG_TYPE_I: u32 = 0x0002;

/// DVR video frame sample extension flags (`libasf.h`).
pub const ASF_EXTENSION_VIDEOFRAME_NEWFRAME: u32 = 0x08;
pub const ASF_EXTENSION_VIDEOFRAME_IFRAME: u32 = 0x01;
pub const ASF_EXTENSION_VIDEOFRAME_TYPE_MASK: u32 = 0x07;

/// Microsoft 100-nanosecond `msftime_t` ticks per VLC microsecond tick.
const MSFTIME_TICKS_PER_VLC_TICK: i64 = 10_000_000 / CLOCK_FREQ;

/// Converts Microsoft 100-nanosecond `msftime_t` to `VlcTick` (`VLC_TICK_FROM_MSFTIME`).
#[inline]
pub const fn vlc_tick_from_msftime(msft: i64) -> VlcTick {
    msft / MSFTIME_TICKS_PER_VLC_TICK
}

/// 128-bit Microsoft / ASF GUID (`vlc_guid_t`).
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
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

    /// Parses a little-endian 16-byte ASF GUID (`ASF_GetGUID`).
    pub fn from_le_bytes(data: &[u8]) -> Option<Self> {
        if data.len() < 16 {
            return None;
        }
        let mut data4 = [0u8; 8];
        data4.copy_from_slice(&data[8..16]);
        Some(Self {
            data1: get_dwle(data),
            data2: get_wle(&data[4..]),
            data3: get_wle(&data[6..]),
            data4,
        })
    }
}

/// Compares two ASF GUIDs (`guidcmp`).
#[inline]
pub fn guidcmp(a: &AsfGuid, b: &AsfGuid) -> bool {
    a == b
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

/// Log severity levels emitted by ASF packet demuxing.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum AsfLogLevel {
    Debug,
    Warning,
    Error,
}

/// Return status for `demux_asf_packet`, matching upstream `int` return codes (`1`, `0`, `-1`).
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[repr(i32)]
pub enum AsfPacketStatus {
    /// EOF, out-of-bounds read position, or recoverable packet error (`0`).
    EndOrSkip = 0,
    /// Packet demuxed or skipped after fixed-size error recovery (`1`).
    Ok = 1,
    /// Fatal unsupported packet header in variable-size packet stream (`-1`).
    FatalError = -1,
}

impl AsfPacketStatus {
    #[inline]
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

/// ASF payload extension system descriptor (`asf_payload_extension_system_t`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AsfPayloadExtensionSystem {
    pub extension_id: AsfGuid,
    pub data_size: u16,
    pub info: Vec<u8>,
}

/// Subset of `asf_object_stream_properties_t` used during packet demuxing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AsfStreamProperties {
    pub stream_number: u8,
    pub time_offset: i64,
}

/// Subset of `asf_object_extended_stream_properties_t` used during packet demuxing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AsfExtendedStreamProperties {
    pub extensions: Vec<AsfPayloadExtensionSystem>,
}

/// Deduplication history slot (`prev[ASFPACKET_DEDUPLICATE]`).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct AsfDedupEntry {
    pub media_number: u32,
    pub media_offset: u32,
}

/// Per-track ASF packet assembly and deduplication state (`asf_track_info_t`).
#[derive(Clone, Debug)]
pub struct AsfTrackInfo {
    /// Gathered fragment chain for the current media object (`p_frame`).
    pub frame_chain: Vec<VlcFrame>,
    pub sp: Option<AsfStreamProperties>,
    pub esp: Option<AsfExtendedStreamProperties>,
    pub cat: EsCategory,
    pub prev: [AsfDedupEntry; ASFPACKET_DEDUPLICATE],
    pub pkt: usize,
    pub pkt_count: usize,
}

impl Default for AsfTrackInfo {
    fn default() -> Self {
        Self::new()
    }
}

impl AsfTrackInfo {
    pub fn new() -> Self {
        Self {
            frame_chain: Vec::new(),
            sp: None,
            esp: None,
            cat: EsCategory::Unknown,
            prev: [AsfDedupEntry::default(); ASFPACKET_DEDUPLICATE],
            pkt: 0,
            pkt_count: 0,
        }
    }
}

/// Initializes an `AsfTrackInfo` (`ASFPacketTrackInit`).
pub fn asf_packet_track_init(ti: &mut AsfTrackInfo) {
    ti.cat = EsCategory::Unknown;
    ti.esp = None;
    ti.sp = None;
    ti.frame_chain.clear();
    ti.pkt_count = 0;
    ti.pkt = 0;
}

/// Releases pending fragments and resets deduplication counters (`ASFPacketTrackReset`).
pub fn asf_packet_track_reset(ti: &mut AsfTrackInfo) {
    ti.frame_chain.clear();
    ti.pkt_count = 0;
    ti.pkt = 0;
}

/// Byte-stream abstraction mirroring VLC's `stream_t` operations used by `asfpacket.c`.
pub trait AsfStreamReader {
    /// Current byte offset in the stream (`vlc_stream_Tell`).
    fn tell(&self) -> u64;

    /// Peeks up to `len` bytes from the current position without advancing (`vlc_stream_Peek`).
    fn peek(&mut self, len: usize) -> VlcResult<Vec<u8>>;

    /// Skips up to `len` bytes and returns how many bytes were skipped (`vlc_stream_Read(s, NULL, len)`).
    fn skip(&mut self, len: usize) -> VlcResult<usize>;

    /// Reads exactly `len` bytes into a `VlcFrame` (`vlc_stream_Block`).
    fn read_frame(&mut self, len: usize) -> VlcResult<VlcFrame>;
}

/// In-memory `AsfStreamReader` backed by a byte buffer, useful for standalone demuxing and tests.
#[derive(Clone, Debug)]
pub struct MemoryStreamReader {
    data: Vec<u8>,
    pos: usize,
}

impl MemoryStreamReader {
    pub fn new(data: Vec<u8>) -> Self {
        Self { data, pos: 0 }
    }

    pub fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }
}

impl AsfStreamReader for MemoryStreamReader {
    fn tell(&self) -> u64 {
        self.pos as u64
    }

    fn peek(&mut self, len: usize) -> VlcResult<Vec<u8>> {
        let avail = self.remaining();
        let take = len.min(avail);
        Ok(self.data[self.pos..self.pos + take].to_vec())
    }

    fn skip(&mut self, len: usize) -> VlcResult<usize> {
        let avail = self.remaining();
        let advance = len.min(avail);
        self.pos += advance;
        Ok(advance)
    }

    fn read_frame(&mut self, len: usize) -> VlcResult<VlcFrame> {
        if self.remaining() < len {
            return Err(VlcError::Eof);
        }
        let slice = self.data[self.pos..self.pos + len].to_vec();
        self.pos += len;
        Ok(VlcFrame::new(slice))
    }
}

/// Callbacks corresponding to `asf_packet_sys_t` function pointers and logging.
pub trait AsfPacketCallbacks {
    /// Delivers a completed frame chain for `stream_number` (`pf_send`).
    fn send_frames(&mut self, stream_number: u8, frames: Vec<VlcFrame>);

    /// Looks up mutable track state for `stream_number` (`pf_gettrackinfo`).
    fn track_info_mut(&mut self, stream_number: u8) -> Option<&mut AsfTrackInfo>;

    /// Optional predicate indicating whether the payload should be skipped (`pf_doskip`).
    fn do_skip(&mut self, _stream_number: u8, _keyframe: bool) -> bool {
        false
    }

    /// Optional notification of the packet send timestamp (`pf_updatesendtime`).
    fn update_send_time(&mut self, _send_time: VlcTick) {}

    /// Optional notification of track presentation time after preroll (`pf_updatetime`).
    fn update_time(&mut self, _stream_number: u8, _track_time: VlcTick) {}

    /// Optional pixel aspect ratio update from payload extension (`pf_setaspectratio`).
    fn set_aspect_ratio(&mut self, _stream_number: u8, _ar_x: u8, _ar_y: u8) {}

    /// Optional diagnostic logging hook.
    fn log(&mut self, _level: AsfLogLevel, _msg: &str) {}
}

/// Context state for ASF packet demuxing (`asf_packet_sys_t`).
pub struct AsfPacketSys<S: AsfStreamReader, C: AsfPacketCallbacks> {
    pub stream: S,
    pub callbacks: C,
    pub preroll: VlcTick,
    pub preroll_start: VlcTick,
    /// Flip4Mac repeats data object payloads when enabled.
    pub deduplicate: bool,
    /// Flip4Mac passes multiple packets per buffer when enabled.
    pub can_hold_multiple_packets: bool,
}

impl<S: AsfStreamReader, C: AsfPacketCallbacks> AsfPacketSys<S, C> {
    pub fn new(stream: S, callbacks: C) -> Self {
        Self {
            stream,
            callbacks,
            preroll: 0,
            preroll_start: ASFPACKET_PREROLL_FROM_CURRENT,
            deduplicate: false,
            can_hold_multiple_packets: false,
        }
    }
}

/// Internal per-packet parsing cursor (`asf_packet_t`).
#[derive(Clone, Debug, Default)]
struct AsfPacket {
    property: u32,
    length: u32,
    padding_length: u32,
    send_time: VlcTick,
    multiple: bool,
    length_type: u32,
    skip: usize,
    peek: Vec<u8>,
    left: u32,
}

#[inline]
fn get_wle(p: &[u8]) -> u16 {
    u16::from_le_bytes([p[0], p[1]])
}

#[inline]
fn get_dwle(p: &[u8]) -> u32 {
    u32::from_le_bytes([p[0], p[1], p[2], p[3]])
}

/// Decodes a 2-bit-coded variable-length unsigned integer (`GetValue2b`).
///
/// When `(bits & 0x03) == 0`, `var` is intentionally left unmodified, matching upstream VLC.
#[inline]
pub fn get_value_2b(var: &mut u32, p: &[u8], skip: &mut usize, left: usize, bits: u32) -> bool {
    match bits & 0x03 {
        1 => {
            if left < 1 || *skip >= p.len() {
                return false;
            }
            *var = p[*skip] as u32;
            *skip += 1;
            true
        }
        2 => {
            if left < 2 || *skip + 2 > p.len() {
                return false;
            }
            *var = get_wle(&p[*skip..]) as u32;
            *skip += 2;
            true
        }
        3 => {
            if left < 4 || *skip + 4 > p.len() {
                return false;
            }
            *var = get_dwle(&p[*skip..]);
            *skip += 4;
            true
        }
        _ => true,
    }
}

/// Parses ASF payload extensions (Section 7.3.1 of the ASF specification).
pub fn parse_payload_extensions<S: AsfStreamReader, C: AsfPacketCallbacks>(
    packetsys: &mut AsfPacketSys<S, C>,
    tkinfo: &AsfTrackInfo,
    data: &[u8],
    b_keyframe: &mut bool,
) {
    let Some(esp) = tkinfo.esp.as_ref() else {
        return;
    };
    if esp.extensions.is_empty() {
        return;
    }

    let mut slice = data;

    // Extensions always come in the declared order.
    for ext in &esp.extensions {
        let ext_size: usize = if ext.data_size == 0xFFFF {
            // Variable length extension data: upstream reads the 16-bit size then resets to 0.
            if slice.len() < 2 {
                return;
            }
            let _declared_size = get_wle(slice);
            slice = &slice[2..];
            0
        } else {
            ext.data_size as usize
        };

        if slice.len() < ext_size {
            return;
        }

        if guidcmp(&ext.extension_id, &MFASF_SAMPLEEXTENSION_OUTPUTCLEANPOINT_GUID) {
            if ext_size != 1 {
                packetsys.callbacks.log(
                    AsfLogLevel::Warning,
                    &format!(
                        "Unknown extension {:08X} data size of {}",
                        ext.extension_id.data1, ext_size
                    ),
                );
                return;
            }
            *b_keyframe |= slice[0] != 0;
        } else if guidcmp(&ext.extension_id, &ASF_DVR_SAMPLEEXTENSION_VIDEOFRAME_GUID) {
            if ext_size != 4 {
                packetsys.callbacks.log(
                    AsfLogLevel::Warning,
                    &format!(
                        "Unknown extension {:08X} data size of {}",
                        ext.extension_id.data1, ext_size
                    ),
                );
                return;
            }
            let val = get_dwle(slice);
            // Valid keyframe must be a split frame start fragment.
            *b_keyframe = (val & ASF_EXTENSION_VIDEOFRAME_NEWFRAME) != 0;
            if *b_keyframe {
                // And flagged as IFRAME.
                *b_keyframe |= (val & ASF_EXTENSION_VIDEOFRAME_TYPE_MASK)
                    == ASF_EXTENSION_VIDEOFRAME_IFRAME;
            }
        } else if guidcmp(&ext.extension_id, &MFASF_SAMPLEEXTENSION_PIXELASPECTRATIO_GUID) {
            if ext_size != 2 {
                packetsys.callbacks.log(
                    AsfLogLevel::Warning,
                    &format!(
                        "Unknown extension {:08X} data size of {}",
                        ext.extension_id.data1, ext_size
                    ),
                );
                return;
            }
            if let Some(sp) = tkinfo.sp.as_ref() {
                packetsys
                    .callbacks
                    .set_aspect_ratio(sp.stream_number, slice[0], slice[1]);
            }
        } else if guidcmp(&ext.extension_id, &ASF_DVR_SAMPLEEXTENSION_TIMING_REP_DATA_GUID)
            && ext_size != 48
        {
            packetsys.callbacks.log(
                AsfLogLevel::Warning,
                &format!(
                    "Unknown extension {:08X} data size of {}",
                    ext.extension_id.data1, ext_size
                ),
            );
            return;
        }

        slice = &slice[ext_size..];
    }
}

fn demux_sub_payload<S: AsfStreamReader, C: AsfPacketCallbacks>(
    packetsys: &mut AsfPacketSys<S, C>,
    stream_number: u8,
    sub_payload_data_length: u32,
    pts: VlcTick,
    dts: VlcTick,
    media_object_number: u32,
    media_object_offset: u32,
    b_keyframe: bool,
    b_ignore_pts: bool,
) -> Result<(), ()> {
    if packetsys.deduplicate {
        let is_dup = {
            let Some(tkinfo) = packetsys.callbacks.track_info_mut(stream_number) else {
                return Err(());
            };
            let mut found = false;
            for i in 0..tkinfo.pkt_count.min(ASFPACKET_DEDUPLICATE) {
                if tkinfo.prev[i].media_number == media_object_number
                    && tkinfo.prev[i].media_offset == media_object_offset
                {
                    found = true;
                    break;
                }
            }
            if !found {
                let dedup_index = if tkinfo.pkt_count < ASFPACKET_DEDUPLICATE {
                    let idx = tkinfo.pkt_count;
                    tkinfo.pkt = idx;
                    tkinfo.pkt_count += 1;
                    idx
                } else {
                    tkinfo.pkt = tkinfo.pkt.wrapping_add(1);
                    tkinfo.pkt % ASFPACKET_DEDUPLICATE
                };
                tkinfo.prev[dedup_index].media_number = media_object_number;
                tkinfo.prev[dedup_index].media_offset = media_object_offset;
            }
            found
        };

        if is_dup {
            packetsys.callbacks.log(
                AsfLogLevel::Debug,
                &format!(
                    "dropping duplicate num {} off {}",
                    media_object_number, media_object_offset
                ),
            );
            let want = sub_payload_data_length as usize;
            return match packetsys.stream.skip(want) {
                Ok(n) if n == want => Ok(()),
                _ => Err(()),
            };
        }
    }

    let pending_frames = {
        let Some(tkinfo) = packetsys.callbacks.track_info_mut(stream_number) else {
            return Err(());
        };
        if !tkinfo.frame_chain.is_empty() && media_object_offset == 0 {
            Some(std::mem::take(&mut tkinfo.frame_chain))
        } else {
            None
        }
    };

    if let Some(frames) = pending_frames {
        packetsys.callbacks.send_frames(stream_number, frames);
    }

    let want = sub_payload_data_length as usize;
    let Ok(mut frag) = packetsys.stream.read_frame(want) else {
        packetsys
            .callbacks
            .log(AsfLogLevel::Warning, "cannot read data");
        return Err(());
    };
    if frag.data.len() != want {
        packetsys
            .callbacks
            .log(AsfLogLevel::Warning, "cannot read data");
        return Err(());
    }

    frag.pts = if b_ignore_pts {
        VLC_TICK_INVALID
    } else {
        VLC_TICK_0 + pts
    };
    frag.dts = VLC_TICK_0 + dts;
    if b_keyframe {
        frag.flags |= VLC_FRAME_FLAG_TYPE_I;
    }

    let Some(tkinfo) = packetsys.callbacks.track_info_mut(stream_number) else {
        return Err(());
    };
    tkinfo.frame_chain.push(frag);

    Ok(())
}

fn demux_payload<S: AsfStreamReader, C: AsfPacketCallbacks>(
    packetsys: &mut AsfPacketSys<S, C>,
    pkt: &mut AsfPacket,
    i_payload: usize,
) -> Result<(), ()> {
    if pkt.left == 0 || pkt.skip >= pkt.left as usize || pkt.skip >= pkt.peek.len() {
        return Err(());
    }

    let mut b_packet_keyframe = (pkt.peek[pkt.skip] >> 7) != 0;
    let stream_number = pkt.peek[pkt.skip] & 0x7f;
    pkt.skip += 1;

    let mut media_object_number: u32 = 0;
    let left = (pkt.left as usize).saturating_sub(pkt.skip);
    if !get_value_2b(
        &mut media_object_number,
        &pkt.peek,
        &mut pkt.skip,
        left,
        pkt.property >> 4,
    ) {
        return Err(());
    }
    let mut media_object_offset: u32 = 0;
    let left = (pkt.left as usize).saturating_sub(pkt.skip);
    if !get_value_2b(
        &mut media_object_offset,
        &pkt.peek,
        &mut pkt.skip,
        left,
        pkt.property >> 2,
    ) {
        return Err(());
    }
    let mut replicated_data_length: u32 = 0;
    let left = (pkt.left as usize).saturating_sub(pkt.skip);
    if !get_value_2b(
        &mut replicated_data_length,
        &pkt.peek,
        &mut pkt.skip,
        left,
        pkt.property,
    ) {
        return Err(());
    }

    let mut pkt_time: VlcTick;
    let mut pkt_time_delta: VlcTick = 0;
    let mut payload_data_length: u32 = 0;
    let mut temp_payload_length: u32 = 0;

    // First packet, in case we do not have index to guess preroll start time.
    if packetsys.preroll_start == ASFPACKET_PREROLL_FROM_CURRENT {
        packetsys.preroll_start = pkt.send_time;
    }

    let track_meta = packetsys.callbacks.track_info_mut(stream_number).map(|ti| {
        (
            ti.cat,
            ti.sp.clone(),
            ti.esp.clone(),
        )
    });

    let Some((tk_cat, tk_sp, tk_esp)) = track_meta else {
        pkt.skip += payload_data_length as usize;
        return Ok(());
    };

    // Ignore PTS delta with video when not set by mux.
    let mut b_ignore_pts = tk_cat == EsCategory::Video;

    if (pkt.left as usize).saturating_sub(pkt.skip) < replicated_data_length as usize
        || pkt.peek.len().saturating_sub(pkt.skip) < replicated_data_length as usize
    {
        return Err(());
    }

    // Non-compressed payload
    if replicated_data_length > 7 {
        // Followed by 2 optional DWORDs: offset in media and *media* presentation time.
        pkt_time = vlc_tick_from_ms(get_dwle(&pkt.peek[pkt.skip + 4..]) as i64);

        // Parse payload extensions (See 7.3.1).
        if let Some(esp) = tk_esp {
            let mut tmp_tk = AsfTrackInfo::new();
            tmp_tk.sp = tk_sp.clone();
            tmp_tk.esp = Some(esp);
            let ext_end = pkt.skip + replicated_data_length as usize;
            let ext_slice = &pkt.peek[pkt.skip + 8..ext_end];
            parse_payload_extensions(packetsys, &tmp_tk, ext_slice, &mut b_packet_keyframe);
        }

        pkt_time -= packetsys.preroll;
        pkt.skip += replicated_data_length as usize;
    } else if replicated_data_length == 0 {
        // Optional DWORDs missing.
        pkt_time = pkt.send_time;
    } else if replicated_data_length == 1 {
        // Compressed payload: media_object_offset is *media* presentation time,
        // next byte is *media* presentation time delta.
        pkt_time_delta = vlc_tick_from_ms(pkt.peek[pkt.skip] as i64);
        b_ignore_pts = false;
        pkt_time = vlc_tick_from_ms(media_object_offset as i64);
        pkt_time -= packetsys.preroll;
        pkt.skip += 1;
        media_object_offset = 0;
    } else {
        // >1 && <8: Invalid replicated length!
        packetsys
            .callbacks
            .log(AsfLogLevel::Warning, "Invalid replicated data length detected.");
        if (pkt.length as usize) < pkt.skip + pkt.padding_length as usize {
            return Err(());
        }
        payload_data_length = pkt.length - pkt.padding_length - pkt.skip as u32;
        pkt.skip += payload_data_length as usize;
        return Ok(());
    }

    if pkt.left == 0 || pkt.skip >= pkt.left as usize {
        return Err(());
    }

    let b_preroll_done = pkt.send_time > (packetsys.preroll_start + packetsys.preroll);

    if pkt_time < 0 {
        pkt_time = 0;
    }

    if pkt.multiple {
        let left = (pkt.left as usize).saturating_sub(pkt.skip);
        if !get_value_2b(
            &mut temp_payload_length,
            &pkt.peek,
            &mut pkt.skip,
            left,
            pkt.length_type,
        ) {
            return Err(());
        }
    } else {
        if (pkt.length as usize) < pkt.skip + pkt.padding_length as usize {
            return Err(());
        }
        temp_payload_length = pkt.length - pkt.padding_length - pkt.skip as u32;
    }

    payload_data_length = temp_payload_length;

    packetsys.callbacks.log(
        AsfLogLevel::Debug,
        &format!(
            "payload({}) stream_number:{} media_object_number:{} media_object_offset:{} replicated_data_length:{} payload_data_length {} pkttime={} st={}",
            i_payload + 1,
            stream_number,
            media_object_number,
            media_object_offset,
            replicated_data_length,
            payload_data_length,
            pkt_time,
            ms_from_vlc_tick(pkt.send_time),
        ),
    );

    if payload_data_length == 0 || payload_data_length > pkt.left {
        packetsys.callbacks.log(
            AsfLogLevel::Debug,
            &format!(
                "  payload length problem {} {} {}",
                pkt.multiple as u8, payload_data_length, pkt.left
            ),
        );
        return Err(());
    }

    if packetsys.callbacks.do_skip(stream_number, b_packet_keyframe) {
        pkt.skip += payload_data_length as usize;
        return Ok(());
    }

    if b_preroll_done {
        packetsys.callbacks.update_time(stream_number, pkt_time);
    }

    packetsys.callbacks.update_send_time(pkt.send_time);

    let time_offset_ticks = tk_sp
        .as_ref()
        .map(|sp| vlc_tick_from_msftime(sp.time_offset))
        .unwrap_or(0);

    let mut subpayload_delta: VlcTick = 0;
    while payload_data_length > 0 && pkt.skip < pkt.left as usize {
        let mut sub_payload_data_length = payload_data_length;
        if replicated_data_length == 1 {
            if pkt.skip >= pkt.peek.len() {
                return Err(());
            }
            sub_payload_data_length = pkt.peek[pkt.skip] as u32;
            pkt.skip += 1;
            payload_data_length -= 1;
            if sub_payload_data_length > payload_data_length {
                pkt.skip += payload_data_length as usize;
                return Ok(());
            }
        }

        if pkt.skip > 0 {
            match packetsys.stream.skip(pkt.skip) {
                Ok(n) if n == pkt.skip => {}
                _ => {
                    packetsys
                        .callbacks
                        .log(AsfLogLevel::Warning, "unexpected end of file");
                    return Err(());
                }
            }
        }

        let payload_pts = pkt_time + subpayload_delta - time_offset_ticks;
        let payload_dts = pkt_time - time_offset_ticks;

        if sub_payload_data_length > 0 {
            demux_sub_payload(
                packetsys,
                stream_number,
                sub_payload_data_length,
                payload_pts,
                payload_dts,
                media_object_number,
                media_object_offset,
                b_packet_keyframe,
                b_ignore_pts,
            )?;
        }

        let consumed = pkt.skip + sub_payload_data_length as usize;
        if (pkt.left as usize) > consumed {
            pkt.left -= consumed as u32;
        } else {
            pkt.left = 0;
        }
        pkt.skip = 0;

        if pkt.left > 0 {
            let Ok(peeked) = packetsys.stream.peek(pkt.left as usize) else {
                packetsys
                    .callbacks
                    .log(AsfLogLevel::Warning, "unexpected end of file");
                return Err(());
            };
            if peeked.is_empty() || peeked.len() < pkt.left as usize {
                packetsys
                    .callbacks
                    .log(AsfLogLevel::Warning, "unexpected end of file");
                return Err(());
            }
            pkt.peek = peeked;
        }

        if sub_payload_data_length <= payload_data_length {
            payload_data_length -= sub_payload_data_length;
        } else {
            payload_data_length = 0;
        }

        subpayload_delta += pkt_time_delta;
    }

    Ok(())
}

fn loop_error_recovery<S: AsfStreamReader, C: AsfPacketCallbacks>(
    packetsys: &mut AsfPacketSys<S, C>,
    data_packet_min: u32,
    data_packet_max: u32,
) -> AsfPacketStatus {
    packetsys
        .callbacks
        .log(AsfLogLevel::Warning, "unsupported packet header");
    if data_packet_min != data_packet_max {
        packetsys
            .callbacks
            .log(AsfLogLevel::Error, "unsupported packet header, fatal error");
        return AsfPacketStatus::FatalError;
    }
    let want = data_packet_min as usize;
    match packetsys.stream.skip(want) {
        Ok(n) if n == want => AsfPacketStatus::Ok,
        _ => {
            packetsys
                .callbacks
                .log(AsfLogLevel::Warning, "cannot skip data, EOF ?");
            AsfPacketStatus::EndOrSkip
        }
    }
}

/// Demuxes a single ASF Data Packet from the stream (`DemuxASFPacket`).
pub fn demux_asf_packet<S: AsfStreamReader, C: AsfPacketCallbacks>(
    packetsys: &mut AsfPacketSys<S, C>,
    data_packet_min: u32,
    data_packet_max: u32,
    data_begin: u64,
    data_end: u64,
) -> AsfPacketStatus {
    let read_pos = packetsys.stream.tell();
    if read_pos < data_begin
        || (data_end != 0
            && (data_packet_min as u64 > data_end
                || read_pos > data_end - data_packet_min as u64))
    {
        return AsfPacketStatus::EndOrSkip;
    }

    let Ok(p_peek_min) = packetsys.stream.peek(data_packet_min as usize) else {
        packetsys
            .callbacks
            .log(AsfLogLevel::Warning, "unexpected end of file");
        return AsfPacketStatus::EndOrSkip;
    };
    if p_peek_min.is_empty() || p_peek_min.len() < data_packet_min as usize {
        packetsys
            .callbacks
            .log(AsfLogLevel::Warning, "unexpected end of file");
        return AsfPacketStatus::EndOrSkip;
    }

    let mut skip: usize = 0;

    // Parse error correction if present.
    if (p_peek_min[0] & 0x80) != 0 {
        let error_correction_data_length = (p_peek_min[0] & 0x0f) as usize;
        let opaque_data_present = (p_peek_min[0] >> 4) & 0x01;
        let error_correction_length_type = (p_peek_min[0] >> 5) & 0x03;
        skip += 1;

        if error_correction_length_type != 0x00
            || opaque_data_present != 0
            || error_correction_data_length != 0x02
        {
            return loop_error_recovery(packetsys, data_packet_min, data_packet_max);
        }

        skip += error_correction_data_length;
    } else {
        packetsys
            .callbacks
            .log(AsfLogLevel::Warning, "no error correction");
    }

    // Sanity check.
    if skip + 2 >= data_packet_min as usize {
        return loop_error_recovery(packetsys, data_packet_min, data_packet_max);
    }

    let mut pkt = AsfPacket::default();
    let packet_flags = p_peek_min[skip] as u32;
    skip += 1;
    pkt.property = p_peek_min[skip] as u32;
    skip += 1;
    pkt.multiple = (packet_flags & 0x01) != 0;

    pkt.length = if packetsys.can_hold_multiple_packets {
        data_packet_max
    } else {
        data_packet_min
    };
    pkt.padding_length = 0;

    let left = (data_packet_min as usize).saturating_sub(skip);
    if !get_value_2b(
        &mut pkt.length,
        &p_peek_min,
        &mut skip,
        left,
        packet_flags >> 5,
    ) {
        return loop_error_recovery(packetsys, data_packet_min, data_packet_max);
    }
    let mut packet_sequence: u32 = 0;
    let left = (data_packet_min as usize).saturating_sub(skip);
    if !get_value_2b(
        &mut packet_sequence,
        &p_peek_min,
        &mut skip,
        left,
        packet_flags >> 1,
    ) {
        return loop_error_recovery(packetsys, data_packet_min, data_packet_max);
    }
    let _ = packet_sequence;
    let left = (data_packet_min as usize).saturating_sub(skip);
    if !get_value_2b(
        &mut pkt.padding_length,
        &p_peek_min,
        &mut skip,
        left,
        packet_flags >> 3,
    ) {
        return loop_error_recovery(packetsys, data_packet_min, data_packet_max);
    }

    if pkt.padding_length > pkt.length {
        packetsys.callbacks.log(
            AsfLogLevel::Warning,
            &format!("Too large padding: {}", pkt.padding_length),
        );
        return loop_error_recovery(packetsys, data_packet_min, data_packet_max);
    }

    if pkt.length < data_packet_min {
        // If packet length is too short, there is extra padding.
        pkt.padding_length += data_packet_min - pkt.length;
        pkt.length = data_packet_min;
    }

    if skip + 4 > data_packet_min as usize {
        return loop_error_recovery(packetsys, data_packet_min, data_packet_max);
    }

    pkt.send_time = vlc_tick_from_ms(get_dwle(&p_peek_min[skip..]) as i64);
    skip += 4;
    // 2-byte packet duration field (unused in demuxer).
    skip += 2;

    let mut read_length = pkt.length;
    if data_end != 0
        && (pkt.length as u64 > data_end || read_pos > data_end - pkt.length as u64)
    {
        if !packetsys.can_hold_multiple_packets {
            packetsys.callbacks.log(
                AsfLogLevel::Warning,
                &format!(
                    "pkt size {} at {} does not fit data chunk size {}",
                    pkt.length, read_pos, data_packet_max
                ),
            );
            return AsfPacketStatus::EndOrSkip;
        }
        read_length = (data_end - read_pos) as u32;
    }

    let Ok(p_peek_full) = packetsys.stream.peek(read_length as usize) else {
        packetsys
            .callbacks
            .log(AsfLogLevel::Warning, "unexpected end of file");
        return AsfPacketStatus::EndOrSkip;
    };
    if p_peek_full.is_empty() || pkt.length == 0 || p_peek_full.len() < read_length as usize {
        packetsys
            .callbacks
            .log(AsfLogLevel::Warning, "unexpected end of file");
        return AsfPacketStatus::EndOrSkip;
    }

    let mut payload_count: usize = 1;
    pkt.length_type = 0x02;
    if pkt.multiple {
        if skip + 1 >= data_packet_min as usize || skip >= p_peek_full.len() {
            return loop_error_recovery(packetsys, data_packet_min, data_packet_max);
        }
        payload_count = (p_peek_full[skip] & 0x3f) as usize;
        pkt.length_type = ((p_peek_full[skip] >> 6) & 0x03) as u32;
        skip += 1;
    }

    packetsys
        .callbacks
        .log(AsfLogLevel::Debug, &format!("{} payloads", payload_count));

    pkt.skip = skip;
    pkt.peek = p_peek_full;
    pkt.left = read_length;

    for i_payload in 0..payload_count {
        if packetsys.can_hold_multiple_packets && pkt.left == 0 {
            break;
        }
        if demux_payload(packetsys, &mut pkt, i_payload).is_err() {
            packetsys.callbacks.log(
                AsfLogLevel::Warning,
                &format!("payload err {} / {}", i_payload + 1, payload_count),
            );
            return AsfPacketStatus::EndOrSkip;
        }
    }

    if pkt.left > 0 {
        let toskip = if pkt.left > pkt.padding_length && !packetsys.can_hold_multiple_packets {
            packetsys.callbacks.log(
                AsfLogLevel::Warning,
                &format!(
                    "Didn't read {} bytes in the packet at {}",
                    pkt.left - pkt.padding_length,
                    packetsys.stream.tell()
                ),
            );
            pkt.left
        } else if pkt.left < pkt.padding_length {
            packetsys.callbacks.log(
                AsfLogLevel::Warning,
                &format!(
                    "Read {} too much bytes from the packet",
                    pkt.padding_length - pkt.left
                ),
            );
            if packetsys.can_hold_multiple_packets {
                pkt.left
            } else {
                0
            }
        } else {
            pkt.padding_length
        };

        if toskip > 0 {
            let want = toskip as usize;
            match packetsys.stream.skip(want) {
                Ok(n) if n == want => {}
                _ => {
                    packetsys
                        .callbacks
                        .log(AsfLogLevel::Error, "cannot skip data, EOF ?");
                    return AsfPacketStatus::EndOrSkip;
                }
            }
        }
    }

    AsfPacketStatus::Ok
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct TestCallbacks {
        tracks: HashMap<u8, AsfTrackInfo>,
        sent: Vec<(u8, Vec<VlcFrame>)>,
        aspect_ratios: Vec<(u8, u8, u8)>,
        last_send_time: Option<VlcTick>,
    }

    impl TestCallbacks {
        fn new() -> Self {
            Self {
                tracks: HashMap::new(),
                sent: Vec::new(),
                aspect_ratios: Vec::new(),
                last_send_time: None,
            }
        }
    }

    impl AsfPacketCallbacks for TestCallbacks {
        fn send_frames(&mut self, stream_number: u8, frames: Vec<VlcFrame>) {
            self.sent.push((stream_number, frames));
        }

        fn track_info_mut(&mut self, stream_number: u8) -> Option<&mut AsfTrackInfo> {
            self.tracks.get_mut(&stream_number)
        }

        fn update_send_time(&mut self, send_time: VlcTick) {
            self.last_send_time = Some(send_time);
        }

        fn set_aspect_ratio(&mut self, stream_number: u8, ar_x: u8, ar_y: u8) {
            self.aspect_ratios.push((stream_number, ar_x, ar_y));
        }
    }

    #[test]
    fn test_get_value_2b_variants() {
        let buf = [0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77];
        let mut var = 0xdead_beef;
        let mut skip = 0;

        // 00 -> leaves `var` unchanged and does not advance skip.
        assert!(get_value_2b(&mut var, &buf, &mut skip, buf.len(), 0));
        assert_eq!(var, 0xdead_beef);
        assert_eq!(skip, 0);

        // 01 -> 1 byte.
        assert!(get_value_2b(&mut var, &buf, &mut skip, buf.len(), 1));
        assert_eq!(var, 0x11);
        assert_eq!(skip, 1);

        // 10 -> 2 bytes LE.
        let left = buf.len() - skip;
        assert!(get_value_2b(&mut var, &buf, &mut skip, left, 2));
        assert_eq!(var, 0x3322);
        assert_eq!(skip, 3);

        // 11 -> 4 bytes LE.
        let left = buf.len() - skip;
        assert!(get_value_2b(&mut var, &buf, &mut skip, left, 3));
        assert_eq!(var, 0x7766_5544);
        assert_eq!(skip, 7);

        // Insufficient bytes -> returns false.
        assert!(!get_value_2b(&mut var, &buf, &mut skip, 0, 1));
    }

    #[test]
    fn test_demux_single_uncompressed_asf_packet_and_flush() {
        // Build a 32-byte fixed-size ASF data packet with:
        // - ECC (3 bytes): 0x82, 0x00, 0x00
        // - Length flags: 0x00 (single payload, no length/seq/padding fields)
        // - Property flags: 0x5D (01_01_11_01 -> obj_num=1B, obj_off=1B, repl_len=1B, stream=1B)
        //   0x5D >> 4 = 0b0101 -> bits=1 (1 byte obj_num)
        //   0x5D >> 2 = 0b010111 -> bits=3 (4 bytes? wait: 0b0101_01_01 = 0x55 gives 1B/1B/1B)
        // Use property = 0x55 (bits: 01, 01, 01 -> 1B obj_num, 1B obj_off, 1B repl_len)
        // - Send time: 1000 ms (LE u32)
        // - Duration: 40 ms (LE u16)
        // - Payload header:
        //   - stream_number | keyframe: 0x81 (keyframe=1, stream=1)
        //   - media_object_number: 1
        //   - media_object_offset: 0
        //   - replicated_data_length: 8
        //   - replicated data (8 bytes): media_obj_size=9, pts_ms=1500
        // - Payload data: 9 bytes = 32 bytes total.
        let mut pkt = Vec::new();
        pkt.extend_from_slice(&[0x82, 0x00, 0x00]); // ECC
        pkt.push(0x00); // packet flags (single payload)
        pkt.push(0x55); // property flags (1B, 1B, 1B)
        pkt.extend_from_slice(&1000u32.to_le_bytes()); // send time = 1000 ms
        pkt.extend_from_slice(&40u16.to_le_bytes()); // duration = 40 ms
        pkt.push(0x81); // keyframe + stream 1
        pkt.push(1); // media_object_number = 1
        pkt.push(0); // media_object_offset = 0
        pkt.push(8); // replicated_data_length = 8
        pkt.extend_from_slice(&9u32.to_le_bytes()); // media object size
        pkt.extend_from_slice(&1500u32.to_le_bytes()); // presentation time = 1500 ms
        pkt.extend_from_slice(b"HELLO_ASF"); // 9 bytes payload
        assert_eq!(pkt.len(), 32);

        // Append a second packet with media_object_offset = 0 to trigger pf_send for packet 1.
        let mut pkt2 = pkt.clone();
        pkt2[12] = 2; // media_object_number = 2
        let mut stream_bytes = pkt;
        stream_bytes.extend_from_slice(&pkt2);

        let reader = MemoryStreamReader::new(stream_bytes.clone());
        let mut cb = TestCallbacks::new();
        let mut ti = AsfTrackInfo::new();
        asf_packet_track_init(&mut ti);
        ti.cat = EsCategory::Audio;
        cb.tracks.insert(1, ti);

        let mut sys = AsfPacketSys::new(reader, cb);
        let end = stream_bytes.len() as u64;

        assert_eq!(
            demux_asf_packet(&mut sys, 32, 32, 0, end),
            AsfPacketStatus::Ok
        );
        assert_eq!(sys.callbacks.last_send_time, Some(vlc_tick_from_ms(1000)));
        assert_eq!(
            demux_asf_packet(&mut sys, 32, 32, 0, end),
            AsfPacketStatus::Ok
        );

        assert_eq!(sys.callbacks.sent.len(), 1);
        let (stream_no, frames) = &sys.callbacks.sent[0];
        assert_eq!(*stream_no, 1);
        assert_eq!(frames.len(), 1);
        assert_eq!(&frames[0].data, b"HELLO_ASF");
        assert_eq!(frames[0].pts, VLC_TICK_0 + vlc_tick_from_ms(1500));
        assert_eq!(frames[0].flags & VLC_FRAME_FLAG_TYPE_I, VLC_FRAME_FLAG_TYPE_I);
    }

    #[test]
    fn test_payload_extensions_par_and_dvr_keyframe() {
        let reader = MemoryStreamReader::new(Vec::new());
        let cb = TestCallbacks::new();
        let mut sys = AsfPacketSys::new(reader, cb);

        let mut tk = AsfTrackInfo::new();
        tk.sp = Some(AsfStreamProperties {
            stream_number: 2,
            time_offset: 0,
        });
        tk.esp = Some(AsfExtendedStreamProperties {
            extensions: vec![
                AsfPayloadExtensionSystem {
                    extension_id: MFASF_SAMPLEEXTENSION_PIXELASPECTRATIO_GUID,
                    data_size: 2,
                    info: Vec::new(),
                },
                AsfPayloadExtensionSystem {
                    extension_id: ASF_DVR_SAMPLEEXTENSION_VIDEOFRAME_GUID,
                    data_size: 4,
                    info: Vec::new(),
                },
            ],
        });

        let mut ext_data = Vec::new();
        ext_data.extend_from_slice(&[16, 9]); // PAR 16:9
        let video_flags = ASF_EXTENSION_VIDEOFRAME_NEWFRAME | ASF_EXTENSION_VIDEOFRAME_IFRAME;
        ext_data.extend_from_slice(&video_flags.to_le_bytes());

        let mut keyframe = false;
        parse_payload_extensions(&mut sys, &tk, &ext_data, &mut keyframe);
        assert!(keyframe);
        assert_eq!(sys.callbacks.aspect_ratios, vec![(2, 16, 9)]);
    }

    #[test]
    fn test_variable_packet_header_error_is_fatal() {
        // Unsupported ECC flags (0xFF) with min != max triggers FatalError (-1).
        let data = vec![0xFF; 16];
        let reader = MemoryStreamReader::new(data);
        let cb = TestCallbacks::new();
        let mut sys = AsfPacketSys::new(reader, cb);

        let status = demux_asf_packet(&mut sys, 16, 32, 0, 16);
        assert_eq!(status, AsfPacketStatus::FatalError);
        assert_eq!(status.as_i32(), -1);
    }

    #[test]
    fn test_msftime_and_track_reset() {
        assert_eq!(vlc_tick_from_msftime(10_000_000), CLOCK_FREQ);
        let mut ti = AsfTrackInfo::new();
        ti.frame_chain.push(VlcFrame::new(vec![1, 2, 3]));
        ti.pkt_count = 3;
        ti.pkt = 2;
        asf_packet_track_reset(&mut ti);
        assert!(ti.frame_chain.is_empty());
        assert_eq!(ti.pkt_count, 0);
        assert_eq!(ti.pkt, 0);
    }
}
