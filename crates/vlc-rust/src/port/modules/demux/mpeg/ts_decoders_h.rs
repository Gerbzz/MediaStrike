//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_decoders.h`
//! ("TS Demux custom tables decoders").
//!
//! Upstream provenance:
//! - Original file: `modules/demux/mpeg/ts_decoders.h` (and companion
//!   implementation contract in `modules/demux/mpeg/ts_decoders.c`)
//! - Copyright (C) 2016 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GPL-2.0-or-later as distributed in `videolan/vlc`.

use std::collections::{BTreeMap, HashMap};
use std::fmt;

use crate::prelude::*;

/// Size of the mandatory 3-byte MPEG-2 PSI section header.
pub const DVBPSI_PSI_HEADER_SIZE: usize = 3;

/// Size of the extended PSI header (table_id through last_section_number).
pub const DVBPSI_PSI_EXTENDED_HEADER_SIZE: usize = 8;

/// Trailing MPEG-2 PSI CRC-32 length in bytes.
pub const DVBPSI_PSI_CRC_SIZE: usize = 4;

/// Maximum raw section buffer size used by `ts_dvbpsi_AttachRawDecoder` (`4096`).
pub const DVBPSI_RAW_DECODER_MAX_SECTION_SIZE: usize = 4096;

/// Maximum 12-bit `section_length` permitted in an extended private PSI section.
pub const DVBPSI_PSI_MAX_SECTION_LENGTH: u16 = 4093;

/// Computes the standard MPEG-2 PSI CRC-32 (polynomial `0x04C1_1DB7`, init `0xFFFF_FFFF`).
pub fn mpeg2_psi_crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in data {
        crc ^= u32::from(byte) << 24;
        for _ in 0..8 {
            if (crc & 0x8000_0000) != 0 {
                crc = (crc << 1) ^ 0x04C1_1DB7;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

/// Decoded MPEG-TS PSI section (`dvbpsi_psi_section_t`).
///
/// Sections of a multi-section table are chained via [`Self::next`] in
/// ascending [`Self::number`] order (`0..=last_number`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DvbpsiPsiSection {
    /// Table identifier (`i_table_id`).
    pub table_id: u8,
    /// Section syntax indicator (`b_syntax_indicator`).
    pub syntax_indicator: bool,
    /// Private indicator bit (`b_private_indicator`).
    pub private_indicator: bool,
    /// 12-bit `section_length` field (`i_length`).
    pub length: u16,
    /// 16-bit table_id_extension (`i_extension`), valid when `syntax_indicator` is true.
    pub extension: u16,
    /// 5-bit version_number (`i_version`).
    pub version: u8,
    /// `current_next_indicator` (`b_current_next`).
    pub current_next: bool,
    /// Current `section_number` (`i_number`).
    pub number: u8,
    /// Final `last_section_number` (`i_last_number`).
    pub last_number: u8,
    /// Complete raw section bytes (`p_data`..`p_end`).
    pub data: Vec<u8>,
    /// Start offset of the section payload within [`Self::data`].
    pub payload_start: usize,
    /// Exclusive end offset of the section payload within [`Self::data`].
    pub payload_end: usize,
    /// Next section in the completed table (`p_next`).
    pub next: Option<Box<DvbpsiPsiSection>>,
}

impl DvbpsiPsiSection {
    /// Parses a single MPEG-TS PSI section from raw bytes according to ISO/IEC 13818-1.
    pub fn from_raw_bytes(bytes: &[u8]) -> VlcResult<Self> {
        if bytes.len() < DVBPSI_PSI_HEADER_SIZE {
            return Err(VlcError::InvalidArg(
                "PSI section requires at least 3 header bytes".into(),
            ));
        }

        let table_id = bytes[0];
        let syntax_indicator = (bytes[1] & 0x80) != 0;
        let private_indicator = (bytes[1] & 0x40) != 0;
        let length = u16::from_be_bytes([bytes[1] & 0x0F, bytes[2]]);

        if length > DVBPSI_PSI_MAX_SECTION_LENGTH {
            return Err(VlcError::InvalidArg(format!(
                "PSI section_length {length} exceeds maximum {DVBPSI_PSI_MAX_SECTION_LENGTH}"
            )));
        }

        let total_len = DVBPSI_PSI_HEADER_SIZE + usize::from(length);
        if total_len > bytes.len() {
            return Err(VlcError::InvalidArg(format!(
                "truncated PSI section: header declares {total_len} bytes, got {}",
                bytes.len()
            )));
        }

        if syntax_indicator {
            let min_extended_len =
                (DVBPSI_PSI_EXTENDED_HEADER_SIZE - DVBPSI_PSI_HEADER_SIZE) + DVBPSI_PSI_CRC_SIZE;
            if usize::from(length) < min_extended_len {
                return Err(VlcError::InvalidArg(format!(
                    "extended PSI section_length {length} is smaller than minimum {min_extended_len}"
                )));
            }

            let extension = u16::from_be_bytes([bytes[3], bytes[4]]);
            let version = (bytes[5] >> 1) & 0x1F;
            let current_next = (bytes[5] & 0x01) != 0;
            let number = bytes[6];
            let last_number = bytes[7];
            let payload_start = DVBPSI_PSI_EXTENDED_HEADER_SIZE;
            let payload_end = total_len - DVBPSI_PSI_CRC_SIZE;

            Ok(Self {
                table_id,
                syntax_indicator,
                private_indicator,
                length,
                extension,
                version,
                current_next,
                number,
                last_number,
                data: bytes[..total_len].to_vec(),
                payload_start,
                payload_end,
                next: None,
            })
        } else {
            Ok(Self {
                table_id,
                syntax_indicator,
                private_indicator,
                length,
                extension: 0,
                version: 0,
                current_next: true,
                number: 0,
                last_number: 0,
                data: bytes[..total_len].to_vec(),
                payload_start: DVBPSI_PSI_HEADER_SIZE,
                payload_end: total_len,
                next: None,
            })
        }
    }

    /// Constructs a short PSI section (`syntax_indicator == false`) with the given payload.
    pub fn new_short(table_id: u8, private_indicator: bool, payload: &[u8]) -> VlcResult<Self> {
        if payload.len() > usize::from(DVBPSI_PSI_MAX_SECTION_LENGTH) {
            return Err(VlcError::InvalidArg(
                "short PSI payload exceeds maximum section length".into(),
            ));
        }

        let length = payload.len() as u16;
        let len_bytes = length.to_be_bytes();
        let flags = if private_indicator { 0x70 } else { 0x30 };

        let mut data = Vec::with_capacity(DVBPSI_PSI_HEADER_SIZE + payload.len());
        data.push(table_id);
        data.push(flags | (len_bytes[0] & 0x0F));
        data.push(len_bytes[1]);
        data.extend_from_slice(payload);

        Self::from_raw_bytes(&data)
    }

    /// Constructs an extended PSI section (`syntax_indicator == true`) with computed CRC-32.
    pub fn new_extended(
        table_id: u8,
        extension: u16,
        version: u8,
        current_next: bool,
        number: u8,
        last_number: u8,
        payload: &[u8],
    ) -> VlcResult<Self> {
        let fixed_after_header =
            (DVBPSI_PSI_EXTENDED_HEADER_SIZE - DVBPSI_PSI_HEADER_SIZE) + DVBPSI_PSI_CRC_SIZE;
        let section_len = fixed_after_header.saturating_add(payload.len());
        if section_len > usize::from(DVBPSI_PSI_MAX_SECTION_LENGTH) {
            return Err(VlcError::InvalidArg(
                "extended PSI payload exceeds maximum section length".into(),
            ));
        }

        let length = section_len as u16;
        let len_bytes = length.to_be_bytes();
        let ext_bytes = extension.to_be_bytes();
        let ver_byte = 0xC0 | ((version & 0x1F) << 1) | u8::from(current_next);

        let mut data = Vec::with_capacity(DVBPSI_PSI_HEADER_SIZE + section_len);
        data.push(table_id);
        data.push(0xB0 | (len_bytes[0] & 0x0F));
        data.push(len_bytes[1]);
        data.extend_from_slice(&ext_bytes);
        data.push(ver_byte);
        data.push(number);
        data.push(last_number);
        data.extend_from_slice(payload);

        let crc = mpeg2_psi_crc32(&data);
        data.extend_from_slice(&crc.to_be_bytes());

        Self::from_raw_bytes(&data)
    }

    /// Returns the section payload slice (`p_payload_start..p_payload_end`).
    pub fn payload(&self) -> &[u8] {
        self.data
            .get(self.payload_start..self.payload_end)
            .unwrap_or(&[])
    }

    /// Iterates over this section and all linked subsequent sections in order.
    pub fn iter(&self) -> DvbpsiPsiSectionIter<'_> {
        DvbpsiPsiSectionIter {
            current: Some(self),
        }
    }

    /// Counts the total number of sections in this section chain.
    pub fn chain_len(&self) -> usize {
        self.iter().count()
    }
}

/// Iterator over a linked [`DvbpsiPsiSection`] chain (`p_next`).
#[derive(Debug, Clone)]
pub struct DvbpsiPsiSectionIter<'a> {
    current: Option<&'a DvbpsiPsiSection>,
}

impl<'a> Iterator for DvbpsiPsiSectionIter<'a> {
    type Item = &'a DvbpsiPsiSection;

    fn next(&mut self) -> Option<Self::Item> {
        let node = self.current?;
        self.current = node.next.as_deref();
        Some(node)
    }
}

/// Function pointer callback signature mirroring `ts_dvbpsi_rawsections_callback_t`:
/// `void (*)(dvbpsi_t *p_dvbpsi, const dvbpsi_psi_section_t *p_section, void *p_cb_data)`.
pub type TsDvbpsiRawSectionsCallback<T> =
    fn(dvbpsi: &mut DvbpsiHandle, section: &DvbpsiPsiSection, cb_data: &mut T);

/// Object-safe receiver invoked when a complete raw PSI section table is gathered.
pub trait RawSectionsCallback: Send {
    fn on_sections(&mut self, dvbpsi: &mut DvbpsiHandle, section: &DvbpsiPsiSection);
}

struct TypedRawSectionsCallback<T> {
    func: TsDvbpsiRawSectionsCallback<T>,
    cb_data: T,
}

impl<T: Send> RawSectionsCallback for TypedRawSectionsCallback<T> {
    fn on_sections(&mut self, dvbpsi: &mut DvbpsiHandle, section: &DvbpsiPsiSection) {
        (self.func)(dvbpsi, section, &mut self.cb_data);
    }
}

struct ClosureRawSectionsCallback<F>(F);

impl<F> RawSectionsCallback for ClosureRawSectionsCallback<F>
where
    F: FnMut(&mut DvbpsiHandle, &DvbpsiPsiSection) + Send,
{
    fn on_sections(&mut self, dvbpsi: &mut DvbpsiHandle, section: &DvbpsiPsiSection) {
        (self.0)(dvbpsi, section);
    }
}

/// Internal raw PSI table decoder state (`ts_dvbpsi_rawtable_decoder_t`).
struct RawTableDecoder {
    max_section_size: usize,
    current_valid: bool,
    discontinuity: bool,
    last_section_number: Option<u8>,
    sections: BTreeMap<u8, DvbpsiPsiSection>,
    callback: Option<Box<dyn RawSectionsCallback>>,
}

impl fmt::Debug for RawTableDecoder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RawTableDecoder")
            .field("max_section_size", &self.max_section_size)
            .field("current_valid", &self.current_valid)
            .field("discontinuity", &self.discontinuity)
            .field("last_section_number", &self.last_section_number)
            .field("pending_sections", &self.sections.len())
            .field("has_callback", &self.callback.is_some())
            .finish()
    }
}

impl RawTableDecoder {
    fn new(max_section_size: usize, callback: Box<dyn RawSectionsCallback>) -> Self {
        Self {
            max_section_size,
            current_valid: false,
            discontinuity: false,
            last_section_number: None,
            sections: BTreeMap::new(),
            callback: Some(callback),
        }
    }

    fn reset(&mut self, force: bool) {
        self.sections.clear();
        if force {
            self.last_section_number = None;
            self.current_valid = false;
        }
    }

    fn gather_section(
        &mut self,
        demux_discontinuity: bool,
        mut section: DvbpsiPsiSection,
    ) -> Option<DvbpsiPsiSection> {
        if section.data.len() > self.max_section_size && self.max_section_size > 0 {
            return None;
        }

        if demux_discontinuity || self.discontinuity {
            self.reset(true);
            self.discontinuity = false;
        } else if self.last_section_number != Some(section.last_number) {
            self.reset(true);
        }

        if section.number > section.last_number {
            return None;
        }

        section.next = None;
        self.last_section_number = Some(section.last_number);
        self.sections.insert(section.number, section);

        if self.is_completed() {
            self.current_valid = true;
            let chain = self.take_completed_chain();
            self.reset(false);
            chain
        } else {
            None
        }
    }

    fn is_completed(&self) -> bool {
        let Some(last) = self.last_section_number else {
            return false;
        };
        let expected = usize::from(last) + 1;
        self.sections.len() == expected && (0..=last).all(|idx| self.sections.contains_key(&idx))
    }

    fn take_completed_chain(&mut self) -> Option<DvbpsiPsiSection> {
        let last = self.last_section_number?;
        let mut head: Option<Box<DvbpsiPsiSection>> = None;
        for idx in (0..=last).rev() {
            let mut sec = self.sections.remove(&idx)?;
            sec.next = head;
            head = Some(Box::new(sec));
        }
        head.map(|boxed| *boxed)
    }
}

#[derive(Debug, Default)]
struct DvbpsiDemuxState {
    discontinuity: bool,
    subdecoders: HashMap<(u8, u16), RawTableDecoder>,
}

#[derive(Debug, Default)]
enum DvbpsiDecoderState {
    #[default]
    Unattached,
    DirectRaw(RawTableDecoder),
    Demux(DvbpsiDemuxState),
}

/// Safe Rust representation of a `dvbpsi_t` handle supporting both direct raw
/// table decoders and demultiplexed subtable decoders.
#[derive(Debug, Default)]
pub struct DvbpsiHandle {
    state: DvbpsiDecoderState,
}

impl DvbpsiHandle {
    /// Creates a new unattached `dvbpsi_t` handle.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a new `dvbpsi_t` handle initialized in demux mode (`dvbpsi_AttachDemux`),
    /// ready to accept subtable decoders via [`ts_dvbpsi_attach_raw_sub_decoder`].
    pub fn new_demux() -> Self {
        Self {
            state: DvbpsiDecoderState::Demux(DvbpsiDemuxState::default()),
        }
    }

    /// Initializes demux mode on an unattached handle.
    ///
    /// Returns `false` if a direct raw decoder is already attached.
    pub fn init_demux(&mut self) -> bool {
        match self.state {
            DvbpsiDecoderState::Unattached => {
                self.state = DvbpsiDecoderState::Demux(DvbpsiDemuxState::default());
                true
            }
            DvbpsiDecoderState::Demux(_) => true,
            DvbpsiDecoderState::DirectRaw(_) => false,
        }
    }

    /// Returns `true` if the handle is currently in demux mode.
    pub fn is_demux(&self) -> bool {
        matches!(self.state, DvbpsiDecoderState::Demux(_))
    }

    /// Returns `true` if any decoder or demux is currently attached (`dvbpsi_decoder_present`).
    pub fn has_decoder(&self) -> bool {
        !matches!(self.state, DvbpsiDecoderState::Unattached)
    }

    /// Returns `true` if a raw subtable decoder is attached for `(table_id, extension)`.
    pub fn has_subdecoder(&self, table_id: u8, extension: u16) -> bool {
        match &self.state {
            DvbpsiDecoderState::Demux(demux) => {
                demux.subdecoders.contains_key(&(table_id, extension))
            }
            _ => false,
        }
    }

    /// Returns the number of currently attached subtable decoders.
    pub fn subdecoder_count(&self) -> usize {
        match &self.state {
            DvbpsiDecoderState::Demux(demux) => demux.subdecoders.len(),
            _ => 0,
        }
    }

    /// Marks a transport stream discontinuity so incomplete PSI sections are reset
    /// on the next received section.
    pub fn signal_discontinuity(&mut self) {
        match &mut self.state {
            DvbpsiDecoderState::Unattached => {}
            DvbpsiDecoderState::DirectRaw(dec) => {
                dec.discontinuity = true;
            }
            DvbpsiDecoderState::Demux(demux) => {
                demux.discontinuity = true;
                for subdec in demux.subdecoders.values_mut() {
                    subdec.discontinuity = true;
                }
            }
        }
    }

    /// Attaches a closure-based raw subtable decoder for `(table_id, extension)`.
    pub fn attach_raw_sub_decoder_fn<F>(
        &mut self,
        table_id: u8,
        extension: u16,
        callback: F,
    ) -> bool
    where
        F: FnMut(&mut DvbpsiHandle, &DvbpsiPsiSection) + Send + 'static,
    {
        self.attach_raw_sub_decoder_boxed(
            table_id,
            extension,
            Box::new(ClosureRawSectionsCallback(callback)),
        )
    }

    /// Attaches a closure-based direct raw table decoder.
    pub fn attach_raw_decoder_fn<F>(&mut self, callback: F) -> bool
    where
        F: FnMut(&mut DvbpsiHandle, &DvbpsiPsiSection) + Send + 'static,
    {
        self.attach_raw_decoder_boxed(Box::new(ClosureRawSectionsCallback(callback)))
    }

    fn attach_raw_sub_decoder_boxed(
        &mut self,
        table_id: u8,
        extension: u16,
        callback: Box<dyn RawSectionsCallback>,
    ) -> bool {
        if matches!(self.state, DvbpsiDecoderState::Unattached) {
            self.state = DvbpsiDecoderState::Demux(DvbpsiDemuxState::default());
        }

        let DvbpsiDecoderState::Demux(demux) = &mut self.state else {
            return false;
        };

        let key = (table_id, extension);
        if demux.subdecoders.contains_key(&key) {
            return false;
        }

        demux.subdecoders.insert(
            key,
            RawTableDecoder::new(DVBPSI_RAW_DECODER_MAX_SECTION_SIZE, callback),
        );
        true
    }

    fn attach_raw_decoder_boxed(&mut self, callback: Box<dyn RawSectionsCallback>) -> bool {
        if !matches!(self.state, DvbpsiDecoderState::Unattached) {
            return false;
        }

        self.state = DvbpsiDecoderState::DirectRaw(RawTableDecoder::new(
            DVBPSI_RAW_DECODER_MAX_SECTION_SIZE,
            callback,
        ));
        true
    }

    /// Feeds a parsed PSI section into the attached raw decoder or matching subdecoder.
    ///
    /// Returns `true` if a complete table was assembled and dispatched to a callback.
    pub fn push_section(&mut self, section: DvbpsiPsiSection) -> bool {
        match &mut self.state {
            DvbpsiDecoderState::Unattached => false,
            DvbpsiDecoderState::DirectRaw(dec) => {
                let Some(chain) = dec.gather_section(false, section) else {
                    return false;
                };
                let Some(mut cb) = dec.callback.take() else {
                    return false;
                };
                cb.on_sections(self, &chain);
                if let DvbpsiDecoderState::DirectRaw(dec) = &mut self.state {
                    if dec.callback.is_none() {
                        dec.callback = Some(cb);
                    }
                }
                true
            }
            DvbpsiDecoderState::Demux(demux) => {
                let key = (section.table_id, section.extension);
                let demux_disc = demux.discontinuity;
                let Some(subdec) = demux.subdecoders.get_mut(&key) else {
                    return false;
                };
                let chain = subdec.gather_section(demux_disc, section);
                if demux_disc {
                    demux.discontinuity = false;
                }
                let Some(chain) = chain else {
                    return false;
                };
                let Some(mut cb) = subdec.callback.take() else {
                    return false;
                };
                cb.on_sections(self, &chain);
                if let DvbpsiDecoderState::Demux(demux) = &mut self.state {
                    if let Some(subdec) = demux.subdecoders.get_mut(&key) {
                        if subdec.callback.is_none() {
                            subdec.callback = Some(cb);
                        }
                    }
                }
                true
            }
        }
    }

    /// Parses raw PSI section bytes and feeds them into [`Self::push_section`].
    pub fn push_raw_bytes(&mut self, bytes: &[u8]) -> VlcResult<bool> {
        let section = DvbpsiPsiSection::from_raw_bytes(bytes)?;
        Ok(self.push_section(section))
    }
}

/// Attaches a raw subtable decoder for `(table_id, extension)` to a demux handle.
///
/// Mirrors `ts_dvbpsi_AttachRawSubDecoder(p_dvbpsi, i_table_id, i_extension, pf_callback, p_cb_data)`.
/// Returns `false` if a direct raw decoder is attached or if a subdecoder for
/// `(table_id, extension)` is already registered.
pub fn ts_dvbpsi_attach_raw_sub_decoder<T: Send + 'static>(
    dvbpsi: &mut DvbpsiHandle,
    table_id: u8,
    extension: u16,
    pf_callback: TsDvbpsiRawSectionsCallback<T>,
    cb_data: T,
) -> bool {
    dvbpsi.attach_raw_sub_decoder_boxed(
        table_id,
        extension,
        Box::new(TypedRawSectionsCallback {
            func: pf_callback,
            cb_data,
        }),
    )
}

/// Detaches the raw subtable decoder for `(table_id, extension)` if present.
///
/// Mirrors `ts_dvbpsi_DetachRawSubDecoder(p_dvbpsi, i_table_id, i_extension)`.
pub fn ts_dvbpsi_detach_raw_sub_decoder(
    dvbpsi: &mut DvbpsiHandle,
    table_id: u8,
    extension: u16,
) {
    if let DvbpsiDecoderState::Demux(demux) = &mut dvbpsi.state {
        demux.subdecoders.remove(&(table_id, extension));
    }
}

/// Attaches a direct raw table decoder to `dvbpsi`.
///
/// Mirrors `ts_dvbpsi_AttachRawDecoder(p_dvbpsi, pf_callback, p_cb_data)`.
/// Returns `false` if any decoder or demux is already attached to `dvbpsi`.
pub fn ts_dvbpsi_attach_raw_decoder<T: Send + 'static>(
    dvbpsi: &mut DvbpsiHandle,
    pf_callback: TsDvbpsiRawSectionsCallback<T>,
    cb_data: T,
) -> bool {
    dvbpsi.attach_raw_decoder_boxed(Box::new(TypedRawSectionsCallback {
        func: pf_callback,
        cb_data,
    }))
}

/// Detaches the direct raw table decoder from `dvbpsi`.
///
/// Mirrors `ts_dvbpsi_DetachRawDecoder(p_dvbpsi)`.
pub fn ts_dvbpsi_detach_raw_decoder(dvbpsi: &mut DvbpsiHandle) {
    if matches!(dvbpsi.state, DvbpsiDecoderState::DirectRaw(_)) {
        dvbpsi.state = DvbpsiDecoderState::Unattached;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    type RecordedTables = Arc<Mutex<Vec<(u8, u16, Vec<Vec<u8>>)>>>;

    fn record_callback(
        _dvbpsi: &mut DvbpsiHandle,
        section: &DvbpsiPsiSection,
        cb_data: &mut RecordedTables,
    ) {
        let payloads = section.iter().map(|s| s.payload().to_vec()).collect();
        cb_data
            .lock()
            .expect("mutex poisoned")
            .push((section.table_id, section.extension, payloads));
    }

    #[test]
    fn attach_and_detach_raw_decoder_lifecycle() {
        let mut handle = DvbpsiHandle::new();
        let recorded: RecordedTables = Arc::new(Mutex::new(Vec::new()));

        assert!(!handle.has_decoder());
        assert!(ts_dvbpsi_attach_raw_decoder(
            &mut handle,
            record_callback,
            Arc::clone(&recorded),
        ));
        assert!(handle.has_decoder());

        // Second attach must fail while a decoder is already present.
        assert!(!ts_dvbpsi_attach_raw_decoder(
            &mut handle,
            record_callback,
            Arc::clone(&recorded),
        ));
        assert!(!ts_dvbpsi_attach_raw_sub_decoder(
            &mut handle,
            0x42,
            0x0001,
            record_callback,
            Arc::clone(&recorded),
        ));

        // Feed out-of-order sections 1/1 then 0/1; callback fires on completion in 0..=1 order.
        let sec1 = DvbpsiPsiSection::new_extended(0x4E, 0x1234, 3, true, 1, 1, b"part1").unwrap();
        let sec0 = DvbpsiPsiSection::new_extended(0x4E, 0x1234, 3, true, 0, 1, b"part0").unwrap();
        assert!(!handle.push_section(sec1));
        assert!(handle.push_section(sec0));

        {
            let guard = recorded.lock().unwrap();
            assert_eq!(guard.len(), 1);
            assert_eq!(guard[0].0, 0x4E);
            assert_eq!(guard[0].1, 0x1234);
            assert_eq!(guard[0].2, vec![b"part0".to_vec(), b"part1".to_vec()]);
        }

        ts_dvbpsi_detach_raw_decoder(&mut handle);
        assert!(!handle.has_decoder());
        assert!(ts_dvbpsi_attach_raw_decoder(
            &mut handle,
            record_callback,
            Arc::clone(&recorded),
        ));
    }

    #[test]
    fn sub_decoder_routing_duplicates_and_detach() {
        let mut handle = DvbpsiHandle::new_demux();
        let recorded: RecordedTables = Arc::new(Mutex::new(Vec::new()));

        assert!(ts_dvbpsi_attach_raw_sub_decoder(
            &mut handle,
            0x42,
            0x0001,
            record_callback,
            Arc::clone(&recorded),
        ));
        assert!(ts_dvbpsi_attach_raw_sub_decoder(
            &mut handle,
            0x42,
            0x0002,
            record_callback,
            Arc::clone(&recorded),
        ));
        // Duplicate (table_id, extension) must fail.
        assert!(!ts_dvbpsi_attach_raw_sub_decoder(
            &mut handle,
            0x42,
            0x0001,
            record_callback,
            Arc::clone(&recorded),
        ));
        // Direct raw decoder cannot attach onto an active demux handle.
        assert!(!ts_dvbpsi_attach_raw_decoder(
            &mut handle,
            record_callback,
            Arc::clone(&recorded),
        ));
        assert_eq!(handle.subdecoder_count(), 2);

        // Unregistered extension is ignored; registered extension dispatches.
        let ignored =
            DvbpsiPsiSection::new_extended(0x42, 0x9999, 0, true, 0, 0, b"skip").unwrap();
        let matched =
            DvbpsiPsiSection::new_extended(0x42, 0x0002, 1, true, 0, 0, b"sdt2").unwrap();
        assert!(!handle.push_section(ignored));
        assert!(handle.push_section(matched));

        ts_dvbpsi_detach_raw_sub_decoder(&mut handle, 0x42, 0x0002);
        assert!(!handle.has_subdecoder(0x42, 0x0002));
        assert!(handle.has_subdecoder(0x42, 0x0001));
        assert_eq!(handle.subdecoder_count(), 1);

        let guard = recorded.lock().unwrap();
        assert_eq!(guard.len(), 1);
        assert_eq!(guard[0].1, 0x0002);
        assert_eq!(guard[0].2, vec![b"sdt2".to_vec()]);
    }

    #[test]
    fn discontinuity_and_last_number_change_reset_partial_table() {
        let mut handle = DvbpsiHandle::new();
        let hits = Arc::new(Mutex::new(Vec::<Vec<u8>>::new()));
        let hits_cb = Arc::clone(&hits);

        assert!(handle.attach_raw_decoder_fn(move |_dvbpsi, sec| {
            let mut combined = Vec::new();
            for s in sec.iter() {
                combined.extend_from_slice(s.payload());
            }
            hits_cb.lock().unwrap().push(combined);
        }));

        // Start a 2-section table, then signal discontinuity before section 1 arrives.
        let stale0 = DvbpsiPsiSection::new_extended(0x70, 0x0001, 0, true, 0, 1, b"old").unwrap();
        assert!(!handle.push_section(stale0));
        handle.signal_discontinuity();

        // A new 1-section table (0/0) completes cleanly without stale data, and
        // changing last_number mid-table also resets partial state.
        let partial0 =
            DvbpsiPsiSection::new_extended(0x70, 0x0001, 1, true, 0, 2, b"drop").unwrap();
        assert!(!handle.push_section(partial0));
        let fresh0 =
            DvbpsiPsiSection::new_extended(0x70, 0x0001, 2, true, 0, 0, b"fresh").unwrap();
        assert!(handle.push_section(fresh0));

        assert_eq!(*hits.lock().unwrap(), vec![b"fresh".to_vec()]);
    }

    #[test]
    fn psi_section_parsing_short_extended_and_bounds() {
        let short = DvbpsiPsiSection::new_short(0x70, false, b"\x24\x01\x02").unwrap();
        assert!(!short.syntax_indicator);
        assert_eq!(short.table_id, 0x70);
        assert_eq!(short.payload(), b"\x24\x01\x02");
        assert_eq!(short.chain_len(), 1);

        let ext = DvbpsiPsiSection::new_extended(0x02, 0x0010, 5, true, 0, 0, b"pmt").unwrap();
        let reparsed = DvbpsiPsiSection::from_raw_bytes(&ext.data).unwrap();
        assert!(reparsed.syntax_indicator);
        assert_eq!(reparsed.extension, 0x0010);
        assert_eq!(reparsed.version, 5);
        assert!(reparsed.current_next);
        assert_eq!(reparsed.payload(), b"pmt");

        // Reject truncated headers and truncated section payloads.
        assert!(DvbpsiPsiSection::from_raw_bytes(&[0x00, 0xB0]).is_err());
        assert!(DvbpsiPsiSection::from_raw_bytes(&[0x00, 0xB0, 0x10, 0x00]).is_err());
    }
}
