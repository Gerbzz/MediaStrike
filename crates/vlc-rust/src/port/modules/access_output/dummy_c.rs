//! Pure-Rust port of `videolan/vlc` `modules/access_output/dummy.c`.
//!
//! Upstream provenance:
//! - File: `modules/access_output/dummy.c`
//! - Copyright (C) 2001, 2002, 2004 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::io::{self, Write as IoWrite};

use crate::prelude::*;

/// Upstream module description (`set_description`).
pub const MODULE_DESCRIPTION: &str = "Dummy stream output";
/// Upstream module short name (`set_shortname`).
pub const MODULE_SHORTNAME: &str = "Dummy";
/// Upstream capability string (`set_capability`).
pub const MODULE_CAPABILITY: &str = "sout access";
/// Upstream capability score (`set_capability`).
pub const MODULE_SCORE: i32 = 0;
/// Upstream subcategory identifier (`set_subcategory(SUBCAT_SOUT_ACO)`).
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_SOUT_ACO";
/// Upstream module shortcut (`add_shortcut("dummy")`).
pub const MODULE_SHORTCUT: &str = "dummy";

/// Static descriptor mirroring the `vlc_module_begin () ... vlc_module_end ()` block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleDescriptor {
    pub description: &'static str,
    pub shortname: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub subcategory: &'static str,
    pub shortcut: &'static str,
}

/// Module descriptor constant for `access_output/dummy`.
pub const MODULE_DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
    description: MODULE_DESCRIPTION,
    shortname: MODULE_SHORTNAME,
    capability: MODULE_CAPABILITY,
    score: MODULE_SCORE,
    subcategory: MODULE_SUBCATEGORY,
    shortcut: MODULE_SHORTCUT,
};

/// Stream output access sink interface (`sout_access_out_t`).
pub trait SoutAccessOut {
    /// Consumes and releases a chain of blocks (`block_t *`), returning the total byte count.
    fn write(&mut self, blocks: Vec<VlcFrame>) -> VlcResult<usize>;
}

/// Dummy stream output instance (`sout_access_out_t` bound to `pf_write = Write`).
///
/// Discards all incoming block chains while counting and returning the number of bytes accepted.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct DummyAccessOut {
    total_bytes_written: u64,
}

impl DummyAccessOut {
    /// Opens a new dummy stream output (`Open`).
    pub fn open() -> VlcResult<Self> {
        Ok(Self {
            total_bytes_written: 0,
        })
    }

    /// Writes and releases a single [`VlcFrame`], returning its byte length.
    pub fn write_frame(&mut self, frame: VlcFrame) -> VlcResult<usize> {
        let len = frame.data.len();
        drop(frame);
        self.total_bytes_written = self.total_bytes_written.saturating_add(len as u64);
        Ok(len)
    }

    /// Writes and releases a chain of [`VlcFrame`] blocks (`Write`).
    pub fn write_blocks(&mut self, blocks: Vec<VlcFrame>) -> VlcResult<usize> {
        let mut total: usize = 0;
        for block in blocks {
            total = total
                .checked_add(block.data.len())
                .ok_or_else(|| VlcError::InvalidArg("dummy write byte count overflow".to_owned()))?;
            drop(block);
        }
        self.total_bytes_written = self.total_bytes_written.saturating_add(total as u64);
        Ok(total)
    }

    /// Returns the cumulative number of bytes accepted by this dummy sink.
    pub fn total_bytes_written(&self) -> u64 {
        self.total_bytes_written
    }
}

impl SoutAccessOut for DummyAccessOut {
    fn write(&mut self, blocks: Vec<VlcFrame>) -> VlcResult<usize> {
        self.write_blocks(blocks)
    }
}

impl IoWrite for DummyAccessOut {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let len = buf.len();
        self.total_bytes_written = self.total_bytes_written.saturating_add(len as u64);
        Ok(len)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Module entry callback (`Open`).
pub fn open() -> VlcResult<DummyAccessOut> {
    DummyAccessOut::open()
}

/// Module write callback (`Write`), summing block lengths and releasing the chain.
pub fn write(access: &mut DummyAccessOut, blocks: Vec<VlcFrame>) -> VlcResult<usize> {
    access.write_blocks(blocks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_descriptor_matches_upstream() {
        assert_eq!(MODULE_DESCRIPTOR.description, "Dummy stream output");
        assert_eq!(MODULE_DESCRIPTOR.shortname, "Dummy");
        assert_eq!(MODULE_DESCRIPTOR.capability, "sout access");
        assert_eq!(MODULE_DESCRIPTOR.score, 0);
        assert_eq!(MODULE_DESCRIPTOR.subcategory, "SUBCAT_SOUT_ACO");
        assert_eq!(MODULE_DESCRIPTOR.shortcut, "dummy");
    }

    #[test]
    fn open_and_write_empty_chain() {
        let mut access = open().expect("DummyAccessOut::open should always succeed");
        let written = write(&mut access, Vec::new()).expect("empty write should succeed");
        assert_eq!(written, 0);
        assert_eq!(access.total_bytes_written(), 0);
    }

    #[test]
    fn write_block_chain_sums_all_frames() {
        let mut access = DummyAccessOut::open().expect("open should succeed");
        let chain = vec![
            VlcFrame::new(vec![1, 2, 3]),
            VlcFrame::new(Vec::new()),
            VlcFrame::new(vec![4, 5, 6, 7, 8]),
        ];

        let written = SoutAccessOut::write(&mut access, chain).expect("chain write should succeed");
        assert_eq!(written, 8);
        assert_eq!(access.total_bytes_written(), 8);

        let extra = access
            .write_frame(VlcFrame::new(vec![0xAA; 4]))
            .expect("single frame write should succeed");
        assert_eq!(extra, 4);
        assert_eq!(access.total_bytes_written(), 12);
    }

    #[test]
    fn std_io_write_discards_and_counts() {
        let mut access = open().expect("open should succeed");
        let n = IoWrite::write(&mut access, b"hello vlc").expect("io::Write should succeed");
        assert_eq!(n, 9);
        IoWrite::write_all(&mut access, b"!").expect("write_all should succeed");
        IoWrite::flush(&mut access).expect("flush should succeed");
        assert_eq!(access.total_bytes_written(), 10);
    }
}
