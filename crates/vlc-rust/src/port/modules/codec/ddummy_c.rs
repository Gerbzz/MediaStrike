//! Pure-Rust port of `videolan/vlc` `modules/codec/ddummy.c`.
//!
//! Dummy and dump decoder plugin for VLC.
//!
//! Upstream provenance:
//! - File: `modules/codec/ddummy.c` (`videolan/vlc`)
//! - Copyright (C) 2002 VLC authors and VideoLAN
//! - Authors: Samuel Hocevar <sam@zoy.org>
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

use crate::prelude::*;

/// Short name of the dummy decoder module (`set_shortname(N_("Dummy"))`).
pub const MODULE_SHORTNAME: &str = "Dummy";
/// Description of the dummy decoder module (`set_description(N_("Dummy decoder"))`).
pub const MODULE_DESCRIPTION: &str = "Dummy decoder";
/// Section title for the dump decoder submodule (`set_section(N_("Dump decoder"), NULL)`).
pub const DUMP_SECTION: &str = "Dump decoder";
/// Description of the dump decoder submodule (`set_description(N_("Dump decoder"))`).
pub const DUMP_DESCRIPTION: &str = "Dump decoder";

/// Configuration subcategory (`SUBCAT_INPUT_SCODEC` from `include/vlc_plugin.h`).
pub const SUBCAT_INPUT_SCODEC: i32 = 406;

/// Boolean option name controlling whether the dummy decoder saves raw ES packets.
pub const SAVE_OPTION_NAME: &str = "dummy-save-es";
/// Default value of `"dummy-save-es"`.
pub const SAVE_OPTION_DEFAULT: bool = false;
/// Short option text (`SAVE_TEXT`).
pub const SAVE_TEXT: &str = "Save raw codec data";
/// Long option help text (`SAVE_LONGTEXT`).
pub const SAVE_LONGTEXT: &str = "Save the raw codec data if you have selected/forced the dummy decoder in the main options.";

/// Frame flag indicating corrupted / incomplete data (`VLC_FRAME_FLAG_CORRUPTED` / `BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Decoder status matching `VLCDEC_SUCCESS` (`VLC_SUCCESS`).
pub const VLCDEC_SUCCESS: i32 = 0;
/// Decoder status matching `VLCDEC_ECRITICAL` (`VLC_EGENERIC`).
pub const VLCDEC_ECRITICAL: i32 = -1;
/// Decoder status matching `VLCDEC_RELOAD`.
pub const VLCDEC_RELOAD: i32 = -100;

/// Decoder module variant corresponding to `OpenDecoder` vs `OpenDecoderDump`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DummyMode {
    /// Standard dummy decoder (`shortcut = "dummy"`, dumps only if `dummy-save-es` is true).
    Dummy,
    /// Forced dump decoder (`shortcut = "dump"`, always dumps raw input frames).
    Dump,
}

/// Capability entry declared by `vlc_module_begin() ... vlc_module_end()` in `ddummy.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DummyCapabilityEntry {
    pub capability: &'static str,
    pub category: EsCategory,
    pub score: i32,
    pub shortcut: &'static str,
    pub mode: DummyMode,
}

/// All module and submodule capability entries registered in `ddummy.c`.
pub const DUMMY_CAPABILITIES: [DummyCapabilityEntry; 6] = [
    DummyCapabilityEntry {
        capability: "spu decoder",
        category: EsCategory::Spu,
        score: 0,
        shortcut: "dummy",
        mode: DummyMode::Dummy,
    },
    DummyCapabilityEntry {
        capability: "video decoder",
        category: EsCategory::Video,
        score: 0,
        shortcut: "dummy",
        mode: DummyMode::Dummy,
    },
    DummyCapabilityEntry {
        capability: "audio decoder",
        category: EsCategory::Audio,
        score: 0,
        shortcut: "dummy",
        mode: DummyMode::Dummy,
    },
    DummyCapabilityEntry {
        capability: "spu decoder",
        category: EsCategory::Spu,
        score: -1,
        shortcut: "dump",
        mode: DummyMode::Dump,
    },
    DummyCapabilityEntry {
        capability: "video decoder",
        category: EsCategory::Video,
        score: 0,
        shortcut: "dump",
        mode: DummyMode::Dump,
    },
    DummyCapabilityEntry {
        capability: "audio decoder",
        category: EsCategory::Audio,
        score: 0,
        shortcut: "dump",
        mode: DummyMode::Dump,
    },
];

/// Return value from `DecodeBlock`, mirroring `VLCDEC_*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DecodeStatus {
    Success,
    CriticalError,
    Reload,
}

impl DecodeStatus {
    /// Converts the status to the C integer constant (`VLCDEC_*`).
    pub const fn as_raw(self) -> i32 {
        match self {
            Self::Success => VLCDEC_SUCCESS,
            Self::CriticalError => VLCDEC_ECRITICAL,
            Self::Reload => VLCDEC_RELOAD,
        }
    }
}

/// Pure-Rust representation of `es_format_t` fields relevant to decoder initialization.
#[derive(Debug, Clone, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub priority: i32,
    pub bitrate: u32,
    pub profile: i32,
    pub level: i32,
    pub packetized: bool,
    pub extra: Vec<u8>,
    pub language: Option<String>,
    pub description: Option<String>,
    pub frame_rate: VlcRational,
    pub meta: VlcMeta,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            original_fourcc: VlcFourcc::default(),
            id: -1,
            group: 0,
            priority: 0,
            bitrate: 0,
            profile: -1,
            level: -1,
            packetized: false,
            extra: Vec::new(),
            language: None,
            description: None,
            frame_rate: VlcRational::default(),
            meta: VlcMeta::default(),
        }
    }
}

impl EsFormat {
    /// Creates a new `EsFormat` with the given stream category and codec FourCC.
    pub fn new(category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            category,
            codec,
            original_fourcc: codec,
            ..Self::default()
        }
    }
}

/// Deep-copies `src` (`es_format_Copy`).
pub fn es_format_copy(src: &EsFormat) -> EsFormat {
    src.clone()
}

/// Options inherited from the VLC variable store (`var_InheritBool`).
#[derive(Debug, Clone, Default)]
pub struct DecoderOptions {
    vars: HashMap<String, VlcValue>,
}

impl DecoderOptions {
    /// Creates an empty option store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets a typed option value.
    pub fn set(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    /// Queries a boolean option (`var_InheritBool`), returning `default` if absent or non-boolean.
    pub fn inherit_bool(&self, name: &str, default: bool) -> bool {
        match self.vars.get(name) {
            Some(VlcValue::Bool(b)) => *b,
            _ => default,
        }
    }
}

/// Output sink used by the dummy/dump decoder when raw stream dumping is active.
pub trait DumpWriter: Send {
    /// Writes a slice of raw codec bytes.
    fn write_frame_bytes(&mut self, bytes: &[u8]) -> io::Result<()>;

    /// Flushes buffered output before closing.
    fn flush_writer(&mut self) -> io::Result<()>;
}

impl DumpWriter for BufWriter<File> {
    fn write_frame_bytes(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.write_all(bytes)
    }

    fn flush_writer(&mut self) -> io::Result<()> {
        self.flush()
    }
}

impl DumpWriter for Vec<u8> {
    fn write_frame_bytes(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.extend_from_slice(bytes);
        Ok(())
    }

    fn flush_writer(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Formats the default dump filename used by `ddummy.c` (`"stream.<id>"`).
pub fn default_dump_filename(decoder_id: usize) -> String {
    format!("stream.0x{decoder_id:x}")
}

/// Pure-Rust state for VLC's `ddummy.c` dummy / dump decoder (`decoder_t`).
pub struct DummyDecoder {
    fmt_in: EsFormat,
    fmt_out: EsFormat,
    dump_enabled: bool,
    dump_path: Option<PathBuf>,
    stream: Option<Box<dyn DumpWriter>>,
    dumped_bytes: u64,
    frames_decoded: u64,
    corrupted_frames_skipped: u64,
    empty_frames_skipped: u64,
    closed: bool,
}

impl DummyDecoder {
    /// Opens the dummy decoder (`OpenDecoder`), dumping only if `"dummy-save-es"` is enabled.
    pub fn open_decoder(
        fmt_in: EsFormat,
        options: &DecoderOptions,
        dump_path: Option<&Path>,
        decoder_id: usize,
    ) -> VlcResult<Self> {
        Self::open_decoder_common(fmt_in, options, false, dump_path, decoder_id)
    }

    /// Opens the dump decoder (`OpenDecoderDump`), forcing raw ES dumping (`b_force_dump = true`).
    pub fn open_decoder_dump(
        fmt_in: EsFormat,
        options: &DecoderOptions,
        dump_path: Option<&Path>,
        decoder_id: usize,
    ) -> VlcResult<Self> {
        Self::open_decoder_common(fmt_in, options, true, dump_path, decoder_id)
    }

    /// Common open path mirroring `OpenDecoderCommon(p_this, b_force_dump)`.
    pub fn open_decoder_common(
        fmt_in: EsFormat,
        options: &DecoderOptions,
        force_dump: bool,
        dump_path: Option<&Path>,
        decoder_id: usize,
    ) -> VlcResult<Self> {
        let should_dump = if force_dump {
            true
        } else {
            options.inherit_bool(SAVE_OPTION_NAME, SAVE_OPTION_DEFAULT)
        };

        let (resolved_path, stream): (Option<PathBuf>, Option<Box<dyn DumpWriter>>) = if should_dump {
            let path = match dump_path {
                Some(p) => p.to_path_buf(),
                None => PathBuf::from(default_dump_filename(decoder_id)),
            };
            let file = File::create(&path).map_err(|e| {
                VlcError::Io(format!("cannot create `{}`: {e}", path.display()))
            })?;
            (Some(path), Some(Box::new(BufWriter::new(file))))
        } else {
            (None, None)
        };

        let fmt_out = es_format_copy(&fmt_in);
        Ok(Self {
            fmt_in,
            fmt_out,
            dump_enabled: should_dump,
            dump_path: resolved_path,
            stream,
            dumped_bytes: 0,
            frames_decoded: 0,
            corrupted_frames_skipped: 0,
            empty_frames_skipped: 0,
            closed: false,
        })
    }

    /// Opens a decoder with a caller-supplied [`DumpWriter`] (for custom sinks or in-memory testing).
    pub fn open_with_writer(
        fmt_in: EsFormat,
        options: &DecoderOptions,
        force_dump: bool,
        writer_factory: impl FnOnce() -> io::Result<Box<dyn DumpWriter>>,
    ) -> VlcResult<Self> {
        let should_dump = if force_dump {
            true
        } else {
            options.inherit_bool(SAVE_OPTION_NAME, SAVE_OPTION_DEFAULT)
        };

        let stream = if should_dump {
            Some(writer_factory().map_err(|e| VlcError::Io(e.to_string()))?)
        } else {
            None
        };

        let fmt_out = es_format_copy(&fmt_in);
        Ok(Self {
            fmt_in,
            fmt_out,
            dump_enabled: should_dump,
            dump_path: None,
            stream,
            dumped_bytes: 0,
            frames_decoded: 0,
            corrupted_frames_skipped: 0,
            empty_frames_skipped: 0,
            closed: false,
        })
    }

    /// Decodes/consumes a single block (`DecodeBlock(decoder_t *p_dec, block_t *p_block)`).
    ///
    /// Passing `None` represents a drain call (`p_block == NULL`), which immediately returns
    /// [`DecodeStatus::Success`]. Non-empty, non-corrupted frames are written to the dump stream
    /// if dumping is active, and the frame is then released (dropped).
    pub fn decode_block(&mut self, block: Option<VlcFrame>) -> VlcResult<DecodeStatus> {
        let Some(frame) = block else {
            return Ok(DecodeStatus::Success);
        };

        self.frames_decoded += 1;

        if let Some(stream) = self.stream.as_mut() {
            let is_corrupted = (frame.flags & BLOCK_FLAG_CORRUPTED) != 0;
            if frame.data.is_empty() {
                self.empty_frames_skipped += 1;
            } else if is_corrupted {
                self.corrupted_frames_skipped += 1;
            } else {
                stream
                    .write_frame_bytes(&frame.data)
                    .map_err(|e| VlcError::Io(format!("failed to dump frame: {e}")))?;
                self.dumped_bytes += frame.data.len() as u64;
            }
        }

        drop(frame);
        Ok(DecodeStatus::Success)
    }

    /// Closes the decoder and flushes/closes any open dump stream (`CloseDecoder`).
    pub fn close_decoder(&mut self) -> VlcResult<()> {
        if self.closed {
            return Ok(());
        }
        self.closed = true;
        if let Some(mut stream) = self.stream.take() {
            stream
                .flush_writer()
                .map_err(|e| VlcError::Io(format!("failed to flush dump stream: {e}")))?;
        }
        Ok(())
    }

    /// Returns the input format (`fmt_in`).
    pub fn fmt_in(&self) -> &EsFormat {
        &self.fmt_in
    }

    /// Returns the copied output format (`fmt_out`).
    pub fn fmt_out(&self) -> &EsFormat {
        &self.fmt_out
    }

    /// Returns whether raw stream dumping is enabled.
    pub fn is_dump_enabled(&self) -> bool {
        self.dump_enabled
    }

    /// Returns the file path used for dumping, if opened via filesystem path.
    pub fn dump_path(&self) -> Option<&Path> {
        self.dump_path.as_deref()
    }

    /// Returns total bytes written to the dump sink.
    pub fn dumped_bytes(&self) -> u64 {
        self.dumped_bytes
    }

    /// Returns total non-null frames processed by `decode_block`.
    pub fn frames_decoded(&self) -> u64 {
        self.frames_decoded
    }

    /// Returns count of frames skipped due to `BLOCK_FLAG_CORRUPTED`.
    pub fn corrupted_frames_skipped(&self) -> u64 {
        self.corrupted_frames_skipped
    }

    /// Returns count of empty frames skipped during dumping.
    pub fn empty_frames_skipped(&self) -> u64 {
        self.empty_frames_skipped
    }

    /// Returns whether `close_decoder` has been invoked.
    pub fn is_closed(&self) -> bool {
        self.closed
    }
}

impl Drop for DummyDecoder {
    fn drop(&mut self) {
        let _ = self.close_decoder();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    struct SharedBufferWriter(Arc<Mutex<Vec<u8>>>);

    impl DumpWriter for SharedBufferWriter {
        fn write_frame_bytes(&mut self, bytes: &[u8]) -> io::Result<()> {
            let mut guard = self
                .0
                .lock()
                .map_err(|_| io::Error::other("buffer lock poisoned"))?;
            guard.extend_from_slice(bytes);
            Ok(())
        }

        fn flush_writer(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn test_module_descriptors_and_constants() {
        assert_eq!(MODULE_SHORTNAME, "Dummy");
        assert_eq!(SAVE_OPTION_NAME, "dummy-save-es");
        assert!(!SAVE_OPTION_DEFAULT);
        assert_eq!(SUBCAT_INPUT_SCODEC, 406);
        assert_eq!(BLOCK_FLAG_CORRUPTED, 0x0400);
        assert_eq!(DecodeStatus::Success.as_raw(), VLCDEC_SUCCESS);
        assert_eq!(DecodeStatus::CriticalError.as_raw(), VLCDEC_ECRITICAL);
        assert_eq!(DecodeStatus::Reload.as_raw(), VLCDEC_RELOAD);
        assert_eq!(DUMMY_CAPABILITIES.len(), 6);
        assert_eq!(DUMMY_CAPABILITIES[0].shortcut, "dummy");
        assert_eq!(DUMMY_CAPABILITIES[3].shortcut, "dump");
        assert_eq!(DUMMY_CAPABILITIES[3].score, -1);
    }

    #[test]
    fn test_dummy_decoder_no_dump_copies_format_and_drops_frames() {
        let mut fmt_in = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        fmt_in.bitrate = 2_500_000;
        fmt_in.frame_rate = VlcRational::new(60_000, 1001);

        let opts = DecoderOptions::new();
        let mut dec = DummyDecoder::open_decoder(fmt_in.clone(), &opts, None, 1)
            .expect("dummy decoder without dump should open without filesystem I/O");

        assert!(!dec.is_dump_enabled());
        assert_eq!(dec.fmt_out(), &fmt_in);

        assert_eq!(dec.decode_block(None).unwrap(), DecodeStatus::Success);
        assert_eq!(dec.frames_decoded(), 0);

        let frame = VlcFrame::new(vec![0x00, 0x00, 0x01, 0x67]);
        assert_eq!(dec.decode_block(Some(frame)).unwrap(), DecodeStatus::Success);
        assert_eq!(dec.frames_decoded(), 1);
        assert_eq!(dec.dumped_bytes(), 0);

        dec.close_decoder().unwrap();
        assert!(dec.is_closed());
    }

    #[test]
    fn test_dump_filtering_and_option_inheritance() {
        let fmt_in = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));
        let mut opts = DecoderOptions::new();
        opts.set(SAVE_OPTION_NAME, VlcValue::Bool(true));

        let sink = Arc::new(Mutex::new(Vec::<u8>::new()));
        let sink_clone = Arc::clone(&sink);

        let mut dec = DummyDecoder::open_with_writer(fmt_in, &opts, false, move || {
            Ok(Box::new(SharedBufferWriter(sink_clone)))
        })
        .expect("writer-backed decoder should open");

        assert!(dec.is_dump_enabled());

        // Drain (None) is a no-op returning Success.
        assert_eq!(dec.decode_block(None).unwrap(), DecodeStatus::Success);

        // Valid non-empty frame is dumped.
        let mut f1 = VlcFrame::new(b"hello ".to_vec());
        f1.pts = vlc_tick_from_ms(10);
        assert_eq!(dec.decode_block(Some(f1)).unwrap(), DecodeStatus::Success);

        // Empty frame is skipped.
        let f_empty = VlcFrame::new(Vec::new());
        assert_eq!(dec.decode_block(Some(f_empty)).unwrap(), DecodeStatus::Success);

        // Corrupted frame is skipped.
        let mut f_corrupt = VlcFrame::new(b"bad!".to_vec());
        f_corrupt.flags |= BLOCK_FLAG_CORRUPTED;
        assert_eq!(dec.decode_block(Some(f_corrupt)).unwrap(), DecodeStatus::Success);

        // Another valid frame is dumped.
        let f2 = VlcFrame::new(b"world".to_vec());
        assert_eq!(dec.decode_block(Some(f2)).unwrap(), DecodeStatus::Success);

        dec.close_decoder().unwrap();

        assert_eq!(dec.frames_decoded(), 4);
        assert_eq!(dec.empty_frames_skipped(), 1);
        assert_eq!(dec.corrupted_frames_skipped(), 1);
        assert_eq!(dec.dumped_bytes(), 11);
        assert_eq!(&*sink.lock().unwrap(), b"hello world");
    }

    #[test]
    fn test_file_dump_and_open_error_handling() {
        let mut temp_path = std::env::temp_dir();
        let unique = format!(
            "vlc_ddummy_test_{}_{}.bin",
            std::process::id(),
            default_dump_filename(42)
        );
        temp_path.push(unique);

        let fmt_in = EsFormat::new(EsCategory::Spu, VlcFourcc::from_bytes(*b"subt"));
        let opts = DecoderOptions::new();

        {
            let mut dec = DummyDecoder::open_decoder_dump(fmt_in.clone(), &opts, Some(&temp_path), 42)
                .expect("dump decoder should open temp file");
            assert!(dec.is_dump_enabled());
            assert_eq!(dec.dump_path(), Some(temp_path.as_path()));
            dec.decode_block(Some(VlcFrame::new(vec![1, 2, 3, 4])))
                .unwrap();
            dec.close_decoder().unwrap();
        }

        let written = std::fs::read(&temp_path).expect("dumped file should exist");
        assert_eq!(written, vec![1, 2, 3, 4]);
        let _ = std::fs::remove_file(&temp_path);

        // Opening a non-existent directory path should fail cleanly with VlcError::Io.
        let bad_path = PathBuf::from("nonexistent_dir_xyz_987654321").join("stream.bin");
        let err = DummyDecoder::open_decoder_dump(fmt_in, &opts, Some(&bad_path), 99)
            .err()
            .expect("invalid dump directory must return error");
        assert!(matches!(err, VlcError::Io(_)));
    }
}
