//! Pure-Rust port of `videolan/vlc` `modules/mux/webvtt.c` (muxer for raw WebVTT).
//!
//! Upstream provenance:
//! - File: `modules/mux/webvtt.c` (with cue/box definitions from
//!   `modules/codec/webvtt/webvtt.h` and `modules/demux/mp4/minibox.h`)
//! - Copyright (C) 2017, 2024 VideoLabs, VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::VecDeque;
use std::fmt::Write as _;

use crate::prelude::*;

/// FourCC for WebVTT subtitle codec (`VLC_CODEC_WEBVTT` = `'w','v','t','t'`).
pub const VLC_CODEC_WEBVTT: VlcFourcc = VlcFourcc::from_bytes(*b"wvtt");

/// FourCC for plain text subtitle codec (`VLC_CODEC_TEXT` = `'T','E','X','T'`).
pub const VLC_CODEC_TEXT: VlcFourcc = VlcFourcc::from_bytes(*b"TEXT");

/// ISOBMFF WebVTT box FourCC constants from `modules/codec/webvtt/webvtt.h`.
pub const ATOM_IDEN: VlcFourcc = VlcFourcc::from_bytes(*b"iden");
pub const ATOM_PAYL: VlcFourcc = VlcFourcc::from_bytes(*b"payl");
pub const ATOM_STTG: VlcFourcc = VlcFourcc::from_bytes(*b"sttg");
pub const ATOM_VTTC: VlcFourcc = VlcFourcc::from_bytes(*b"vttc");
pub const ATOM_VTTE: VlcFourcc = VlcFourcc::from_bytes(*b"vtte");
pub const ATOM_VTTX: VlcFourcc = VlcFourcc::from_bytes(*b"vttx");

/// Frame flag marking header blocks (`VLC_FRAME_FLAG_HEADER` / `BLOCK_FLAG_HEADER`).
pub const BLOCK_FLAG_HEADER: u32 = 0x0020;

/// Parsed or intermediate WebVTT cue (`webvtt_cue_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WebvttCue {
    pub start: VlcTick,
    pub stop: VlcTick,
    pub id: Option<String>,
    pub text: Option<String>,
    pub attrs: Option<String>,
}

impl WebvttCue {
    /// Resets the cue to its empty default state (`webvtt_cue_Init` / `webvtt_cue_Clean`).
    pub fn clear(&mut self) {
        self.start = 0;
        self.stop = 0;
        self.id = None;
        self.text = None;
        self.attrs = None;
    }
}

/// Single parsed MP4/ISOBMFF box yielded by [`Mp4BoxIterator`].
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Mp4Box<'a> {
    pub box_type: VlcFourcc,
    pub payload: &'a [u8],
}

/// Minimal MP4 box iterator (`mp4_box_iterator_t` from `modules/demux/mp4/minibox.h`).
#[derive(Debug, Clone)]
pub struct Mp4BoxIterator<'a> {
    remaining: &'a [u8],
}

impl<'a> Mp4BoxIterator<'a> {
    /// Initializes an iterator over `data` (`mp4_box_iterator_Init`).
    pub const fn new(data: &'a [u8]) -> Self {
        Self { remaining: data }
    }
}

impl<'a> Iterator for Mp4BoxIterator<'a> {
    type Item = Mp4Box<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining.len() <= 8 {
            return None;
        }
        let size = u32::from_be_bytes([
            self.remaining[0],
            self.remaining[1],
            self.remaining[2],
            self.remaining[3],
        ]) as usize;
        let box_type = VlcFourcc::from_bytes([
            self.remaining[4],
            self.remaining[5],
            self.remaining[6],
            self.remaining[7],
        ]);
        if size >= 8 && size <= self.remaining.len() {
            let payload = &self.remaining[8..size];
            self.remaining = &self.remaining[size..];
            Some(Mp4Box { box_type, payload })
        } else {
            None
        }
    }
}

/// Formats a `VlcTick` timestamp as `HH:MM:SS.mmm` (`OutputTime`).
pub fn write_webvtt_time(out: &mut String, time: VlcTick) {
    let secs = sec_from_vlc_tick(time);
    let hours = secs / 3600;
    let mins = (secs % 3600) / 60;
    let rem_secs = secs % 60;
    let millis = (time % CLOCK_FREQ) / 1000;
    let _ = write!(out, "{hours:02}:{mins:02}:{rem_secs:02}.{millis:03}");
}

/// Convenience wrapper returning a formatted `HH:MM:SS.mmm` timestamp string.
pub fn format_webvtt_time(time: VlcTick) -> String {
    let mut out = String::with_capacity(16);
    write_webvtt_time(&mut out, time);
    out
}

/// Formats a [`WebvttCue`] into a raw WebVTT output [`VlcFrame`] (`FormatCue`).
pub fn format_cue(cue: &WebvttCue) -> VlcResult<VlcFrame> {
    let mut out = String::new();
    if let Some(id) = &cue.id {
        let _ = writeln!(out, "{id}");
    }

    write_webvtt_time(&mut out, cue.start);
    out.push_str(" --> ");
    write_webvtt_time(&mut out, cue.stop);

    if let Some(attrs) = &cue.attrs {
        let _ = writeln!(out, " {attrs}");
    } else {
        out.push('\n');
    }

    let text = cue.text.as_deref().unwrap_or("");
    let _ = write!(out, "{text}\n\n");

    let duration = cue.stop.wrapping_sub(cue.start);
    let mut frame = VlcFrame::new(out.into_bytes());
    frame.length = duration;
    frame.pts = duration;
    frame.dts = duration;
    Ok(frame)
}

/// Mirrors C `strndup((const char *)bytes.as_ptr(), bytes.len())` by stopping at
/// the first NUL byte if present and decoding UTF-8 lossily.
fn strndup_bytes(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

/// Unpacks an ISOBMFF `vttc`/`vttx` cue payload into `out` (`UnpackISOBMFF`).
pub fn unpack_isobmff(packed: &[u8], out: &mut WebvttCue) {
    for outer in Mp4BoxIterator::new(packed) {
        if outer.box_type != ATOM_VTTC && outer.box_type != ATOM_VTTX {
            continue;
        }
        for inner in Mp4BoxIterator::new(outer.payload) {
            match inner.box_type {
                ATOM_IDEN => {
                    if out.id.is_none() {
                        out.id = Some(strndup_bytes(inner.payload));
                    }
                }
                ATOM_STTG => {
                    let sttg = strndup_bytes(inner.payload);
                    match &mut out.attrs {
                        Some(existing) => {
                            existing.push(' ');
                            existing.push_str(&sttg);
                        }
                        None => {
                            out.attrs = Some(sttg);
                        }
                    }
                }
                ATOM_PAYL => {
                    if out.text.is_none() {
                        out.text = Some(strndup_bytes(inner.payload));
                    }
                }
                _ => {}
            }
        }
    }
}

/// Muxer control queries (`sout_mux_query_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MuxControlQuery {
    /// `MUX_CAN_ADD_STREAM_WHILE_MUXING`
    CanAddStreamWhileMuxing,
    /// `MUX_GET_MIME`
    GetMime,
}

/// Response to a [`MuxControlQuery`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MuxControlReply {
    Bool(bool),
    Mime(String),
}

/// Stream format metadata carried by a muxer input (`es_format_t` subset).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebvttInputFormat {
    pub codec: VlcFourcc,
    pub extra: Vec<u8>,
}

impl WebvttInputFormat {
    pub fn new(codec: VlcFourcc, extra: Vec<u8>) -> Self {
        Self { codec, extra }
    }
}

/// Muxer input stream (`sout_input_t`).
#[derive(Debug, Clone)]
pub struct WebvttMuxInput {
    pub id: usize,
    pub fmt: WebvttInputFormat,
    pub fifo: VecDeque<VlcFrame>,
}

impl WebvttMuxInput {
    /// Creates a new muxer input stream with an empty FIFO.
    pub fn new(id: usize, codec: VlcFourcc, extra: Vec<u8>) -> Self {
        Self {
            id,
            fmt: WebvttInputFormat::new(codec, extra),
            fifo: VecDeque::new(),
        }
    }

    /// Pushes a frame onto the input FIFO.
    pub fn push_frame(&mut self, frame: VlcFrame) {
        self.fifo.push_back(frame);
    }
}

/// Sink abstraction mirroring `sout_AccessOutWrite`.
pub trait SoutAccessOut {
    fn write(&mut self, frame: VlcFrame) -> VlcResult<usize>;
}

impl SoutAccessOut for Vec<VlcFrame> {
    fn write(&mut self, frame: VlcFrame) -> VlcResult<usize> {
        let len = frame.data.len();
        self.push(frame);
        Ok(len)
    }
}

impl SoutAccessOut for Vec<u8> {
    fn write(&mut self, frame: VlcFrame) -> VlcResult<usize> {
        let len = frame.data.len();
        self.extend_from_slice(&frame.data);
        Ok(len)
    }
}

/// Raw WebVTT stream-output muxer (`sout_mux_t` + `sout_mux_sys_t`).
#[derive(Debug, Clone, Default)]
pub struct WebvttMuxer {
    header_done: bool,
    input: Option<WebvttMuxInput>,
}

impl WebvttMuxer {
    /// Opens a new WebVTT muxer instance (`webvtt_OpenMuxer`).
    pub fn open() -> Self {
        Self {
            header_done: false,
            input: None,
        }
    }

    /// Closes the WebVTT muxer instance (`webvtt_CloseMuxer`).
    pub fn close(self) {}

    /// Returns whether the WebVTT file header has already been emitted.
    pub const fn header_done(&self) -> bool {
        self.header_done
    }

    /// Returns a reference to the attached input stream, if any.
    pub const fn input(&self) -> Option<&WebvttMuxInput> {
        self.input.as_ref()
    }

    /// Returns a mutable reference to the attached input stream, if any.
    pub fn input_mut(&mut self) -> Option<&mut WebvttMuxInput> {
        self.input.as_mut()
    }

    /// Handles muxer control queries (`Control`).
    pub fn control(&self, query: MuxControlQuery) -> VlcResult<MuxControlReply> {
        match query {
            MuxControlQuery::CanAddStreamWhileMuxing => Ok(MuxControlReply::Bool(false)),
            MuxControlQuery::GetMime => {
                Err(VlcError::Unsupported("MUX_GET_MIME not supported".to_owned()))
            }
        }
    }

    /// Attaches an elementary stream to the muxer (`AddStream`).
    ///
    /// Accepts at most one stream, and only `VLC_CODEC_WEBVTT` or `VLC_CODEC_TEXT`.
    pub fn add_stream(&mut self, input: WebvttMuxInput) -> VlcResult<()> {
        if (input.fmt.codec != VLC_CODEC_WEBVTT && input.fmt.codec != VLC_CODEC_TEXT)
            || self.input.is_some()
        {
            return Err(VlcError::Unsupported(
                "stream codec unsupported or input already attached".to_owned(),
            ));
        }
        self.input = Some(input);
        Ok(())
    }

    /// Detaches the elementary stream matching `input_id` (`DelStream`).
    pub fn del_stream(&mut self, input_id: usize) {
        if self.input.as_ref().is_some_and(|inp| inp.id == input_id) {
            self.input = None;
        }
    }

    /// Muxes all queued frames from the attached stream into `access` (`Mux`).
    pub fn mux(&mut self, access: &mut dyn SoutAccessOut) -> VlcResult<()> {
        let Some(input) = self.input.as_mut() else {
            return Ok(());
        };

        if !self.header_done {
            let header_bytes =
                if input.fmt.extra.len() > 8 && input.fmt.extra.starts_with(b"WEBVTT") {
                    let mut buf = Vec::with_capacity(input.fmt.extra.len() + 2);
                    buf.extend_from_slice(&input.fmt.extra);
                    buf.push(b'\n');
                    buf.push(b'\n');
                    buf
                } else {
                    b"WEBVTT\n\n".to_vec()
                };

            let mut header = VlcFrame::new(header_bytes);
            header.flags |= BLOCK_FLAG_HEADER;
            access.write(header)?;
            self.header_done = true;
        }

        let mut pending = std::mem::take(&mut input.fifo);
        while let Some(frame) = pending.pop_front() {
            // Ephemer subtitles stop being displayed at the next SPU display time.
            // Delay if subsequent SPU aren't available yet.
            let is_ephemer = frame.length == VLC_TICK_INVALID;
            if is_ephemer && pending.is_empty() {
                input.fifo.push_back(frame);
                break;
            }

            let mut cue = WebvttCue::default();
            if input.fmt.codec != VLC_CODEC_WEBVTT {
                cue.text = Some(strndup_bytes(&frame.data));
            } else {
                unpack_isobmff(&frame.data, &mut cue);
            }

            if cue.text.is_none() {
                return Err(VlcError::NoMem);
            }

            cue.start = frame.pts.wrapping_sub(VLC_TICK_0);
            cue.stop = if is_ephemer {
                pending
                    .front()
                    .map(|next| next.pts.wrapping_sub(VLC_TICK_0))
                    .unwrap_or(cue.start)
            } else {
                cue.start.wrapping_add(frame.length)
            };

            let to_write = format_cue(&cue)?;
            if access.write(to_write).is_err() {
                return Err(VlcError::Generic("sout_AccessOutWrite failed".to_owned()));
            }
        }

        Ok(())
    }
}

/// C-style entry-point alias matching `webvtt_OpenMuxer`.
pub fn webvtt_open_muxer() -> WebvttMuxer {
    WebvttMuxer::open()
}

/// C-style entry-point alias matching `webvtt_CloseMuxer`.
pub fn webvtt_close_muxer(muxer: WebvttMuxer) {
    muxer.close();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_box(fourcc: VlcFourcc, payload: &[u8]) -> Vec<u8> {
        let size = (8 + payload.len()) as u32;
        let mut out = Vec::with_capacity(size as usize);
        out.extend_from_slice(&size.to_be_bytes());
        out.extend_from_slice(&fourcc.to_bytes());
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn format_timestamp_and_cue() {
        let t = vlc_tick_from_sec(3723) + vlc_tick_from_ms(45);
        assert_eq!(format_webvtt_time(t), "01:02:03.045");

        let cue = WebvttCue {
            start: vlc_tick_from_sec(1),
            stop: vlc_tick_from_sec(4) + vlc_tick_from_ms(500),
            id: Some("cue-1".to_owned()),
            text: Some("Hello\nWorld".to_owned()),
            attrs: Some("align:start line:0".to_owned()),
        };
        let frame = format_cue(&cue).expect("cue formats cleanly");
        let text = std::str::from_utf8(&frame.data).unwrap();
        assert_eq!(
            text,
            "cue-1\n00:00:01.000 --> 00:00:04.500 align:start line:0\nHello\nWorld\n\n"
        );
        assert_eq!(frame.length, vlc_tick_from_ms(3500));
        assert_eq!(frame.pts, vlc_tick_from_ms(3500));
        assert_eq!(frame.dts, vlc_tick_from_ms(3500));
    }

    #[test]
    fn unpack_isobmff_vttc_boxes() {
        let mut inner = Vec::new();
        inner.extend_from_slice(&make_box(ATOM_IDEN, b"42"));
        inner.extend_from_slice(&make_box(ATOM_STTG, b"position:50%"));
        inner.extend_from_slice(&make_box(ATOM_STTG, b"align:middle"));
        inner.extend_from_slice(&make_box(ATOM_PAYL, b"Line one"));
        let mut packed = make_box(ATOM_VTTE, b"");
        packed.extend_from_slice(&make_box(ATOM_VTTC, &inner));

        let mut cue = WebvttCue::default();
        unpack_isobmff(&packed, &mut cue);
        assert_eq!(cue.id.as_deref(), Some("42"));
        assert_eq!(cue.attrs.as_deref(), Some("position:50% align:middle"));
        assert_eq!(cue.text.as_deref(), Some("Line one"));
    }

    #[test]
    fn muxer_stream_control_and_text_ephemer_delay() {
        let mut mux = webvtt_open_muxer();
        assert_eq!(
            mux.control(MuxControlQuery::CanAddStreamWhileMuxing),
            Ok(MuxControlReply::Bool(false))
        );
        assert!(mux.control(MuxControlQuery::GetMime).is_err());

        let bad = WebvttMuxInput::new(1, VlcFourcc::from_bytes(*b"subt"), Vec::new());
        assert!(matches!(mux.add_stream(bad), Err(VlcError::Unsupported(_))));

        let mut inp = WebvttMuxInput::new(2, VLC_CODEC_TEXT, Vec::new());
        let mut f1 = VlcFrame::new(b"First".to_vec());
        f1.pts = VLC_TICK_0 + vlc_tick_from_sec(2);
        f1.length = VLC_TICK_INVALID; // ephemer: wait for next frame
        inp.push_frame(f1);

        mux.add_stream(inp).expect("TEXT stream accepted");
        // Duplicate add_stream must be rejected.
        let dup = WebvttMuxInput::new(3, VLC_CODEC_WEBVTT, Vec::new());
        assert!(mux.add_stream(dup).is_err());

        let mut out_frames: Vec<VlcFrame> = Vec::new();
        mux.mux(&mut out_frames).expect("header written, ephemer queued");
        assert!(mux.header_done());
        assert_eq!(out_frames.len(), 1);
        assert_eq!(out_frames[0].flags & BLOCK_FLAG_HEADER, BLOCK_FLAG_HEADER);
        assert_eq!(out_frames[0].data, b"WEBVTT\n\n");
        assert_eq!(mux.input().unwrap().fifo.len(), 1);

        // Push second frame so the ephemer first frame can resolve its stop time.
        let mut f2 = VlcFrame::new(b"Second".to_vec());
        f2.pts = VLC_TICK_0 + vlc_tick_from_sec(5);
        f2.length = vlc_tick_from_sec(3);
        mux.input_mut().unwrap().push_frame(f2);

        let mut out_bytes = Vec::new();
        mux.mux(&mut out_bytes).expect("both cues muxed");
        let rendered = std::str::from_utf8(&out_bytes).unwrap();
        assert_eq!(
            rendered,
            "00:00:02.000 --> 00:00:05.000\nFirst\n\n00:00:05.000 --> 00:00:08.000\nSecond\n\n"
        );

        mux.del_stream(2);
        assert!(mux.input().is_none());
        webvtt_close_muxer(mux);
    }

    #[test]
    fn muxer_preserves_webvtt_extradata_header() {
        let mut mux = WebvttMuxer::open();
        let extra = b"WEBVTT - Title\nSTYLE\n::cue { color: white; }".to_vec();
        let mut inp = WebvttMuxInput::new(0, VLC_CODEC_WEBVTT, extra.clone());

        let mut payload = Vec::new();
        payload.extend_from_slice(&make_box(ATOM_PAYL, b"Caption"));
        let mut f = VlcFrame::new(make_box(ATOM_VTTX, &payload));
        f.pts = VLC_TICK_0 + vlc_tick_from_ms(250);
        f.length = vlc_tick_from_ms(750);
        inp.push_frame(f);

        mux.add_stream(inp).unwrap();
        let mut out = Vec::new();
        mux.mux(&mut out).unwrap();

        let rendered = std::str::from_utf8(&out).unwrap();
        let expected_header = format!("{}\n\n", std::str::from_utf8(&extra).unwrap());
        assert!(rendered.starts_with(&expected_header));
        assert!(rendered.ends_with("00:00:00.250 --> 00:00:01.000\nCaption\n\n"));
    }
}
