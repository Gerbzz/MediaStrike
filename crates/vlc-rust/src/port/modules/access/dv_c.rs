//! Pure-Rust port of `videolan/vlc` `modules/access/dv.c`.
//!
//! Original C module:
//! - Upstream path: `modules/access/dv.c`
//! - Description: Digital Video (Firewire / IEEE 1394) input access plug-in
//! - Copyright (C) 2005 M2X (Author: Jean-Paul Saman)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

/// VLC module descriptor metadata matching `vlc_module_begin ()` in `modules/access/dv.c`.
pub const MODULE_NAME: &str = "dv";
pub const MODULE_SHORTNAME: &str = "DV";
pub const MODULE_DESCRIPTION: &str = "Digital Video (Firewire/ieee1394) input";
pub const MODULE_CAPABILITY: &str = "access";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SHORTCUTS: &[&str] = &["dv", "raw1394"];

/// Isochronous receive ring capacity (`ISOCHRONOUS_QUEUE_LENGTH`).
pub const ISOCHRONOUS_QUEUE_LENGTH: usize = 1000;
/// Maximum IEEE-1394 isochronous packet size in bytes (`ISOCHRONOUS_MAX_PACKET_SIZE`).
pub const ISOCHRONOUS_MAX_PACKET_SIZE: usize = 4096;
/// Maximum number of host controller ports queried from raw1394 (`port_inf[16]`).
pub const RAW1394_MAX_PORTS: usize = 16;
/// Default IEEE-1394 isochronous broadcast channel (`p_sys->i_channel = 63`).
pub const DV_DEFAULT_CHANNEL: i32 = 63;
/// Default `"live-caching"` delay in milliseconds used by `STREAM_GET_PTS_DELAY`.
pub const DV_DEFAULT_LIVE_CACHING_MS: i64 = 300;
/// Size of an allocated DV frame buffer (`block_Alloc(144000)`).
pub const DV_FRAME_SIZE: usize = 144_000;
/// Size in bytes of a single DV DIF block.
pub const DV_DIF_BLOCK_SIZE: usize = 80;
/// Number of DIF blocks per DV DIF sequence.
pub const DV_DIF_BLOCKS_PER_SEQUENCE: usize = 150;
/// Byte stride of one DIF sequence (`150 * 80 = 12_000`).
pub const DV_SEQUENCE_SIZE: usize = DV_DIF_BLOCKS_PER_SEQUENCE * DV_DIF_BLOCK_SIZE;
/// Isochronous CIP header bytes skipped before DIF payload (`data + 8`).
pub const DV_CIP_HEADER_SIZE: usize = 8;
/// Minimum packet length (exclusive of 16) required to process a DV packet (`length > 16`).
pub const DV_MIN_PACKET_LEN: usize = 17;
/// Payload size copied per DIF section packet (`memcpy(..., p, 480)`).
pub const DV_DIF_WRITE_SIZE: usize = 480;
/// Thread name set by `vlc_thread_set_name("vlc-dv-1394")`.
pub const DV_THREAD_NAME: &str = "vlc-dv-1394";

/// AV/C subunit type identifier for VCR/tape recorder devices (`AVC1394_SUBUNIT_TYPE_VCR`).
pub const AVC1394_SUBUNIT_TYPE_VCR: u32 = 4 << 19;
/// AV/C VCR play-forward operand (`AVC1394_VCR_OPERAND_PLAY_FORWARD`).
pub const AVC1394_VCR_OPERAND_PLAY_FORWARD: u32 = 0xC3;
/// AV/C VCR play-forward-pause operand (`AVC1394_VCR_OPERAND_PLAY_FORWARD_PAUSE`).
pub const AVC1394_VCR_OPERAND_PLAY_FORWARD_PAUSE: u32 = 0xC4;

/// Disposition returned by `Raw1394Handler` (`enum raw1394_iso_disposition`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum Raw1394IsoDisposition {
    #[default]
    Continue = 0,
    Defer = 1,
    Drop = 2,
    Error = 3,
}

/// DMA reception mode (`raw1394_iso_dma_recv_mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum Raw1394DmaMode {
    #[default]
    Default,
    BufferFill,
    PacketPerBuffer,
}

/// ROM1394 node classification (`rom1394_node_types`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum Rom1394NodeType {
    #[default]
    Unknown,
    Avc,
    Sbp2,
    Cpu,
}

/// DV DIF section types decoded from `p[0] >> 5`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
#[repr(u8)]
pub enum DifSectionType {
    Header = 0,
    Subcode = 1,
    Vaux = 2,
    Audio = 3,
    Video = 4,
}

impl DifSectionType {
    /// Decodes the 3-bit section type from the first DIF byte (`p[0] >> 5`).
    pub const fn from_byte(first_byte: u8) -> Option<Self> {
        match first_byte >> 5 {
            0 => Some(Self::Header),
            1 => Some(Self::Subcode),
            2 => Some(Self::Vaux),
            3 => Some(Self::Audio),
            4 => Some(Self::Video),
            _ => None,
        }
    }
}

/// Host adapter port information (`struct raw1394_portinfo`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Raw1394PortInfo {
    pub nodes: i32,
    pub name: String,
}

/// Config ROM directory metadata (`rom1394_directory`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Rom1394Directory {
    pub node_type: Rom1394NodeType,
    pub unit_spec_id: u32,
    pub unit_sw_version: u32,
    pub label: String,
}

/// Stream access control queries handled by `Control()` in `modules/access/dv.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum StreamControl {
    CanPause,
    CanSeek,
    CanFastSeek,
    CanControlPace,
    GetPtsDelay,
    SetPauseState(bool),
}

/// Result returned by `DvAccess::control`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum StreamControlReply {
    Bool(bool),
    PtsDelay(VlcTick),
    Ack,
}

/// Isochronous packet callback type mirroring `raw1394_iso_recv_handler_t`.
pub type IsoPacketCallback<'a> =
    &'a mut dyn FnMut(&[u8], u8, u8, u8, u32, u32) -> Raw1394IsoDisposition;

/// Abstraction over a `raw1394handle_t` / `avc1394` device handle.
pub trait FirewireHandle: Send {
    fn get_port_info(&self, max_ports: usize) -> VlcResult<Vec<Raw1394PortInfo>>;
    fn set_port(&mut self, port: i32) -> VlcResult<()>;
    fn get_nodecount(&self) -> i32;

    fn iso_recv_init(
        &mut self,
        queue_len: usize,
        max_packet_size: usize,
        channel: i32,
        dma_mode: Raw1394DmaMode,
        irq_interval: i32,
    ) -> VlcResult<()>;

    fn iso_recv_start(&mut self, start_on_cycle: i32, tag_mask: i32, sync: i32) -> VlcResult<()>;
    fn iso_shutdown(&mut self);

    /// Polls for pending raw1394 events (`POLLIN | POLLPRI`), returning `Ok(true)` if ready.
    fn poll_ready(&self, timeout_ms: i32) -> VlcResult<bool>;
    fn loop_iterate(&mut self, handler: IsoPacketCallback<'_>) -> VlcResult<()>;

    fn update_generation(&mut self, generation: u32);
    fn rom_get_guid(&self, node: i32) -> VlcResult<u64>;
    fn rom_get_directory(&self, node: i32) -> VlcResult<Rom1394Directory>;
    fn avc_check_subunit_type(&self, node: i32, subunit_type: u32) -> bool;

    fn avc_vcr_is_recording(&self, phy_id: i32) -> bool;
    fn avc_vcr_is_playing(&self, phy_id: i32) -> u32;
    fn avc_vcr_play(&mut self, phy_id: i32) -> VlcResult<()>;
    fn avc_vcr_pause(&mut self, phy_id: i32) -> VlcResult<()>;
    fn avc_vcr_stop(&mut self, phy_id: i32) -> VlcResult<()>;
}

/// Factory for creating raw1394/avc1394 handles (`raw1394_new_handle`).
pub trait FirewireBus: Send + Sync {
    fn new_handle(&self) -> VlcResult<Box<dyn FirewireHandle>>;
}

/// Default bus implementation when no FireWire/raw1394 kernel driver is present.
#[derive(Debug, Default, Copy, Clone)]
pub struct NoFirewireBus;

impl FirewireBus for NoFirewireBus {
    fn new_handle(&self) -> VlcResult<Box<dyn FirewireHandle>> {
        Err(VlcError::NotFound(
            "no Firewire (IEEE1394/raw1394) host adapter available".to_owned(),
        ))
    }
}

/// Configuration for opening a DV FireWire access stream (`access_sys_t` fields).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvConfig {
    /// Host port index (`0` by default in `dv.c`, or `-1` to scan all ports).
    pub port: i32,
    /// Isochronous channel (`63` by default).
    pub channel: i32,
    /// Optional explicit 64-bit node GUID (`0` to auto-select the first AV/C VCR node).
    pub guid: u64,
    /// `"live-caching"` value in milliseconds (`300` ms default).
    pub live_caching_ms: i64,
    /// Poll slice in milliseconds used by the pure-Rust event thread loop.
    pub poll_timeout_ms: i32,
}

impl Default for DvConfig {
    fn default() -> Self {
        Self {
            port: 0,
            channel: DV_DEFAULT_CHANNEL,
            guid: 0,
            live_caching_ms: DV_DEFAULT_LIVE_CACHING_MS,
            poll_timeout_ms: 25,
        }
    }
}

/// Reassembles incoming IEEE-1394 isochronous DV packets into 144,000-byte frames.
///
/// Mirrors `Raw1394Handler` and `event_thread_t` frame state in `modules/access/dv.c`.
#[derive(Debug)]
pub struct DifFrameAssembler {
    current_frame: Option<Vec<u8>>,
    completed_frames: Arc<Mutex<VecDeque<VlcFrame>>>,
}

impl DifFrameAssembler {
    /// Creates a new assembler pushing completed frames into `completed_frames`.
    pub fn new(completed_frames: Arc<Mutex<VecDeque<VlcFrame>>>) -> Self {
        Self {
            current_frame: None,
            completed_frames,
        }
    }

    /// Returns `true` if a frame is currently being assembled.
    pub fn has_partial_frame(&self) -> bool {
        self.current_frame.is_some()
    }

    /// Releases any buffered partial frame (called during `Close()`).
    pub fn clear(&mut self) {
        self.current_frame = None;
    }

    /// Computes the byte offset inside a 144,000-byte DV frame for a DIF packet.
    ///
    /// Returns `None` for invalid/unknown section types (`default:` branch in `Raw1394Handler`).
    pub fn dif_packet_offset(
        section_type: u8,
        dif_sequence: usize,
        dif_block: usize,
    ) -> Option<usize> {
        let seq_base = dif_sequence.checked_mul(DV_SEQUENCE_SIZE)?;
        let block_offset = match DifSectionType::from_byte(section_type << 5)? {
            DifSectionType::Header => 0,
            DifSectionType::Subcode => (1usize.checked_add(dif_block)?).checked_mul(DV_DIF_BLOCK_SIZE)?,
            DifSectionType::Vaux => (3usize.checked_add(dif_block)?).checked_mul(DV_DIF_BLOCK_SIZE)?,
            DifSectionType::Audio => dif_block
                .checked_mul(16)?
                .checked_add(6)?
                .checked_mul(DV_DIF_BLOCK_SIZE)?,
            DifSectionType::Video => (dif_block / 15)
                .checked_add(dif_block)?
                .checked_add(7)?
                .checked_mul(DV_DIF_BLOCK_SIZE)?,
        };
        seq_base.checked_add(block_offset)
    }

    /// Processes a single raw1394 isochronous packet (`Raw1394Handler`).
    pub fn process_iso_packet(&mut self, data: &[u8]) -> Raw1394IsoDisposition {
        if data.len() < DV_MIN_PACKET_LEN {
            return Raw1394IsoDisposition::Continue;
        }

        let payload = &data[DV_CIP_HEADER_SIZE..];
        let section_type = payload[0] >> 5;
        let dif_sequence = (payload[1] >> 4) as usize;
        let dif_block = payload[2] as usize;

        // Start of a new frame: flush the previous frame to the output queue.
        if section_type == 0 && dif_sequence == 0 {
            if let Some(finished) = self.current_frame.take()
                && let Ok(mut queue) = self.completed_frames.lock()
            {
                queue.push_back(VlcFrame::new(finished));
            }
            self.current_frame = Some(vec![0u8; DV_FRAME_SIZE]);
        }

        let Some(frame) = self.current_frame.as_mut() else {
            return Raw1394IsoDisposition::Continue;
        };

        let Some(offset) = Self::dif_packet_offset(section_type, dif_sequence, dif_block) else {
            // Matches `default: block_Release(p_block);` in `dv.c`.
            self.current_frame = None;
            return Raw1394IsoDisposition::Continue;
        };

        let copy_len = payload.len().min(DV_DIF_WRITE_SIZE);
        if let Some(end) = offset.checked_add(copy_len)
            && end <= frame.len()
        {
            frame[offset..end].copy_from_slice(&payload[..copy_len]);
        }

        Raw1394IsoDisposition::Continue
    }
}

/// Top-level `Raw1394Handler` entry point matching the C callback signature.
pub fn raw1394_handler(
    assembler: &mut DifFrameAssembler,
    data: &[u8],
    _channel: u8,
    _tag: u8,
    _sy: u8,
    _cycle: u32,
    _dropped: u32,
) -> Raw1394IsoDisposition {
    assembler.process_iso_packet(data)
}

/// Returns the number of IEEE-1394 ports on the host (`Raw1394GetNumPorts`).
pub fn raw1394_get_num_ports(bus: &dyn FirewireBus) -> VlcResult<usize> {
    let handle = bus.new_handle()?;
    let ports = handle.get_port_info(RAW1394_MAX_PORTS)?;
    Ok(ports.len())
}

/// Opens a raw1394 handle and binds it to `port` (`Raw1394Open`).
pub fn raw1394_open(bus: &dyn FirewireBus, port: i32) -> VlcResult<Box<dyn FirewireHandle>> {
    let mut handle = bus.new_handle()?;
    let _ports = handle.get_port_info(RAW1394_MAX_PORTS)?;
    handle.set_port(port)?;
    Ok(handle)
}

/// Closes a raw1394 handle (`Raw1394Close`).
pub fn raw1394_close(handle: Box<dyn FirewireHandle>) {
    drop(handle);
}

/// Discovers the matching AV/C VCR device node or explicit GUID node (`DiscoverAVC`).
///
/// Updates `*port` with the discovered port index and returns the node ID, or `-1` if none found.
pub fn discover_avc(bus: &dyn FirewireBus, port: &mut i32, guid: u64) -> VlcResult<i32> {
    let num_ports = raw1394_get_num_ports(bus)? as i32;
    let (start_port, end_port) = if *port >= 0 {
        (*port, *port + 1)
    } else {
        (0, num_ports)
    };

    for j in start_port..end_port {
        let handle = match raw1394_open(bus, j) {
            Ok(h) => h,
            Err(_) => return Ok(-1),
        };

        let nodecount = handle.get_nodecount();
        for i in 0..nodecount {
            if guid != 0 {
                if handle.rom_get_guid(i).ok() == Some(guid) {
                    *port = j;
                    raw1394_close(handle);
                    return Ok(i);
                }
            } else {
                let Ok(rom_dir) = handle.rom_get_directory(i) else {
                    continue;
                };
                if rom_dir.node_type == Rom1394NodeType::Avc
                    && handle.avc_check_subunit_type(i, AVC1394_SUBUNIT_TYPE_VCR)
                {
                    *port = j;
                    raw1394_close(handle);
                    return Ok(i);
                }
            }
        }

        raw1394_close(handle);
    }

    Ok(-1)
}

/// Opens the AV/C control channel on `port` (`AVCOpen`).
pub fn avc_open(bus: &dyn FirewireBus, port: i32) -> VlcResult<Box<dyn FirewireHandle>> {
    let mut handle = bus.new_handle()?;
    let _ports = handle.get_port_info(RAW1394_MAX_PORTS)?;
    handle.set_port(port)?;
    Ok(handle)
}

/// Updates raw1394 generation on IEEE-1394 bus reset (`AVCResetHandler`).
pub fn avc_reset_handler(handle: &mut dyn FirewireHandle, generation: u32) -> i32 {
    handle.update_generation(generation);
    0
}

/// Sends AV/C VCR play command unless already recording or playing forward (`AVCPlay`).
pub fn avc_play(handle: &mut dyn FirewireHandle, phy_id: i32) -> VlcResult<()> {
    if phy_id >= 0
        && !handle.avc_vcr_is_recording(phy_id)
        && handle.avc_vcr_is_playing(phy_id) != AVC1394_VCR_OPERAND_PLAY_FORWARD
    {
        handle.avc_vcr_play(phy_id)?;
    }
    Ok(())
}

/// Sends AV/C VCR pause command unless recording or already paused (`AVCPause`).
pub fn avc_pause(handle: &mut dyn FirewireHandle, phy_id: i32) -> VlcResult<()> {
    if phy_id >= 0
        && !handle.avc_vcr_is_recording(phy_id)
        && handle.avc_vcr_is_playing(phy_id) != AVC1394_VCR_OPERAND_PLAY_FORWARD_PAUSE
    {
        handle.avc_vcr_pause(phy_id)?;
    }
    Ok(())
}

/// Sends AV/C VCR stop command (`AVCStop`).
pub fn avc_stop(handle: &mut dyn FirewireHandle, phy_id: i32) -> VlcResult<()> {
    if phy_id >= 0 {
        handle.avc_vcr_stop(phy_id)?;
    }
    Ok(())
}

/// Stateful DV/FireWire stream access instance (`stream_t` + `access_sys_t`).
pub struct DvAccess {
    config: DvConfig,
    cards: usize,
    node: i32,
    port: i32,
    channel: i32,
    guid: u64,
    avc_handle: Arc<Mutex<Option<Box<dyn FirewireHandle>>>>,
    frames: Arc<Mutex<VecDeque<VlcFrame>>>,
    assembler: Arc<Mutex<DifFrameAssembler>>,
    stop_flag: Arc<AtomicBool>,
    event_thread: Option<JoinHandle<()>>,
}

impl DvAccess {
    /// Opens a DV FireWire access stream (`Open()` in `modules/access/dv.c`).
    pub fn open(config: DvConfig, bus: Arc<dyn FirewireBus>) -> VlcResult<Self> {
        let mut port = config.port;
        let node = discover_avc(bus.as_ref(), &mut port, config.guid)?;
        if node < 0 {
            return Err(VlcError::NotFound(
                "failed to open a Firewire (IEEE1394) connection".to_owned(),
            ));
        }

        let avc = avc_open(bus.as_ref(), port).map_err(|_| {
            VlcError::NotFound("no Digital Video Control device found".to_owned())
        })?;
        let avc_handle = Arc::new(Mutex::new(Some(avc)));

        let mut raw = bus
            .new_handle()
            .map_err(|_| VlcError::NotFound("no Digital Video device found".to_owned()))?;
        let port_info = raw.get_port_info(RAW1394_MAX_PORTS)?;
        let cards = port_info.len();
        raw.set_port(port)?;
        raw.iso_recv_init(
            ISOCHRONOUS_QUEUE_LENGTH,
            ISOCHRONOUS_MAX_PACKET_SIZE,
            config.channel,
            Raw1394DmaMode::PacketPerBuffer,
            -1,
        )?;
        raw.iso_recv_start(-1, -1, 0)?;

        let frames = Arc::new(Mutex::new(VecDeque::new()));
        let assembler = Arc::new(Mutex::new(DifFrameAssembler::new(Arc::clone(&frames))));
        let stop_flag = Arc::new(AtomicBool::new(false));

        let thread_avc = Arc::clone(&avc_handle);
        let thread_asm = Arc::clone(&assembler);
        let thread_stop = Arc::clone(&stop_flag);
        let poll_timeout_ms = config.poll_timeout_ms.max(1);

        let join_handle = thread::Builder::new()
            .name(DV_THREAD_NAME.to_owned())
            .spawn(move || {
                Self::raw1394_event_thread(
                    raw,
                    thread_avc,
                    thread_asm,
                    thread_stop,
                    node,
                    poll_timeout_ms,
                );
            })
            .map_err(|e| VlcError::Io(format!("failed to clone event thread: {e}")))?;

        Ok(Self {
            channel: config.channel,
            guid: config.guid,
            config,
            cards,
            node,
            port,
            avc_handle,
            frames,
            assembler,
            stop_flag,
            event_thread: Some(join_handle),
        })
    }

    fn raw1394_event_thread(
        mut raw: Box<dyn FirewireHandle>,
        avc_handle: Arc<Mutex<Option<Box<dyn FirewireHandle>>>>,
        assembler: Arc<Mutex<DifFrameAssembler>>,
        stop_flag: Arc<AtomicBool>,
        node: i32,
        poll_timeout_ms: i32,
    ) {
        if let Ok(mut guard) = avc_handle.lock()
            && let Some(avc) = guard.as_mut()
        {
            let _ = avc_play(avc.as_mut(), node);
        }

        while !stop_flag.load(Ordering::Acquire) {
            match raw.poll_ready(poll_timeout_ms) {
                Ok(true) => {
                    let _ = raw.loop_iterate(&mut |data, ch, tag, sy, cycle, dropped| {
                        if let Ok(mut asm) = assembler.lock() {
                            raw1394_handler(&mut asm, data, ch, tag, sy, cycle, dropped)
                        } else {
                            Raw1394IsoDisposition::Error
                        }
                    });
                }
                Ok(false) => {}
                Err(_) => break,
            }
        }

        raw.iso_shutdown();

        if let Ok(mut guard) = avc_handle.lock()
            && let Some(avc) = guard.as_mut()
        {
            let _ = avc_stop(avc.as_mut(), node);
        }
    }

    /// Returns the number of discovered IEEE-1394 host cards.
    pub fn cards(&self) -> usize {
        self.cards
    }

    /// Returns the selected AV/C node ID.
    pub fn node(&self) -> i32 {
        self.node
    }

    /// Returns the selected FireWire port index.
    pub fn port(&self) -> i32 {
        self.port
    }

    /// Returns the active isochronous channel.
    pub fn channel(&self) -> i32 {
        self.channel
    }

    /// Returns the configured device GUID.
    pub fn guid(&self) -> u64 {
        self.guid
    }

    /// Handles stream control queries (`Control()` in `modules/access/dv.c`).
    pub fn control(&self, query: StreamControl) -> VlcResult<StreamControlReply> {
        match query {
            StreamControl::CanPause => Ok(StreamControlReply::Bool(true)),
            StreamControl::CanSeek
            | StreamControl::CanFastSeek
            | StreamControl::CanControlPace => Ok(StreamControlReply::Bool(false)),
            StreamControl::GetPtsDelay => {
                Ok(StreamControlReply::PtsDelay(vlc_tick_from_ms(
                    self.config.live_caching_ms,
                )))
            }
            StreamControl::SetPauseState(_) => {
                if let Ok(mut guard) = self.avc_handle.lock()
                    && let Some(avc) = guard.as_mut()
                {
                    avc_pause(avc.as_mut(), self.node)?;
                }
                Ok(StreamControlReply::Ack)
            }
        }
    }

    /// Dequeues the next available assembled DV frame (`Block()` in `modules/access/dv.c`).
    pub fn block(&self, eof: &mut bool) -> Option<VlcFrame> {
        let _ = eof;
        self.frames.lock().ok().and_then(|mut q| q.pop_front())
    }

    /// Drains all currently queued DV frames (matching VLC `block_t` chain handoff).
    pub fn block_chain(&self, eof: &mut bool) -> Vec<VlcFrame> {
        let _ = eof;
        if let Ok(mut q) = self.frames.lock() {
            q.drain(..).collect()
        } else {
            Vec::new()
        }
    }

    /// Stops the event thread, releases queued buffers, and closes the AV/C channel (`Close()`).
    pub fn close(&mut self) {
        self.stop_flag.store(true, Ordering::Release);
        if let Some(handle) = self.event_thread.take() {
            let _ = handle.join();
        }
        if let Ok(mut asm) = self.assembler.lock() {
            asm.clear();
        }
        if let Ok(mut q) = self.frames.lock() {
            q.clear();
        }
        if let Ok(mut guard) = self.avc_handle.lock() {
            *guard = None;
        }
    }
}

impl Drop for DvAccess {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockState {
        playing_state: u32,
        recording: bool,
        play_calls: usize,
        pause_calls: usize,
        stop_calls: usize,
        iso_shutdown_calls: usize,
        generation: u32,
        packets: VecDeque<Vec<u8>>,
    }

    struct MockHandle {
        state: Arc<Mutex<MockState>>,
        ports: Vec<Raw1394PortInfo>,
        node_guid: u64,
        is_vcr: bool,
    }

    impl FirewireHandle for MockHandle {
        fn get_port_info(&self, max_ports: usize) -> VlcResult<Vec<Raw1394PortInfo>> {
            Ok(self.ports.iter().take(max_ports).cloned().collect())
        }

        fn set_port(&mut self, port: i32) -> VlcResult<()> {
            if port < 0 || (port as usize) >= self.ports.len() {
                Err(VlcError::InvalidArg(format!("invalid port {port}")))
            } else {
                Ok(())
            }
        }

        fn get_nodecount(&self) -> i32 {
            1
        }

        fn iso_recv_init(
            &mut self,
            _queue_len: usize,
            _max_packet_size: usize,
            _channel: i32,
            _dma_mode: Raw1394DmaMode,
            _irq_interval: i32,
        ) -> VlcResult<()> {
            Ok(())
        }

        fn iso_recv_start(&mut self, _start_on_cycle: i32, _tag_mask: i32, _sync: i32) -> VlcResult<()> {
            Ok(())
        }

        fn iso_shutdown(&mut self) {
            if let Ok(mut s) = self.state.lock() {
                s.iso_shutdown_calls += 1;
            }
        }

        fn poll_ready(&self, _timeout_ms: i32) -> VlcResult<bool> {
            let has_pkt = self
                .state
                .lock()
                .map(|s| !s.packets.is_empty())
                .unwrap_or(false);
            if !has_pkt {
                thread::yield_now();
            }
            Ok(has_pkt)
        }

        fn loop_iterate(&mut self, handler: IsoPacketCallback<'_>) -> VlcResult<()> {
            let pkt = self.state.lock().ok().and_then(|mut s| s.packets.pop_front());
            if let Some(data) = pkt {
                let _ = handler(&data, 63, 0, 0, 0, 0);
            }
            Ok(())
        }

        fn update_generation(&mut self, generation: u32) {
            if let Ok(mut s) = self.state.lock() {
                s.generation = generation;
            }
        }

        fn rom_get_guid(&self, _node: i32) -> VlcResult<u64> {
            Ok(self.node_guid)
        }

        fn rom_get_directory(&self, _node: i32) -> VlcResult<Rom1394Directory> {
            Ok(Rom1394Directory {
                node_type: if self.is_vcr {
                    Rom1394NodeType::Avc
                } else {
                    Rom1394NodeType::Unknown
                },
                ..Default::default()
            })
        }

        fn avc_check_subunit_type(&self, _node: i32, subunit_type: u32) -> bool {
            self.is_vcr && subunit_type == AVC1394_SUBUNIT_TYPE_VCR
        }

        fn avc_vcr_is_recording(&self, _phy_id: i32) -> bool {
            self.state.lock().map(|s| s.recording).unwrap_or(false)
        }

        fn avc_vcr_is_playing(&self, _phy_id: i32) -> u32 {
            self.state.lock().map(|s| s.playing_state).unwrap_or(0)
        }

        fn avc_vcr_play(&mut self, _phy_id: i32) -> VlcResult<()> {
            if let Ok(mut s) = self.state.lock() {
                s.play_calls += 1;
                s.playing_state = AVC1394_VCR_OPERAND_PLAY_FORWARD;
            }
            Ok(())
        }

        fn avc_vcr_pause(&mut self, _phy_id: i32) -> VlcResult<()> {
            if let Ok(mut s) = self.state.lock() {
                s.pause_calls += 1;
                s.playing_state = AVC1394_VCR_OPERAND_PLAY_FORWARD_PAUSE;
            }
            Ok(())
        }

        fn avc_vcr_stop(&mut self, _phy_id: i32) -> VlcResult<()> {
            if let Ok(mut s) = self.state.lock() {
                s.stop_calls += 1;
                s.playing_state = 0;
            }
            Ok(())
        }
    }

    struct MockBus {
        state: Arc<Mutex<MockState>>,
        node_guid: u64,
        is_vcr: bool,
    }

    impl FirewireBus for MockBus {
        fn new_handle(&self) -> VlcResult<Box<dyn FirewireHandle>> {
            Ok(Box::new(MockHandle {
                state: Arc::clone(&self.state),
                ports: vec![Raw1394PortInfo {
                    nodes: 1,
                    name: "ohci1394".to_owned(),
                }],
                node_guid: self.node_guid,
                is_vcr: self.is_vcr,
            }))
        }
    }

    fn make_iso_packet(section_type: u8, dif_sequence: u8, dif_block: u8, fill: u8) -> Vec<u8> {
        let mut pkt = vec![fill; DV_CIP_HEADER_SIZE + DV_DIF_WRITE_SIZE];
        pkt[DV_CIP_HEADER_SIZE] = section_type << 5;
        pkt[DV_CIP_HEADER_SIZE + 1] = dif_sequence << 4;
        pkt[DV_CIP_HEADER_SIZE + 2] = dif_block;
        pkt
    }

    #[test]
    fn dif_offset_and_frame_assembly() {
        assert_eq!(DifFrameAssembler::dif_packet_offset(0, 0, 0), Some(0));
        assert_eq!(DifFrameAssembler::dif_packet_offset(1, 0, 1), Some(2 * 80));
        assert_eq!(DifFrameAssembler::dif_packet_offset(2, 0, 2), Some(5 * 80));
        assert_eq!(DifFrameAssembler::dif_packet_offset(3, 1, 2), Some(150 * 80 + 38 * 80));
        assert_eq!(DifFrameAssembler::dif_packet_offset(4, 0, 15), Some(23 * 80));
        assert_eq!(DifFrameAssembler::dif_packet_offset(5, 0, 0), None);

        let queue = Arc::new(Mutex::new(VecDeque::new()));
        let mut asm = DifFrameAssembler::new(Arc::clone(&queue));

        // Short packet <= 16 bytes is ignored.
        assert_eq!(
            asm.process_iso_packet(&[0u8; 16]),
            Raw1394IsoDisposition::Continue
        );
        assert!(!asm.has_partial_frame());

        // Header at sequence 0 starts frame 1, audio writes into it, next header flushes frame 1.
        asm.process_iso_packet(&make_iso_packet(0, 0, 0, 0x11));
        assert!(asm.has_partial_frame());
        asm.process_iso_packet(&make_iso_packet(3, 0, 1, 0x22));
        asm.process_iso_packet(&make_iso_packet(0, 0, 0, 0x33));

        let q = queue.lock().unwrap();
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].data.len(), DV_FRAME_SIZE);
        assert_eq!(q[0].data[10], 0x11);
        assert_eq!(q[0].data[(6 + 16) * 80 + 10], 0x22);
    }

    #[test]
    fn avc_discovery_by_vcr_and_guid() {
        let state = Arc::new(Mutex::new(MockState::default()));
        let bus = MockBus {
            state,
            node_guid: 0x0011_2233_4455_6677,
            is_vcr: true,
        };

        let mut port = -1;
        assert_eq!(discover_avc(&bus, &mut port, 0).unwrap(), 0);
        assert_eq!(port, 0);

        let mut port_guid = 0;
        assert_eq!(
            discover_avc(&bus, &mut port_guid, 0x0011_2233_4455_6677).unwrap(),
            0
        );
        assert_eq!(
            discover_avc(&bus, &mut port_guid, 0xDEAD_BEEF).unwrap(),
            -1
        );
    }

    #[test]
    fn open_control_block_and_close_lifecycle() {
        let state = Arc::new(Mutex::new(MockState::default()));
        {
            let mut s = state.lock().unwrap();
            s.packets.push_back(make_iso_packet(0, 0, 0, 0xAA));
            s.packets.push_back(make_iso_packet(0, 0, 0, 0xBB));
        }

        let bus = Arc::new(MockBus {
            state: Arc::clone(&state),
            node_guid: 0x1234,
            is_vcr: true,
        });
        let cfg = DvConfig {
            live_caching_ms: 450,
            poll_timeout_ms: 1,
            ..Default::default()
        };

        let mut access = DvAccess::open(cfg, bus).unwrap();
        assert_eq!(access.cards(), 1);
        assert_eq!(access.node(), 0);
        assert_eq!(access.channel(), DV_DEFAULT_CHANNEL);

        assert_eq!(
            access.control(StreamControl::CanPause).unwrap(),
            StreamControlReply::Bool(true)
        );
        assert_eq!(
            access.control(StreamControl::CanSeek).unwrap(),
            StreamControlReply::Bool(false)
        );
        assert_eq!(
            access.control(StreamControl::GetPtsDelay).unwrap(),
            StreamControlReply::PtsDelay(vlc_tick_from_ms(450))
        );
        assert_eq!(
            access.control(StreamControl::SetPauseState(true)).unwrap(),
            StreamControlReply::Ack
        );

        let mut eof = false;
        let _ = access.block(&mut eof);
        access.close();

        let s = state.lock().unwrap();
        assert_eq!(s.play_calls, 1);
        assert_eq!(s.pause_calls, 1);
        assert_eq!(s.stop_calls, 1);
        assert_eq!(s.iso_shutdown_calls, 1);
    }

    #[test]
    fn bus_reset_and_no_adapter_errors() {
        let no_bus = NoFirewireBus;
        assert!(matches!(
            raw1394_get_num_ports(&no_bus),
            Err(VlcError::NotFound(_))
        ));

        let state = Arc::new(Mutex::new(MockState::default()));
        let bus = MockBus {
            state: Arc::clone(&state),
            node_guid: 0,
            is_vcr: false,
        };
        assert_eq!(raw1394_get_num_ports(&bus).unwrap(), 1);
        let mut handle = avc_open(&bus, 0).unwrap();
        assert_eq!(avc_reset_handler(handle.as_mut(), 42), 0);
        assert_eq!(state.lock().unwrap().generation, 42);
    }
}
