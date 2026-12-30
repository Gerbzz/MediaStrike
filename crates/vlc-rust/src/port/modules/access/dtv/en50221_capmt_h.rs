//! Pure-Rust port of `videolan/vlc` `modules/access/dtv/en50221_capmt.h`.
//!
//! Copyright (C) 2016 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (LGPL-2.1-or-later).

use crate::prelude::*;

/// ISO/IEC 13818-1 CA descriptor tag (`0x09`) prepended by
/// [`en50221_capmt_ca_descriptor_append`].
pub const EN50221_CA_DESCRIPTOR_TAG: u8 = 0x09;

/// Elementary stream entry inside an EN 50221 CA-PMT structure
/// (`en50221_capmt_es_info_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct En50221CapmtEsInfo {
    /// MPEG stream type (`i_stream_type`).
    pub stream_type: u8,
    /// Elementary stream PID (`i_es_pid`).
    pub es_pid: u16,
    /// Raw CA descriptor bytes (`p_descriptors`, length = `i_descriptors`).
    pub descriptors: Vec<u8>,
}

impl En50221CapmtEsInfo {
    /// Creates a new elementary stream entry with an empty descriptor buffer.
    pub fn new(stream_type: u8, es_pid: u16) -> Self {
        Self {
            stream_type,
            es_pid,
            descriptors: Vec::new(),
        }
    }

    /// Appends a CA descriptor (`[0x09, len, data...]`) to this elementary stream.
    pub fn add_ca_descriptor(&mut self, data: &[u8]) -> VlcResult<()> {
        en50221_capmt_ca_descriptor_append(&mut self.descriptors, data)
    }

    /// Returns the total byte length of attached ES descriptors (`i_descriptors`).
    pub fn descriptors_len(&self) -> usize {
        self.descriptors.len()
    }
}

/// EN 50221 CA-PMT program information (`en50221_capmt_info_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct En50221CapmtInfo {
    /// PMT version number (`i_version`).
    pub version: u8,
    /// Program number / service ID (`i_program_number`).
    pub program_number: u16,
    /// Raw program-level CA descriptors buffer (`p_program_descriptors`).
    pub program_descriptors: Vec<u8>,
    /// Elementary streams belonging to this program (`p_es`).
    pub es: Vec<En50221CapmtEsInfo>,
}

impl En50221CapmtInfo {
    /// Allocates and initializes a new `En50221CapmtInfo` (`en50221_capmt_New`).
    pub fn new(version: u8, program_number: u16) -> Self {
        Self {
            version,
            program_number,
            program_descriptors: Vec::new(),
            es: Vec::new(),
        }
    }

    /// Adds an elementary stream entry and returns a mutable reference to it
    /// (`en50221_capmt_EsAdd`).
    pub fn es_add(&mut self, stream_type: u8, es_pid: u16) -> &mut En50221CapmtEsInfo {
        let idx = self.es.len();
        self.es.push(En50221CapmtEsInfo::new(stream_type, es_pid));
        &mut self.es[idx]
    }

    /// Appends a program-level CA descriptor (`en50221_capmt_AddCADescriptor`).
    pub fn add_ca_descriptor(&mut self, data: &[u8]) -> VlcResult<()> {
        en50221_capmt_ca_descriptor_append(&mut self.program_descriptors, data)
    }

    /// Deeply duplicates this CA-PMT info structure (`en50221_capmt_Duplicate`).
    pub fn duplicate(&self) -> Self {
        self.clone()
    }

    /// Returns the number of elementary streams (`i_es_count`).
    pub fn es_count(&self) -> usize {
        self.es.len()
    }

    /// Returns the total byte length of program descriptors (`i_program_descriptors`).
    pub fn program_descriptors_len(&self) -> usize {
        self.program_descriptors.len()
    }
}

/// Appends a formatted CA descriptor `[0x09, i_data, p_data...]` to `desc`
/// (`en50221_capmt_CADescriptorAppend`).
///
/// Returns [`VlcError::InvalidArg`] if `data.len()` exceeds `u8::MAX` (255 bytes).
pub fn en50221_capmt_ca_descriptor_append(desc: &mut Vec<u8>, data: &[u8]) -> VlcResult<()> {
    let len = u8::try_from(data.len()).map_err(|_| {
        VlcError::InvalidArg(format!(
            "EN 50221 CA descriptor payload too large: {} bytes (max 255)",
            data.len()
        ))
    })?;
    desc.reserve(2 + data.len());
    desc.push(EN50221_CA_DESCRIPTOR_TAG);
    desc.push(len);
    desc.extend_from_slice(data);
    Ok(())
}

/// Appends an elementary stream entry to `info` (`en50221_capmt_EsAdd`).
pub fn en50221_capmt_es_add(
    info: &mut En50221CapmtInfo,
    stream_type: u8,
    es_pid: u16,
) -> &mut En50221CapmtEsInfo {
    info.es_add(stream_type, es_pid)
}

/// Appends a CA descriptor to an elementary stream entry (`en50221_capmt_AddESCADescriptor`).
pub fn en50221_capmt_add_es_ca_descriptor(
    es: &mut En50221CapmtEsInfo,
    data: &[u8],
) -> VlcResult<()> {
    es.add_ca_descriptor(data)
}

/// Appends a program-level CA descriptor to `info` (`en50221_capmt_AddCADescriptor`).
pub fn en50221_capmt_add_ca_descriptor(
    info: &mut En50221CapmtInfo,
    data: &[u8],
) -> VlcResult<()> {
    info.add_ca_descriptor(data)
}

/// Creates a new [`En50221CapmtInfo`] (`en50221_capmt_New`).
pub fn en50221_capmt_new(version: u8, program_number: u16) -> En50221CapmtInfo {
    En50221CapmtInfo::new(version, program_number)
}

/// Deeply duplicates an [`En50221CapmtInfo`] (`en50221_capmt_Duplicate`).
pub fn en50221_capmt_duplicate(src: &En50221CapmtInfo) -> En50221CapmtInfo {
    src.duplicate()
}

/// Explicitly drops an [`En50221CapmtInfo`] (`en50221_capmt_Delete`).
pub fn en50221_capmt_delete(info: En50221CapmtInfo) {
    drop(info);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_capmt_new_and_delete() {
        let info = en50221_capmt_new(5, 0x1234);
        assert_eq!(info.version, 5);
        assert_eq!(info.program_number, 0x1234);
        assert_eq!(info.program_descriptors_len(), 0);
        assert_eq!(info.es_count(), 0);
        en50221_capmt_delete(info);
    }

    #[test]
    fn test_add_program_and_es_ca_descriptors() {
        let mut info = en50221_capmt_new(1, 42);
        en50221_capmt_add_ca_descriptor(&mut info, &[0x0B, 0x00, 0xE1, 0x00]).unwrap();
        en50221_capmt_add_ca_descriptor(&mut info, &[0x05, 0x00]).unwrap();

        assert_eq!(
            info.program_descriptors,
            vec![0x09, 0x04, 0x0B, 0x00, 0xE1, 0x00, 0x09, 0x02, 0x05, 0x00]
        );

        let es = en50221_capmt_es_add(&mut info, 0x1B, 0x0101);
        en50221_capmt_add_es_ca_descriptor(es, &[0x18, 0x03, 0xE2, 0x00]).unwrap();

        assert_eq!(info.es_count(), 1);
        assert_eq!(info.es[0].stream_type, 0x1B);
        assert_eq!(info.es[0].es_pid, 0x0101);
        assert_eq!(
            info.es[0].descriptors,
            vec![0x09, 0x04, 0x18, 0x03, 0xE2, 0x00]
        );
    }

    #[test]
    fn test_duplicate_deep_copy_independence() {
        let mut orig = en50221_capmt_new(2, 100);
        orig.add_ca_descriptor(&[0xAA, 0xBB]).unwrap();
        orig.es_add(0x03, 0x0200).add_ca_descriptor(&[0xCC]).unwrap();
        orig.es_add(0x06, 0x0201);

        let dup = en50221_capmt_duplicate(&orig);
        assert_eq!(dup, orig);

        orig.program_descriptors.push(0xFF);
        orig.es[0].descriptors.push(0xEE);
        orig.es_add(0x0F, 0x0202);

        assert_eq!(dup.program_descriptors, vec![0x09, 0x02, 0xAA, 0xBB]);
        assert_eq!(dup.es_count(), 2);
        assert_eq!(dup.es[0].descriptors, vec![0x09, 0x01, 0xCC]);
        assert_eq!(dup.es[1].descriptors_len(), 0);
    }

    #[test]
    fn test_ca_descriptor_empty_and_oversize() {
        let mut buf = Vec::new();
        en50221_capmt_ca_descriptor_append(&mut buf, &[]).unwrap();
        assert_eq!(buf, vec![EN50221_CA_DESCRIPTOR_TAG, 0x00]);

        let too_big = [0x42u8; 256];
        let err = en50221_capmt_ca_descriptor_append(&mut buf, &too_big).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert_eq!(buf, vec![EN50221_CA_DESCRIPTOR_TAG, 0x00]);
    }
}
