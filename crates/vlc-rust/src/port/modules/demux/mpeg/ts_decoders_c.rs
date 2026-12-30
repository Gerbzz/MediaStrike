//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_decoders.c`
//! (and matching declarations from `modules/demux/mpeg/ts_decoders.h`).
//!
//! Upstream provenance:
//! - File: `modules/demux/mpeg/ts_decoders.c` ("TS Demux custom tables decoders")
//! - Copyright (C) 2016 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::BTreeMap;

use crate::prelude::*;

/// Default maximum PSI section size used by standalone raw table decoders
/// (`dvbpsi_decoder_new(NULL, 4096, true, ...)` in `ts_dvbpsi_AttachRawDecoder`).
pub const DVBPSI_RAW_DECODER_SECTION_MAX_SIZE: usize = 4096;

/// Section max size passed when creating a subtable raw decoder
/// (`dvbpsi_decoder_new(NULL, 0, true, ...)` in `ts_dvbpsi_AttachRawSubDecoder`).
pub const DVBPSI_RAW_SUBDECODER_SECTION_MAX_SIZE: usize = 0;

/// Minimum byte length of an MPEG-2 PSI section header (table_id + flags/length).
const PSI_HEADER_MIN_LEN: usize = 3;

/// Extended MPEG-2 PSI header length when `syntax_indicator` is set.
const PSI_EXTENDED_HEADER_LEN: usize = 8;

/// Representation of a parsed or assembled PSI section (`dvbpsi_psi_section_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DvbpsiPsiSection {
    /// Table identifier (`i_table_id`).
    pub table_id: u8,
    /// Table ID extension (`i_extension`).
    pub extension: u16,
    /// Table version number (`i_version`, 5 bits).
    pub version: u8,
    /// Current/next indicator (`b_current_next`).
    pub current_next: bool,
    /// Section number (`i_number`).
    pub number: u8,
    /// Last section number (`i_last_number`).
    pub last_number: u8,
    /// Section syntax indicator (`b_syntax_indicator`).
    pub syntax_indicator: bool,
    /// Private indicator (`b_private_indicator`).
    pub private_indicator: bool,
    /// Section length field (`i_length`, 12 bits).
    pub length: u16,
    /// Raw section bytes (`p_data` .. `p_payload_end`).
    pub data: Vec<u8>,
    /// Byte offset where payload begins inside `data`.
    pub payload_start: usize,
}

impl DvbpsiPsiSection {
    /// Creates a new PSI section with the given header fields and raw bytes.
    pub fn new(
        table_id: u8,
        extension: u16,
        version: u8,
        current_next: bool,
        number: u8,
        last_number: u8,
        data: Vec<u8>,
    ) -> Self {
        Self {
            table_id,
            extension,
            version: version & 0x1f,
            current_next,
            number,
            last_number,
            syntax_indicator: true,
            private_indicator: false,
            length: data.len().min(0x0fff) as u16,
            data,
            payload_start: 0,
        }
    }

    /// Parses an MPEG-2 PSI section header from raw section bytes.
    pub fn from_bytes(raw: &[u8]) -> VlcResult<Self> {
        if raw.len() < PSI_HEADER_MIN_LEN {
            return Err(VlcError::InvalidArg(
                "PSI section shorter than 3-byte header".to_string(),
            ));
        }

        let table_id = raw[0];
        let syntax_indicator = (raw[1] & 0x80) != 0;
        let private_indicator = (raw[1] & 0x40) != 0;
        let length = u16::from_be_bytes([raw[1] & 0x0f, raw[2]]);
        let total_len = PSI_HEADER_MIN_LEN + usize::from(length);

        if raw.len() < total_len {
            return Err(VlcError::InvalidArg(format!(
                "PSI section truncated: expected {total_len} bytes, got {}",
                raw.len()
            )));
        }

        if syntax_indicator {
            if usize::from(length) < (PSI_EXTENDED_HEADER_LEN - PSI_HEADER_MIN_LEN) {
                return Err(VlcError::InvalidArg(
                    "extended PSI section shorter than 8-byte syntax header".to_string(),
                ));
            }
            let extension = u16::from_be_bytes([raw[3], raw[4]]);
            let version = (raw[5] >> 1) & 0x1f;
            let current_next = (raw[5] & 0x01) != 0;
            let number = raw[6];
            let last_number = raw[7];
            Ok(Self {
                table_id,
                extension,
                version,
                current_next,
                number,
                last_number,
                syntax_indicator,
                private_indicator,
                length,
                data: raw[..total_len].to_vec(),
                payload_start: PSI_EXTENDED_HEADER_LEN,
            })
        } else {
            Ok(Self {
                table_id,
                extension: 0,
                version: 0,
                current_next: true,
                number: 0,
                last_number: 0,
                syntax_indicator,
                private_indicator,
                length,
                data: raw[..total_len].to_vec(),
                payload_start: PSI_HEADER_MIN_LEN,
            })
        }
    }

    /// Returns the payload slice following the parsed PSI header.
    pub fn payload(&self) -> &[u8] {
        if self.payload_start <= self.data.len() {
            &self.data[self.payload_start..]
        } else {
            &[]
        }
    }
}

/// Callback invoked when a complete set of raw PSI sections has been gathered
/// (`ts_dvbpsi_rawsections_callback_t`).
///
/// The closure captures any user callback context (`p_cb_data` in C) safely.
pub type TsDvbpsiRawSectionsCallback =
    Box<dyn FnMut(&DvbpsiHandle, &[DvbpsiPsiSection]) + Send>;

/// Common decoder state matching `DVBPSI_DECODER_COMMON` in `dvbpsi/dvbpsi.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DvbpsiDecoderCommon {
    /// Maximum section size (`i_section_max_size`).
    pub section_max_size: usize,
    /// Discontinuity flag (`b_discontinuity`).
    pub discontinuity: bool,
    /// Whether at least one complete table has been gathered (`b_current_valid`).
    pub current_valid: bool,
    /// Highest expected section number (`i_last_section_number`).
    pub last_section_number: u8,
    /// Ordered list of gathered PSI sections (`p_sections`).
    pub sections: Vec<DvbpsiPsiSection>,
}

impl DvbpsiDecoderCommon {
    /// Creates a new decoder common header (`dvbpsi_decoder_new`).
    pub fn new(section_max_size: usize, discontinuity: bool) -> Self {
        Self {
            section_max_size,
            discontinuity,
            current_valid: false,
            last_section_number: 0,
            sections: Vec::new(),
        }
    }

    /// Resets the decoder section buffer (`dvbpsi_decoder_reset`).
    ///
    /// When `force` is `true`, `current_valid` is cleared in addition to
    /// discarding buffered sections and resetting `last_section_number`.
    pub fn reset(&mut self, force: bool) {
        self.sections.clear();
        self.last_section_number = 0;
        if force {
            self.current_valid = false;
        }
    }

    /// Inserts or replaces a PSI section ordered by `section.number`
    /// (`dvbpsi_decoder_psi_section_add`).
    ///
    /// Returns `true` if an existing section with the same `number` was replaced,
    /// or `false` if the section was newly inserted.
    pub fn psi_section_add(&mut self, section: DvbpsiPsiSection) -> bool {
        match self
            .sections
            .binary_search_by_key(&section.number, |s| s.number)
        {
            Ok(idx) => {
                self.sections[idx] = section;
                true
            }
            Err(idx) => {
                self.sections.insert(idx, section);
                false
            }
        }
    }

    /// Returns `true` when every section from `0` through `last_section_number`
    /// is present (`dvbpsi_decoder_psi_sections_completed`).
    pub fn psi_sections_completed(&self) -> bool {
        let expected_count = usize::from(self.last_section_number) + 1;
        if self.sections.len() != expected_count {
            return false;
        }
        self.sections
            .iter()
            .enumerate()
            .all(|(idx, section)| usize::from(section.number) == idx)
    }
}

/// Raw table decoder (`ts_dvbpsi_rawtable_decoder_t`).
pub struct TsDvbpsiRawTableDecoder {
    /// Embedded `DVBPSI_DECODER_COMMON` state.
    pub common: DvbpsiDecoderCommon,
    /// Callback invoked with completed sections (`pf_callback` + `p_cb_data`).
    callback: Option<TsDvbpsiRawSectionsCallback>,
}

impl TsDvbpsiRawTableDecoder {
    /// Creates a new raw table decoder with the given `section_max_size`,
    /// initial `discontinuity` flag, and completion callback.
    pub fn new(
        section_max_size: usize,
        discontinuity: bool,
        callback: TsDvbpsiRawSectionsCallback,
    ) -> Self {
        Self {
            common: DvbpsiDecoderCommon::new(section_max_size, discontinuity),
            callback: Some(callback),
        }
    }
}

/// Subtable decoder entry (`dvbpsi_demux_subdec_t`) keyed by `(table_id, extension)`.
pub struct DvbpsiDemuxSubdec {
    /// Combined 32-bit subdecoder identifier (`(table_id << 16) | extension`).
    pub id: u32,
    /// PSI table ID (`i_table_id`).
    pub table_id: u8,
    /// PSI table ID extension (`i_extension`).
    pub extension: u16,
    /// Underlying raw table decoder.
    pub decoder: TsDvbpsiRawTableDecoder,
}

impl DvbpsiDemuxSubdec {
    /// Computes the packed subdecoder identifier used by libdvbpsi.
    pub const fn make_id(table_id: u8, extension: u16) -> u32 {
        ((table_id as u32) << 16) | (extension as u32)
    }
}

/// Demux dispatcher (`dvbpsi_demux_t`) managing attached subtable decoders.
pub struct DvbpsiDemux {
    /// Common demux decoder state (`b_discontinuity`, etc.).
    pub common: DvbpsiDecoderCommon,
    /// Attached subtable decoders keyed by `(table_id, extension)`.
    pub subdecoders: BTreeMap<(u8, u16), DvbpsiDemuxSubdec>,
}

impl Default for DvbpsiDemux {
    fn default() -> Self {
        Self::new()
    }
}

impl DvbpsiDemux {
    /// Creates an empty PSI demux dispatcher (`dvbpsi_AttachDemux`).
    pub fn new() -> Self {
        Self {
            common: DvbpsiDecoderCommon::new(DVBPSI_RAW_DECODER_SECTION_MAX_SIZE, true),
            subdecoders: BTreeMap::new(),
        }
    }

    /// Looks up an attached subdecoder by `(table_id, extension)`
    /// (`dvbpsi_demuxGetSubDec`).
    pub fn get_subdec(&self, table_id: u8, extension: u16) -> Option<&DvbpsiDemuxSubdec> {
        self.subdecoders.get(&(table_id, extension))
    }

    /// Mutably looks up an attached subdecoder by `(table_id, extension)`.
    pub fn get_subdec_mut(
        &mut self,
        table_id: u8,
        extension: u16,
    ) -> Option<&mut DvbpsiDemuxSubdec> {
        self.subdecoders.get_mut(&(table_id, extension))
    }
}

/// Active decoder attached to a [`DvbpsiHandle`].
pub enum DvbpsiDecoderKind {
    /// Standalone raw table decoder (`ts_dvbpsi_AttachRawDecoder`).
    Raw(TsDvbpsiRawTableDecoder),
    /// Subtable demux dispatcher (`dvbpsi_demux_t`).
    Demux(DvbpsiDemux),
}

/// Top-level libdvbpsi handle (`dvbpsi_t`).
#[derive(Default)]
pub struct DvbpsiHandle {
    /// Attached decoder (`p_decoder`), if any.
    pub decoder: Option<DvbpsiDecoderKind>,
}

impl DvbpsiHandle {
    /// Creates a handle with no decoder attached.
    pub fn new() -> Self {
        Self { decoder: None }
    }

    /// Creates a handle pre-initialized with a [`DvbpsiDemux`] dispatcher
    /// so subtable decoders can be attached immediately.
    pub fn new_demux() -> Self {
        Self {
            decoder: Some(DvbpsiDecoderKind::Demux(DvbpsiDemux::new())),
        }
    }

    /// Returns `true` if a decoder is currently attached (`dvbpsi_decoder_present`).
    pub fn decoder_present(&self) -> bool {
        self.decoder.is_some()
    }

    /// Marks or clears `discontinuity` on the attached decoder, if any.
    pub fn set_discontinuity(&mut self, discontinuity: bool) {
        match &mut self.decoder {
            Some(DvbpsiDecoderKind::Raw(raw)) => raw.common.discontinuity = discontinuity,
            Some(DvbpsiDecoderKind::Demux(demux)) => demux.common.discontinuity = discontinuity,
            None => {}
        }
    }

    /// Feeds a PSI section into the attached raw decoder or matching subdecoder.
    pub fn gather_section(&mut self, section: DvbpsiPsiSection) -> VlcResult<()> {
        match &self.decoder {
            Some(DvbpsiDecoderKind::Raw(_)) => {
                ts_dvbpsi_raw_decoder_gather_sections(self, section);
                Ok(())
            }
            Some(DvbpsiDecoderKind::Demux(_)) => {
                let table_id = section.table_id;
                let extension = section.extension;
                ts_dvbpsi_raw_sub_decoder_gather_sections(self, table_id, extension, section);
                Ok(())
            }
            None => Err(VlcError::NoObj),
        }
    }
}

/// Core section-gathering state machine shared by both standalone raw decoders
/// and demux subdecoders (`ts_dvbpsi_RawSubDecoderGatherSections`).
fn gather_into_table_decoder(
    demux_discontinuity: &mut bool,
    tabledec: &mut TsDvbpsiRawTableDecoder,
    section: DvbpsiPsiSection,
) -> Option<(Vec<DvbpsiPsiSection>, TsDvbpsiRawSectionsCallback)> {
    if *demux_discontinuity {
        tabledec.common.reset(true);
        tabledec.common.discontinuity = false;
        *demux_discontinuity = false;
    } else if tabledec.common.last_section_number != section.last_number {
        tabledec.common.reset(true);
    }

    let last_number = section.last_number;
    let _ = tabledec.common.psi_section_add(section);
    tabledec.common.last_section_number = last_number;

    if tabledec.common.psi_sections_completed() {
        tabledec.common.current_valid = true;
        let completed = std::mem::take(&mut tabledec.common.sections);
        let cb = tabledec.callback.take()?;
        return Some((completed, cb));
    }

    None
}

/// Gathers a PSI section into a subtable raw decoder identified by `(table_id, extension)`
/// (`ts_dvbpsi_RawSubDecoderGatherSections`).
pub fn ts_dvbpsi_raw_sub_decoder_gather_sections(
    dvbpsi: &mut DvbpsiHandle,
    table_id: u8,
    extension: u16,
    section: DvbpsiPsiSection,
) {
    let invocation = match &mut dvbpsi.decoder {
        Some(DvbpsiDecoderKind::Demux(demux)) => {
            let demux_disc = &mut demux.common.discontinuity;
            match demux.subdecoders.get_mut(&(table_id, extension)) {
                Some(subdec) => {
                    gather_into_table_decoder(demux_disc, &mut subdec.decoder, section)
                }
                None => {
                    // Equivalent to `if (!p_tabledec) { dvbpsi_DeletePSISections(p_section); return; }`
                    drop(section);
                    None
                }
            }
        }
        _ => {
            drop(section);
            None
        }
    };

    if let Some((completed, mut cb)) = invocation {
        cb(dvbpsi, &completed);

        if let Some(DvbpsiDecoderKind::Demux(demux)) = &mut dvbpsi.decoder {
            if let Some(subdec) = demux.subdecoders.get_mut(&(table_id, extension)) {
                if subdec.decoder.callback.is_none() {
                    subdec.decoder.callback = Some(cb);
                }
                subdec.decoder.common.reset(false);
            }
        }
    }
}

/// Gathers a PSI section into a standalone raw table decoder
/// (`ts_dvbpsi_RawDecoderGatherSections`).
pub fn ts_dvbpsi_raw_decoder_gather_sections(
    dvbpsi: &mut DvbpsiHandle,
    section: DvbpsiPsiSection,
) {
    let invocation = match &mut dvbpsi.decoder {
        Some(DvbpsiDecoderKind::Raw(tabledec)) => {
            // In C, `p_demux` aliases `p_dvbpsi->p_decoder`, so `p_demux->b_discontinuity`
            // is the raw decoder's own `common.discontinuity` field.
            let mut disc = tabledec.common.discontinuity;
            let res = gather_into_table_decoder(&mut disc, tabledec, section);
            tabledec.common.discontinuity = disc;
            res
        }
        _ => {
            drop(section);
            None
        }
    };

    if let Some((completed, mut cb)) = invocation {
        cb(dvbpsi, &completed);

        if let Some(DvbpsiDecoderKind::Raw(tabledec)) = &mut dvbpsi.decoder {
            if tabledec.callback.is_none() {
                tabledec.callback = Some(cb);
            }
            tabledec.common.reset(false);
        }
    }
}

/// Detaches and removes a raw subtable decoder (`ts_dvbpsi_DetachRawSubDecoder`).
pub fn ts_dvbpsi_detach_raw_sub_decoder(
    dvbpsi: &mut DvbpsiHandle,
    table_id: u8,
    extension: u16,
) {
    if let Some(DvbpsiDecoderKind::Demux(demux)) = &mut dvbpsi.decoder {
        demux.subdecoders.remove(&(table_id, extension));
    }
}

/// Attaches a raw subtable decoder for `(table_id, extension)` to a demux handle
/// (`ts_dvbpsi_AttachRawSubDecoder`).
///
/// Returns `false` if `dvbpsi` is not a demux handle or if a subdecoder for
/// `(table_id, extension)` is already attached.
pub fn ts_dvbpsi_attach_raw_sub_decoder(
    dvbpsi: &mut DvbpsiHandle,
    table_id: u8,
    extension: u16,
    callback: TsDvbpsiRawSectionsCallback,
) -> bool {
    let Some(DvbpsiDecoderKind::Demux(demux)) = &mut dvbpsi.decoder else {
        return false;
    };

    if demux.subdecoders.contains_key(&(table_id, extension)) {
        return false;
    }

    let decoder = TsDvbpsiRawTableDecoder::new(
        DVBPSI_RAW_SUBDECODER_SECTION_MAX_SIZE,
        true,
        callback,
    );
    let subdec = DvbpsiDemuxSubdec {
        id: DvbpsiDemuxSubdec::make_id(table_id, extension),
        table_id,
        extension,
        decoder,
    };
    demux.subdecoders.insert((table_id, extension), subdec);
    true
}

/// Attaches a standalone raw table decoder (`ts_dvbpsi_AttachRawDecoder`).
///
/// Returns `false` if a decoder is already attached to `dvbpsi`.
pub fn ts_dvbpsi_attach_raw_decoder(
    dvbpsi: &mut DvbpsiHandle,
    callback: TsDvbpsiRawSectionsCallback,
) -> bool {
    if dvbpsi.decoder.is_some() {
        return false;
    }

    let decoder = TsDvbpsiRawTableDecoder::new(
        DVBPSI_RAW_DECODER_SECTION_MAX_SIZE,
        true,
        callback,
    );
    dvbpsi.decoder = Some(DvbpsiDecoderKind::Raw(decoder));
    true
}

/// Detaches and deletes any decoder attached to `dvbpsi` (`ts_dvbpsi_DetachRawDecoder`).
pub fn ts_dvbpsi_detach_raw_decoder(dvbpsi: &mut DvbpsiHandle) {
    if dvbpsi.decoder_present() {
        dvbpsi.decoder = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn test_attach_and_detach_raw_decoder() {
        let mut handle = DvbpsiHandle::new();
        assert!(!handle.decoder_present());

        let attached = ts_dvbpsi_attach_raw_decoder(&mut handle, Box::new(|_, _| {}));
        assert!(attached);
        assert!(handle.decoder_present());

        // Attaching a second decoder while one is present must fail.
        let second = ts_dvbpsi_attach_raw_decoder(&mut handle, Box::new(|_, _| {}));
        assert!(!second);

        ts_dvbpsi_detach_raw_decoder(&mut handle);
        assert!(!handle.decoder_present());

        // Re-attaching after detach must succeed.
        assert!(ts_dvbpsi_attach_raw_decoder(&mut handle, Box::new(|_, _| {})));
    }

    #[test]
    fn test_raw_decoder_multi_section_gather_and_completion() {
        let received: Arc<Mutex<Vec<Vec<(u8, Vec<u8>)>>>> = Arc::new(Mutex::new(Vec::new()));
        let received_cb = Arc::clone(&received);

        let mut handle = DvbpsiHandle::new();
        assert!(ts_dvbpsi_attach_raw_decoder(
            &mut handle,
            Box::new(move |dvbpsi, sections| {
                assert!(dvbpsi.decoder_present());
                let items = sections
                    .iter()
                    .map(|s| (s.number, s.data.clone()))
                    .collect();
                received_cb.lock().expect("lock").push(items);
            }),
        ));

        // Feed section 1 before section 0 (out-of-order assembly).
        let sec1 = DvbpsiPsiSection::new(0x02, 1, 0, true, 1, 1, vec![0xaa]);
        let sec0 = DvbpsiPsiSection::new(0x02, 1, 0, true, 0, 1, vec![0xbb]);

        handle.gather_section(sec1).expect("gather sec1");
        assert!(received.lock().expect("lock").is_empty());

        handle.gather_section(sec0).expect("gather sec0");
        let guard = received.lock().expect("lock");
        assert_eq!(guard.len(), 1);
        assert_eq!(guard[0], vec![(0, vec![0xbb]), (1, vec![0xaa])]);
        drop(guard);

        // Sections are cleared after completion while `current_valid` stays true.
        match &handle.decoder {
            Some(DvbpsiDecoderKind::Raw(raw)) => {
                assert!(raw.common.current_valid);
                assert!(raw.common.sections.is_empty());
                assert!(!raw.common.discontinuity);
            }
            _ => panic!("expected raw decoder"),
        }
    }

    #[test]
    fn test_raw_subdecoder_attach_detach_and_discontinuity() {
        let received: Arc<Mutex<Vec<Vec<u8>>>> = Arc::new(Mutex::new(Vec::new()));
        let received_cb = Arc::clone(&received);

        let mut handle = DvbpsiHandle::new_demux();
        assert!(ts_dvbpsi_attach_raw_sub_decoder(
            &mut handle,
            0x42,
            0x0001,
            Box::new(move |_, sections| {
                let nums = sections.iter().map(|s| s.number).collect();
                received_cb.lock().expect("lock").push(nums);
            }),
        ));

        // Duplicate (table_id, extension) attach must be rejected.
        assert!(!ts_dvbpsi_attach_raw_sub_decoder(
            &mut handle,
            0x42,
            0x0001,
            Box::new(|_, _| {}),
        ));

        // Feed partial section 0 of a 2-section table.
        let partial = DvbpsiPsiSection::new(0x42, 0x0001, 1, true, 0, 1, vec![0x01]);
        handle.gather_section(partial).expect("gather partial");
        assert!(received.lock().expect("lock").is_empty());

        // Signal discontinuity, then send a single-section table (last_number = 0).
        handle.set_discontinuity(true);
        let fresh = DvbpsiPsiSection::new(0x42, 0x0001, 2, true, 0, 0, vec![0x02]);
        handle.gather_section(fresh).expect("gather fresh");

        let guard = received.lock().expect("lock");
        assert_eq!(guard.len(), 1);
        assert_eq!(guard[0], vec![0]);
        drop(guard);

        ts_dvbpsi_detach_raw_sub_decoder(&mut handle, 0x42, 0x0001);
        if let Some(DvbpsiDecoderKind::Demux(demux)) = &handle.decoder {
            assert!(demux.get_subdec(0x42, 0x0001).is_none());
        } else {
            panic!("expected demux decoder");
        }
    }

    #[test]
    fn test_last_number_mismatch_resets_partial_sections() {
        let count = Arc::new(Mutex::new(0usize));
        let count_cb = Arc::clone(&count);

        let mut handle = DvbpsiHandle::new();
        assert!(ts_dvbpsi_attach_raw_decoder(
            &mut handle,
            Box::new(move |_, sections| {
                assert_eq!(sections.len(), 2);
                *count_cb.lock().expect("lock") += 1;
            }),
        ));

        // First section announces last_number = 2 (3 sections total).
        handle
            .gather_section(DvbpsiPsiSection::new(0x4e, 1, 0, true, 0, 2, vec![1]))
            .unwrap();
        // Next section announces last_number = 1 (2 sections total), resetting prior state.
        handle
            .gather_section(DvbpsiPsiSection::new(0x4e, 1, 0, true, 1, 1, vec![2]))
            .unwrap();
        assert_eq!(*count.lock().expect("lock"), 0);

        handle
            .gather_section(DvbpsiPsiSection::new(0x4e, 1, 0, true, 0, 1, vec![3]))
            .unwrap();
        assert_eq!(*count.lock().expect("lock"), 1);
    }

    #[test]
    fn test_psi_section_from_bytes() {
        // Extended PSI section: table_id=0x00, syntax=1, length=6, ext=0x0001, ver=2, cur=1, num=0, last=0, payload=[0xde]
        let raw = [0x00, 0xb0, 0x06, 0x00, 0x01, 0xc5, 0x00, 0x00, 0xde];
        let sec = DvbpsiPsiSection::from_bytes(&raw).expect("valid psi section");
        assert_eq!(sec.table_id, 0x00);
        assert!(sec.syntax_indicator);
        assert_eq!(sec.extension, 1);
        assert_eq!(sec.version, 2);
        assert!(sec.current_next);
        assert_eq!(sec.number, 0);
        assert_eq!(sec.last_number, 0);
        assert_eq!(sec.payload(), &[0xde]);

        // Truncated input returns InvalidArg error.
        assert!(matches!(
            DvbpsiPsiSection::from_bytes(&[0x00, 0xb0]),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
