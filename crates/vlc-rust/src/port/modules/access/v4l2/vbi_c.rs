//! Pure-Rust port of `videolan/vlc` `modules/access/v4l2/vbi.c`.
//!
//! Video4Linux2 VBI (Vertical Blanking Interval) closed-caption input module.
//!
//! Upstream provenance:
//! - File: `modules/access/v4l2/vbi.c` (and declarations in `modules/access/v4l2/v4l2.h`)
//! - Copyright (C) 2012 the VideoLAN team
//! - Author: Devin Heitmueller <dheitmueller at kernellabs dot com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Number of closed-caption elementary streams exposed (`VBI_NUM_CC_STREAMS`).
pub const VBI_NUM_CC_STREAMS: usize = 4;

/// Number of VBI capture buffers requested from `vbi_capture_v4l2k_new`.
pub const VBI_CAPTURE_BUFFERS: u32 = 5;

/// Strictness flag passed to `vbi_capture_v4l2k_new`.
pub const VBI_CAPTURE_STRICT: i32 = 1;

/// Verbosity flag passed to `vbi_capture_v4l2k_new`.
pub const VBI_CAPTURE_VERBOSE: i32 = 1;

/// Number of payload bytes per sliced VBI closed-caption line (`sliced_size = 2`).
pub const VBI_SLICED_SIZE: usize = 2;

/// Non-blocking poll timeout in microseconds (`{0, 0}` in `GrabVBI`).
pub const VBI_POLL_TIMEOUT_US: i64 = 0;

/// ZVBI service flag for NTSC field 1 closed captions (`VBI_SLICED_CAPTION_525_F1`).
pub const VBI_SLICED_CAPTION_525_F1: u32 = 1 << 0;

/// ZVBI service flag for NTSC field 2 closed captions (`VBI_SLICED_CAPTION_525_F2`).
pub const VBI_SLICED_CAPTION_525_F2: u32 = 1 << 1;

/// ZVBI service mask for 525-line closed captions (`VBI_SLICED_CAPTION_525`).
pub const VBI_SLICED_CAPTION_525: u32 = VBI_SLICED_CAPTION_525_F1 | VBI_SLICED_CAPTION_525_F2;

/// Single sliced VBI line mirroring `vbi_sliced` (`id`, `line`, and 2-byte CC data).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VbiSliced {
    pub id: u32,
    pub line: u32,
    pub data: [u8; VBI_SLICED_SIZE],
}

impl VbiSliced {
    /// Creates a sliced VBI line entry.
    pub const fn new(id: u32, line: u32, data: [u8; VBI_SLICED_SIZE]) -> Self {
        Self { id, line, data }
    }
}

/// Elementary stream descriptor mirroring the `es_format_t` fields initialized in `OpenVBI`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VbiEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub description: String,
}

/// Abstract ZVBI capture handle (`vbi_capture *`) for safe pure-Rust backends.
pub trait VbiCapture {
    /// Returns the underlying V4L2 VBI file descriptor (`vbi_capture_fd`).
    fn fd(&self) -> i32;

    /// Polls for sliced VBI lines (`vbi_capture_pull_sliced`).
    ///
    /// - `Ok(Some(lines))` corresponds to return code `1` (data available).
    /// - `Ok(None)` corresponds to return code `0` (nothing available / timeout).
    /// - `Err(_)` corresponds to return code `-1` (read error).
    fn pull_sliced(&mut self, timeout_us: i64) -> VlcResult<Option<Vec<VbiSliced>>>;

    /// Closes the underlying file descriptor and releases capture resources (`CloseVBI`).
    fn close(&mut self) -> VlcResult<()>;
}

/// Abstract V4L2/ZVBI device opener mirroring `vlc_open` + `vbi_capture_v4l2k_new`.
pub trait VbiBackend {
    /// Opens `device` and initializes sliced VBI capture for the requested `services` bitmask.
    fn open_capture(
        &mut self,
        device: &str,
        buffers: u32,
        services: &mut u32,
        strict: i32,
        verbose: i32,
    ) -> VlcResult<Box<dyn VbiCapture>>;
}

/// Abstract VLC demux/ES output context used by `OpenVBI` and `GrabVBI`.
pub trait VbiDemuxContext {
    /// Registers a closed-caption SPU elementary stream (`es_out_Add`).
    ///
    /// Returning `None` matches a failed/ignored ES slot in C (`vbi->es[i] == NULL`).
    fn es_out_add(&mut self, fmt: &VbiEsFormat) -> Option<usize>;

    /// Sends a duplicated frame to the specified elementary stream (`es_out_Send`).
    fn es_out_send(&mut self, es_id: usize, frame: VlcFrame) -> VlcResult<()>;

    /// Returns the current VLC clock tick (`vlc_tick_now`).
    fn tick_now(&self) -> VlcTick;

    /// Emits a debug message (`msg_Dbg`).
    fn msg_dbg(&mut self, message: &str);

    /// Emits an error message (`msg_Err`).
    fn msg_err(&mut self, message: &str);
}

/// Returns the VLC FourCC for closed-caption stream `index` (`0..VBI_NUM_CC_STREAMS`).
///
/// Mirrors `VLC_FOURCC('c', 'c', '1' + i, ' ')`.
pub fn cc_fourcc(index: usize) -> VlcResult<VlcFourcc> {
    if index >= VBI_NUM_CC_STREAMS {
        return Err(VlcError::InvalidArg(format!(
            "CC stream index {index} out of range (max {VBI_NUM_CC_STREAMS})"
        )));
    }
    Ok(VlcFourcc::from_bytes([b'c', b'c', b'1' + (index as u8), b' ']))
}

/// Builds the 4 closed-caption SPU stream formats configured by `OpenVBI`.
pub fn build_cc_es_formats() -> Vec<VbiEsFormat> {
    (0..VBI_NUM_CC_STREAMS)
        .map(|i| VbiEsFormat {
            category: EsCategory::Spu,
            codec: VlcFourcc::from_bytes([b'c', b'c', b'1' + (i as u8), b' ']),
            description: format!("Closed captions {}", i + 1),
        })
        .collect()
}

/// Packs sliced VBI lines into the VLC SPU closed-caption block format used by `GrabVBI`.
///
/// Each line encodes 1 field/index byte (`(field & 0xff) as u8`) followed by `VBI_SLICED_SIZE`
/// (2) caption data bytes, yielding `(VBI_SLICED_SIZE + 1) * lines.len()` total bytes.
/// Returns `None` when `lines` is empty.
pub fn pack_sliced_lines(lines: &[VbiSliced]) -> Option<Vec<u8>> {
    if lines.is_empty() {
        return None;
    }

    let mut data = Vec::with_capacity((VBI_SLICED_SIZE + 1) * lines.len());
    for (field, line) in lines.iter().enumerate() {
        data.push((field & 0xff) as u8);
        data.extend_from_slice(&line.data);
    }
    Some(data)
}

/// Active V4L2 VBI capture session state (`struct vlc_v4l2_vbi` / `vlc_v4l2_vbi_t`).
pub struct VlcV4l2Vbi {
    cap: Option<Box<dyn VbiCapture>>,
    es: [Option<usize>; VBI_NUM_CC_STREAMS],
}

impl std::fmt::Debug for VlcV4l2Vbi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcV4l2Vbi")
            .field("fd", &self.get_fd())
            .field("es", &self.es)
            .field("is_open", &self.cap.is_some())
            .finish()
    }
}

impl Drop for VlcV4l2Vbi {
    fn drop(&mut self) {
        if let Some(mut cap) = self.cap.take() {
            let _ = cap.close();
        }
    }
}

impl VlcV4l2Vbi {
    /// Opens a V4L2 VBI device, initializes ZVBI capture, registers the 4 CC SPU streams,
    /// and performs the initial throwaway `grab` so ZVBI issues `STREAMON` (`OpenVBI`).
    pub fn open<B: VbiBackend + ?Sized, D: VbiDemuxContext + ?Sized>(
        backend: &mut B,
        demux: &mut D,
        device: &str,
    ) -> VlcResult<Self> {
        let mut services = VBI_SLICED_CAPTION_525;
        let cap = match backend.open_capture(
            device,
            VBI_CAPTURE_BUFFERS,
            &mut services,
            VBI_CAPTURE_STRICT,
            VBI_CAPTURE_VERBOSE,
        ) {
            Ok(cap) => cap,
            Err(err) => {
                demux.msg_err(&format!("cannot capture VBI data on '{device}': {err}"));
                return Err(err);
            }
        };

        let mut es = [None; VBI_NUM_CC_STREAMS];
        for (i, fmt) in build_cc_es_formats().into_iter().enumerate() {
            demux.msg_dbg(&format!("new spu es {}", fmt.codec));
            es[i] = demux.es_out_add(&fmt);
        }

        let mut vbi = Self {
            cap: Some(cap),
            es,
        };

        // Do a single read and throw away the results so that ZVBI calls the STREAMON ioctl().
        vbi.grab(demux);

        Ok(vbi)
    }

    /// Returns the VBI capture file descriptor, or `-1` if already closed (`GetFdVBI`).
    pub fn get_fd(&self) -> i32 {
        self.cap.as_ref().map_or(-1, |cap| cap.fd())
    }

    /// Returns the registered ES output IDs for the 4 closed-caption streams.
    pub fn es_streams(&self) -> &[Option<usize>; VBI_NUM_CC_STREAMS] {
        &self.es
    }

    /// Polls once for sliced VBI data and sends a formatted `VlcFrame` to each active CC stream
    /// (`GrabVBI`).
    pub fn grab<D: VbiDemuxContext + ?Sized>(&mut self, demux: &mut D) {
        let Some(cap) = self.cap.as_mut() else {
            return;
        };

        match cap.pull_sliced(VBI_POLL_TIMEOUT_US) {
            Err(err) => {
                demux.msg_err(&format!("error reading VBI: {err}"));
            }
            Ok(None) => {
                // Nothing available.
            }
            Ok(Some(lines)) => {
                let Some(payload) = pack_sliced_lines(&lines) else {
                    return;
                };

                let mut frame = VlcFrame::new(payload);
                frame.pts = demux.tick_now();

                for es_id in self.es.into_iter().flatten() {
                    let dup = frame.clone();
                    let _ = demux.es_out_send(es_id, dup);
                }
            }
        }
    }

    /// Closes the VBI capture descriptor and releases resources (`CloseVBI`).
    pub fn close(&mut self) -> VlcResult<()> {
        if let Some(mut cap) = self.cap.take() {
            cap.close()?;
        }
        Ok(())
    }
}

/// Opens a V4L2 VBI capture session (`OpenVBI`).
pub fn open_vbi<B: VbiBackend + ?Sized, D: VbiDemuxContext + ?Sized>(
    backend: &mut B,
    demux: &mut D,
    device: &str,
) -> VlcResult<VlcV4l2Vbi> {
    VlcV4l2Vbi::open(backend, demux, device)
}

/// Returns the file descriptor associated with the VBI capture session (`GetFdVBI`).
pub fn get_fd_vbi(vbi: &VlcV4l2Vbi) -> i32 {
    vbi.get_fd()
}

/// Polls and dispatches one VBI sliced capture frame (`GrabVBI`).
pub fn grab_vbi<D: VbiDemuxContext + ?Sized>(demux: &mut D, vbi: &mut VlcV4l2Vbi) {
    vbi.grab(demux);
}

/// Closes and consumes the V4L2 VBI capture session (`CloseVBI`).
pub fn close_vbi(mut vbi: VlcV4l2Vbi) -> VlcResult<()> {
    vbi.close()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::collections::VecDeque;
    use std::rc::Rc;

    struct MockCapture {
        fd: i32,
        pulls: VecDeque<VlcResult<Option<Vec<VbiSliced>>>>,
        closed: Rc<Cell<bool>>,
    }

    impl VbiCapture for MockCapture {
        fn fd(&self) -> i32 {
            self.fd
        }

        fn pull_sliced(&mut self, timeout_us: i64) -> VlcResult<Option<Vec<VbiSliced>>> {
            assert_eq!(timeout_us, VBI_POLL_TIMEOUT_US);
            self.pulls.pop_front().unwrap_or(Ok(None))
        }

        fn close(&mut self) -> VlcResult<()> {
            self.closed.set(true);
            Ok(())
        }
    }

    struct MockBackend {
        fail_open: bool,
        fd: i32,
        pulls: VecDeque<VlcResult<Option<Vec<VbiSliced>>>>,
        closed: Rc<Cell<bool>>,
        last_open_params: Option<(String, u32, u32, i32, i32)>,
    }

    impl MockBackend {
        fn new(fd: i32, pulls: VecDeque<VlcResult<Option<Vec<VbiSliced>>>>) -> Self {
            Self {
                fail_open: false,
                fd,
                pulls,
                closed: Rc::new(Cell::new(false)),
                last_open_params: None,
            }
        }
    }

    impl VbiBackend for MockBackend {
        fn open_capture(
            &mut self,
            device: &str,
            buffers: u32,
            services: &mut u32,
            strict: i32,
            verbose: i32,
        ) -> VlcResult<Box<dyn VbiCapture>> {
            self.last_open_params = Some((device.to_string(), buffers, *services, strict, verbose));
            if self.fail_open {
                return Err(VlcError::Io("permission denied".to_string()));
            }
            Ok(Box::new(MockCapture {
                fd: self.fd,
                pulls: std::mem::take(&mut self.pulls),
                closed: Rc::clone(&self.closed),
            }))
        }
    }

    struct MockDemux {
        now: VlcTick,
        added_formats: Vec<VbiEsFormat>,
        skip_es_index: Option<usize>,
        sent_frames: Vec<(usize, VlcFrame)>,
        dbg_logs: Vec<String>,
        err_logs: Vec<String>,
    }

    impl MockDemux {
        fn new(now: VlcTick) -> Self {
            Self {
                now,
                added_formats: Vec::new(),
                skip_es_index: None,
                sent_frames: Vec::new(),
                dbg_logs: Vec::new(),
                err_logs: Vec::new(),
            }
        }
    }

    impl VbiDemuxContext for MockDemux {
        fn es_out_add(&mut self, fmt: &VbiEsFormat) -> Option<usize> {
            let idx = self.added_formats.len();
            self.added_formats.push(fmt.clone());
            if self.skip_es_index == Some(idx) {
                None
            } else {
                Some(idx + 100)
            }
        }

        fn es_out_send(&mut self, es_id: usize, frame: VlcFrame) -> VlcResult<()> {
            self.sent_frames.push((es_id, frame));
            Ok(())
        }

        fn tick_now(&self) -> VlcTick {
            self.now
        }

        fn msg_dbg(&mut self, message: &str) {
            self.dbg_logs.push(message.to_string());
        }

        fn msg_err(&mut self, message: &str) {
            self.err_logs.push(message.to_string());
        }
    }

    #[test]
    fn test_cc_fourcc_and_es_formats() {
        assert_eq!(VBI_NUM_CC_STREAMS, 4);
        assert_eq!(cc_fourcc(0).unwrap(), VlcFourcc::from_bytes(*b"cc1 "));
        assert_eq!(cc_fourcc(1).unwrap(), VlcFourcc::from_bytes(*b"cc2 "));
        assert_eq!(cc_fourcc(2).unwrap(), VlcFourcc::from_bytes(*b"cc3 "));
        assert_eq!(cc_fourcc(3).unwrap(), VlcFourcc::from_bytes(*b"cc4 "));
        assert!(cc_fourcc(4).is_err());

        let formats = build_cc_es_formats();
        assert_eq!(formats.len(), 4);
        for (i, fmt) in formats.iter().enumerate() {
            assert_eq!(fmt.category, EsCategory::Spu);
            assert_eq!(fmt.description, format!("Closed captions {}", i + 1));
        }
    }

    #[test]
    fn test_pack_sliced_lines() {
        assert_eq!(pack_sliced_lines(&[]), None);

        let lines = vec![
            VbiSliced::new(VBI_SLICED_CAPTION_525_F1, 21, [0x14, 0x20]),
            VbiSliced::new(VBI_SLICED_CAPTION_525_F2, 284, [0x94, 0xae]),
        ];
        let packed = pack_sliced_lines(&lines).expect("non-empty sliced lines should pack");
        assert_eq!(packed, vec![0, 0x14, 0x20, 1, 0x94, 0xae]);

        let many: Vec<VbiSliced> = (0..260)
            .map(|i| VbiSliced::new(VBI_SLICED_CAPTION_525_F1, i, [0x80, 0x80]))
            .collect();
        let packed_many = pack_sliced_lines(&many).expect("260 lines should pack");
        assert_eq!(packed_many.len(), 260 * 3);
        assert_eq!(packed_many[256 * 3], 0);
        assert_eq!(packed_many[257 * 3], 1);
    }

    #[test]
    fn test_open_grab_and_close_vbi_lifecycle() {
        let pulls = VecDeque::from([
            // First pull happens inside OpenVBI (STREAMON trigger).
            Ok(None),
            // Second pull returns 2 sliced caption lines.
            Ok(Some(vec![
                VbiSliced::new(VBI_SLICED_CAPTION_525_F1, 21, [0x14, 0x2c]),
                VbiSliced::new(VBI_SLICED_CAPTION_525_F2, 284, [0x14, 0x2f]),
            ])),
            // Third pull returns nothing available.
            Ok(None),
            // Fourth pull returns a read error.
            Err(VlcError::Io("EIO".to_string())),
        ]);

        let mut backend = MockBackend::new(42, pulls);
        let closed_flag = Rc::clone(&backend.closed);
        let mut demux = MockDemux::new(VLC_TICK_0 + 123_456);

        let mut vbi = open_vbi(&mut backend, &mut demux, "/dev/vbi0").expect("OpenVBI should succeed");
        assert_eq!(
            backend.last_open_params,
            Some((
                "/dev/vbi0".to_string(),
                VBI_CAPTURE_BUFFERS,
                VBI_SLICED_CAPTION_525,
                VBI_CAPTURE_STRICT,
                VBI_CAPTURE_VERBOSE,
            ))
        );
        assert_eq!(get_fd_vbi(&vbi), 42);
        assert_eq!(demux.added_formats.len(), VBI_NUM_CC_STREAMS);
        assert_eq!(demux.dbg_logs.len(), VBI_NUM_CC_STREAMS);
        assert!(demux.sent_frames.is_empty());

        // Grab valid data -> duplicated to all 4 CC streams.
        grab_vbi(&mut demux, &mut vbi);
        assert_eq!(demux.sent_frames.len(), VBI_NUM_CC_STREAMS);
        for (i, (es_id, frame)) in demux.sent_frames.iter().enumerate() {
            assert_eq!(*es_id, 100 + i);
            assert_eq!(frame.pts, VLC_TICK_0 + 123_456);
            assert_eq!(frame.data, vec![0, 0x14, 0x2c, 1, 0x14, 0x2f]);
        }

        // Grab with nothing available -> no extra frames or errors.
        grab_vbi(&mut demux, &mut vbi);
        assert_eq!(demux.sent_frames.len(), VBI_NUM_CC_STREAMS);
        assert!(demux.err_logs.is_empty());

        // Grab on error -> logs error, does not panic or emit frames.
        grab_vbi(&mut demux, &mut vbi);
        assert_eq!(demux.err_logs.len(), 1);
        assert!(demux.err_logs[0].contains("error reading VBI"));

        close_vbi(vbi).expect("CloseVBI should succeed");
        assert!(closed_flag.get());
    }

    #[test]
    fn test_open_error_and_partial_es_slots() {
        let mut failing_backend = MockBackend::new(-1, VecDeque::new());
        failing_backend.fail_open = true;
        let mut demux = MockDemux::new(VLC_TICK_0);

        let err = open_vbi(&mut failing_backend, &mut demux, "/dev/vbi99").unwrap_err();
        assert!(matches!(err, VlcError::Io(_)));
        assert_eq!(demux.err_logs.len(), 1);
        assert!(demux.err_logs[0].contains("/dev/vbi99"));
        assert!(demux.added_formats.is_empty());

        let pulls = VecDeque::from([
            Ok(None),
            Ok(Some(vec![VbiSliced::new(VBI_SLICED_CAPTION_525_F1, 21, [0x41, 0x42])])),
        ]);
        let mut backend = MockBackend::new(7, pulls);
        let mut partial_demux = MockDemux::new(VLC_TICK_0 + 500);
        partial_demux.skip_es_index = Some(2);

        let mut vbi = open_vbi(&mut backend, &mut partial_demux, "/dev/vbi1").unwrap();
        assert_eq!(vbi.es_streams(), &[Some(100), Some(101), None, Some(103)]);

        grab_vbi(&mut partial_demux, &mut vbi);
        assert_eq!(partial_demux.sent_frames.len(), 3);
        let sent_ids: Vec<usize> = partial_demux.sent_frames.iter().map(|(id, _)| *id).collect();
        assert_eq!(sent_ids, vec![100, 101, 103]);

        assert_eq!(vbi.close(), Ok(()));
        assert_eq!(vbi.get_fd(), -1);
    }
}
