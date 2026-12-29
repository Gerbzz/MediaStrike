//! Port of `src/stream_output/stream_output.h` from `videolan/vlc` — internal stream output interface.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2002-2005 VLC authors and VideoLAN
//! - Authors: Christophe Massiot, Laurent Aimar, Eric Petit, Jean-Paul Saman
//! - Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use crate::prelude::*;
use std::fmt;

/// Frame flag indicating a timeline discontinuity (`VLC_FRAME_FLAG_DISCONTINUITY`).
///
/// Applied by `sout_InputSendBuffer` to the first frame sent after `sout_InputFlush`.
pub const VLC_FRAME_FLAG_DISCONTINUITY: u32 = 0x0001;

/// Maximum number of entries in a video/SPU palette (`VIDEO_PALETTE_COLORS_MAX`).
pub const VIDEO_PALETTE_COLORS_MAX: usize = 256;

/// Standard CLUT entry count (`VIDEO_PALETTE_CLUT_COUNT`).
pub const VIDEO_PALETTE_CLUT_COUNT: usize = 16;

/// 4-byte RGBA/YUVA palette table (`video_palette_t`).
#[derive(Clone, Eq, PartialEq)]
pub struct VideoPalette {
    /// Number of active palette entries (`i_entries`, `0..=VIDEO_PALETTE_COLORS_MAX`).
    pub entries: usize,
    /// Palette colors (`palette[VIDEO_PALETTE_COLORS_MAX][4]`).
    pub palette: [[u8; 4]; VIDEO_PALETTE_COLORS_MAX],
}

impl Default for VideoPalette {
    fn default() -> Self {
        Self {
            entries: 0,
            palette: [[0u8; 4]; VIDEO_PALETTE_COLORS_MAX],
        }
    }
}

impl fmt::Debug for VideoPalette {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let active = self.entries.min(VIDEO_PALETTE_COLORS_MAX);
        f.debug_struct("VideoPalette")
            .field("entries", &self.entries)
            .field("active_colors", &&self.palette[..active])
            .finish()
    }
}

/// C type alias for [`VideoPalette`].
pub type video_palette_t = VideoPalette;

/// Subpicture highlight rectangle and palette (`vlc_spu_highlight_t`).
///
/// Passed as the payload for `SOUT_INPUT_SET_SPU_HIGHLIGHT` / `SOUT_STREAM_ID_SPU_HIGHLIGHT`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcSpuHighlight {
    pub x_start: i32,
    pub x_end: i32,
    pub y_start: i32,
    pub y_end: i32,
    pub palette: VideoPalette,
}

/// C type alias for [`VlcSpuHighlight`].
pub type vlc_spu_highlight_t = VlcSpuHighlight;

/// Stream output input control query codes (`enum sout_input_query_e`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum sout_input_query_e {
    /// Set subpicture highlight (`arg1 = const vlc_spu_highlight_t *`, can fail).
    SOUT_INPUT_SET_SPU_HIGHLIGHT = 0,
}

/// Type-safe stream output input control request mirroring `sout_input_query_e`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SoutInputQuery {
    /// Set SPU highlight region and palette (`SOUT_INPUT_SET_SPU_HIGHLIGHT`).
    SetSpuHighlight(VlcSpuHighlight),
}

impl SoutInputQuery {
    /// Returns the upstream `sout_input_query_e` discriminant for this query.
    pub const fn query_code(&self) -> sout_input_query_e {
        match self {
            Self::SetSpuHighlight(_) => sout_input_query_e::SOUT_INPUT_SET_SPU_HIGHLIGHT,
        }
    }
}

/// Stream output control query codes (`enum sout_stream_query_e` in `vlc_sout.h`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum sout_stream_query_e {
    /// Query whether optional substreams such as closed captions are wanted.
    SOUT_STREAM_WANTS_SUBSTREAMS = 0,
    /// Signal the currently selected subtitle highlight to the stream output.
    SOUT_STREAM_ID_SPU_HIGHLIGHT = 1,
    /// Query whether the stream output is paced synchronously by the input clock.
    SOUT_STREAM_IS_SYNCHRONOUS = 2,
}

/// Elementary stream format descriptor passed to `sout_InputNew` (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoutEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub priority: i32,
    pub bitrate: u32,
    pub extra: Vec<u8>,
}

impl Default for SoutEsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Unknown,
            codec: VlcFourcc(0),
            id: -1,
            group: -1,
            priority: 0,
            bitrate: 0,
            extra: Vec::new(),
        }
    }
}

impl SoutEsFormat {
    /// Creates an elementary stream format descriptor for the given category and codec.
    pub fn new(category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            category,
            codec,
            ..Self::default()
        }
    }
}

/// C type alias for [`SoutEsFormat`].
pub type es_format_t = SoutEsFormat;

/// Opaque stream-output elementary stream handle returned by `sout_StreamIdAdd`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct SoutStreamId(pub u64);

/// Typed control command dispatched through [`SoutStreamOps::control`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SoutStreamControl<'a> {
    /// `SOUT_STREAM_WANTS_SUBSTREAMS` (`bool *`).
    WantsSubstreams,
    /// `SOUT_STREAM_ID_SPU_HIGHLIGHT` (`void *id, const vlc_spu_highlight_t *`).
    IdSpuHighlight {
        id: SoutStreamId,
        highlight: &'a VlcSpuHighlight,
    },
    /// `SOUT_STREAM_IS_SYNCHRONOUS` (`bool *`).
    IsSynchronous,
}

impl SoutStreamControl<'_> {
    /// Returns the upstream `sout_stream_query_e` code for this command.
    pub const fn query_code(&self) -> sout_stream_query_e {
        match self {
            Self::WantsSubstreams => sout_stream_query_e::SOUT_STREAM_WANTS_SUBSTREAMS,
            Self::IdSpuHighlight { .. } => sout_stream_query_e::SOUT_STREAM_ID_SPU_HIGHLIGHT,
            Self::IsSynchronous => sout_stream_query_e::SOUT_STREAM_IS_SYNCHRONOUS,
        }
    }
}

/// Typed reply from [`SoutStreamOps::control`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SoutStreamControlReply {
    Bool(bool),
    Ack,
}

/// Stream output operations table mirroring `struct sout_stream_operations`.
pub trait SoutStreamOps: Send {
    /// Add an elementary stream to the stream output (`add` callback).
    fn add(&mut self, fmt: &SoutEsFormat, es_id: &str) -> VlcResult<SoutStreamId>;

    /// Remove an elementary stream from the stream output (`del` callback).
    fn del(&mut self, id: SoutStreamId);

    /// Send a single frame to the stream output (`send` callback).
    fn send(&mut self, id: SoutStreamId, frame: VlcFrame) -> VlcResult<()>;

    /// Optional stream control handler (`control` callback).
    fn control(&mut self, _cmd: SoutStreamControl<'_>) -> VlcResult<SoutStreamControlReply> {
        Err(VlcError::Generic("unsupported sout stream control".into()))
    }

    /// Optional flush handler for an elementary stream (`flush` callback).
    fn flush(&mut self, _id: SoutStreamId) {}

    /// Optional PCR update handler (`set_pcr` callback).
    fn set_pcr(&mut self, _pcr: VlcTick) {}
}

/// Stream output instance (`sout_stream_t`).
pub struct SoutStream {
    pub name: String,
    pub chain: String,
    ops: Box<dyn SoutStreamOps>,
}

/// C type alias for [`SoutStream`].
pub type sout_stream_t = SoutStream;

impl fmt::Debug for SoutStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SoutStream")
            .field("name", &self.name)
            .field("chain", &self.chain)
            .finish_non_exhaustive()
    }
}

impl SoutStream {
    /// Creates a stream output instance from a module name, chain config, and operations impl.
    pub fn new(
        name: impl Into<String>,
        chain: impl Into<String>,
        ops: Box<dyn SoutStreamOps>,
    ) -> Self {
        Self {
            name: name.into(),
            chain: chain.into(),
            ops,
        }
    }

    /// Mirrors `sout_StreamIdAdd`.
    pub fn id_add(&mut self, fmt: &SoutEsFormat, es_id: &str) -> VlcResult<SoutStreamId> {
        self.ops.add(fmt, es_id)
    }

    /// Mirrors `sout_StreamIdDel`.
    pub fn id_del(&mut self, id: SoutStreamId) {
        self.ops.del(id);
    }

    /// Mirrors `sout_StreamIdSend`.
    pub fn id_send(&mut self, id: SoutStreamId, frame: VlcFrame) -> VlcResult<()> {
        self.ops.send(id, frame)
    }

    /// Mirrors `sout_StreamControlVa` / `sout_StreamControl`.
    pub fn control(&mut self, cmd: SoutStreamControl<'_>) -> VlcResult<SoutStreamControlReply> {
        self.ops.control(cmd)
    }

    /// Mirrors `sout_StreamFlush`.
    pub fn flush(&mut self, id: SoutStreamId) {
        self.ops.flush(id);
    }

    /// Mirrors `sout_StreamSetPCR`.
    pub fn set_pcr(&mut self, pcr: VlcTick) {
        self.ops.set_pcr(pcr);
    }

    /// Mirrors `sout_StreamIsSynchronous` (defaults to `false` if unsupported).
    pub fn is_synchronous(&mut self) -> bool {
        matches!(
            self.control(SoutStreamControl::IsSynchronous),
            Ok(SoutStreamControlReply::Bool(true))
        )
    }

    /// Queries `SOUT_STREAM_WANTS_SUBSTREAMS` (defaults to `false` if unsupported).
    pub fn wants_substreams(&mut self) -> bool {
        matches!(
            self.control(SoutStreamControl::WantsSubstreams),
            Ok(SoutStreamControlReply::Bool(true))
        )
    }
}

/// Packetizer input handle bound to a [`SoutStream`] (`sout_packetizer_input_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SoutPacketizerInput {
    id: SoutStreamId,
    flushed: bool,
}

/// C type alias for [`SoutPacketizerInput`].
pub type sout_packetizer_input_t = SoutPacketizerInput;

impl SoutPacketizerInput {
    /// Returns the underlying stream-output ES identifier (`p_input->id`).
    pub const fn id(&self) -> SoutStreamId {
        self.id
    }

    /// Returns whether the input was flushed since the last sent frame (`p_input->b_flushed`).
    pub const fn is_flushed(&self) -> bool {
        self.flushed
    }
}

/// Parsed generic MRL (`mrl_t` in `stream_output.c`) used when converting destination URLs.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
struct ParsedMrl<'a> {
    access: &'a str,
    way: &'a str,
    name: &'a str,
}

fn parse_mrl(mrl: &str) -> ParsedMrl<'_> {
    let bytes = mrl.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b':' => break,
            b'{' => {
                i += 1;
                while i < bytes.len() && bytes[i] != b'}' {
                    i += 1;
                }
                if i < bytes.len() {
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }

    // Match Windows/OS2 single-character drive letter guard (`C:...`) in upstream `mrl_Parse`.
    let colon_idx = if i == 1 && cfg!(windows) {
        bytes.len()
    } else {
        i
    };

    if colon_idx >= bytes.len() {
        return ParsedMrl {
            access: "",
            way: "",
            name: mrl,
        };
    }

    let prefix = &mrl[..colon_idx];
    let mut rest = &mrl[colon_idx + 1..];
    if let Some(after_slashes) = rest.strip_prefix("//") {
        rest = after_slashes;
    }

    let (access, way) = if prefix.is_empty() {
        ("", "")
    } else if let Some(after_slash) = prefix.strip_prefix('/') {
        ("", after_slash)
    } else {
        let pbytes = prefix.as_bytes();
        let mut slash_idx = 0;
        while slash_idx < pbytes.len() {
            match pbytes[slash_idx] {
                b'/' => break,
                b'{' => {
                    slash_idx += 1;
                    while slash_idx < pbytes.len() && pbytes[slash_idx] != b'}' {
                        slash_idx += 1;
                    }
                    if slash_idx < pbytes.len() {
                        slash_idx += 1;
                    }
                }
                _ => slash_idx += 1,
            }
        }
        if slash_idx < pbytes.len() {
            (&prefix[..slash_idx], &prefix[slash_idx + 1..])
        } else {
            (prefix, "")
        }
    };

    ParsedMrl {
        access,
        way,
        name: rest,
    }
}

/// Converts a destination string (`#chain` or MRL `access[/mux]://dst`) into a sout chain string.
///
/// Matches `sout_NewInstance` / `sout_stream_url_to_chain` in `src/stream_output/stream_output.c`.
pub fn sout_parse_dest_chain(sout_display: bool, dest: &str) -> VlcResult<String> {
    if dest.is_empty() {
        return Err(VlcError::InvalidArg("sout destination must not be empty".into()));
    }

    if let Some(chain) = dest.strip_prefix('#') {
        return Ok(chain.to_string());
    }

    let mrl = parse_mrl(dest);
    let (is_rtp_proto, proto) = match mrl.access {
        "dccp" | "sctp" | "tcp" => (true, mrl.access),
        "rtp" => (true, "udp"),
        other => (false, other),
    };

    let base_chain = if is_rtp_proto {
        let (host, port) = if mrl.name.starts_with('[') {
            match mrl.name.find("]:") {
                Some(idx) => (&mrl.name[..=idx], Some(&mrl.name[idx + 2..])),
                None => (mrl.name, None),
            }
        } else {
            match mrl.name.find(':') {
                Some(idx) => (&mrl.name[..idx], Some(&mrl.name[idx + 1..])),
                None => (mrl.name, None),
            }
        };

        match port {
            Some(port_str) => format!(
                "rtp{{mux=\"{}\",proto=\"{}\",dst=\"{}\",port=\"{}\"}}",
                mrl.way, proto, host, port_str
            ),
            None => format!(
                "rtp{{mux=\"{}\",proto=\"{}\",dst=\"{}\"}}",
                mrl.way, proto, host
            ),
        }
    } else {
        format!(
            "standard{{mux=\"{}\",access=\"{}\",dst=\"{}\"}}",
            mrl.way, mrl.access, mrl.name
        )
    };

    if sout_display {
        Ok(format!("duplicate{{dst=display,dst={base_chain}}}"))
    } else {
        Ok(base_chain)
    }
}

/// Creates a new stream output instance (`sout_NewInstance`).
///
/// Resolves `dest` (either `#<chain>` or an MRL converted via `sout_parse_dest_chain`)
/// and constructs the [`SoutStream`] chain via the supplied `builder`.
pub fn sout_NewInstance<F>(sout_display: bool, dest: &str, builder: F) -> VlcResult<SoutStream>
where
    F: FnOnce(&str) -> VlcResult<SoutStream>,
{
    let chain = sout_parse_dest_chain(sout_display, dest)?;
    builder(&chain)
}

/// Attaches a new packetizer input for an elementary stream (`sout_InputNew`).
///
/// Rejects formats with a zero codec (`VlcFourcc(0)`) or empty `es_id`.
pub fn sout_InputNew(
    sout: &mut SoutStream,
    fmt: &SoutEsFormat,
    es_id: &str,
) -> VlcResult<SoutPacketizerInput> {
    if fmt.codec.0 == 0 {
        return Err(VlcError::InvalidArg("elementary stream codec must be non-zero".into()));
    }
    if es_id.is_empty() {
        return Err(VlcError::InvalidArg("elementary stream es_id must not be empty".into()));
    }

    let id = sout.id_add(fmt, es_id)?;
    Ok(SoutPacketizerInput { id, flushed: false })
}

/// Detaches and deletes a packetizer input from the stream output (`sout_InputDelete`).
pub fn sout_InputDelete(sout: &mut SoutStream, input: SoutPacketizerInput) -> VlcResult<()> {
    sout.id_del(input.id);
    Ok(())
}

/// Sends a frame/block through a packetizer input (`sout_InputSendBuffer`).
///
/// If the input was flushed prior to this call, marks the frame with
/// [`VLC_FRAME_FLAG_DISCONTINUITY`] and clears the flushed flag before forwarding.
pub fn sout_InputSendBuffer(
    sout: &mut SoutStream,
    input: &mut SoutPacketizerInput,
    mut frame: VlcFrame,
) -> VlcResult<()> {
    if input.flushed {
        frame.flags |= VLC_FRAME_FLAG_DISCONTINUITY;
        input.flushed = false;
    }
    sout.id_send(input.id, frame)
}

/// Sends a control query to a packetizer input (`sout_InputControl`).
pub fn sout_InputControl(
    sout: &mut SoutStream,
    input: &SoutPacketizerInput,
    query: SoutInputQuery,
) -> VlcResult<()> {
    match query {
        SoutInputQuery::SetSpuHighlight(highlight) => {
            sout.control(SoutStreamControl::IdSpuHighlight {
                id: input.id,
                highlight: &highlight,
            })?;
            Ok(())
        }
    }
}

/// Flushes buffered data for a packetizer input (`sout_InputFlush`).
///
/// Marks the input as flushed so the next frame sent via [`sout_InputSendBuffer`]
/// receives [`VLC_FRAME_FLAG_DISCONTINUITY`].
pub fn sout_InputFlush(sout: &mut SoutStream, input: &mut SoutPacketizerInput) {
    sout.flush(input.id);
    input.flushed = true;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct MockState {
        next_id: u64,
        added: Vec<(VlcFourcc, String)>,
        deleted: Vec<SoutStreamId>,
        sent: Vec<(SoutStreamId, VlcFrame)>,
        flushed: Vec<SoutStreamId>,
        highlights: Vec<(SoutStreamId, VlcSpuHighlight)>,
        synchronous: bool,
    }

    struct MockSoutOps {
        state: Arc<Mutex<MockState>>,
    }

    impl MockSoutOps {
        fn new() -> (Self, Arc<Mutex<MockState>>) {
            let state = Arc::new(Mutex::new(MockState {
                next_id: 1,
                synchronous: true,
                ..MockState::default()
            }));
            (
                Self {
                    state: Arc::clone(&state),
                },
                state,
            )
        }
    }

    impl SoutStreamOps for MockSoutOps {
        fn add(&mut self, fmt: &SoutEsFormat, es_id: &str) -> VlcResult<SoutStreamId> {
            let mut st = self.state.lock().unwrap();
            let id = SoutStreamId(st.next_id);
            st.next_id += 1;
            st.added.push((fmt.codec, es_id.to_string()));
            Ok(id)
        }

        fn del(&mut self, id: SoutStreamId) {
            self.state.lock().unwrap().deleted.push(id);
        }

        fn send(&mut self, id: SoutStreamId, frame: VlcFrame) -> VlcResult<()> {
            self.state.lock().unwrap().sent.push((id, frame));
            Ok(())
        }

        fn control(&mut self, cmd: SoutStreamControl<'_>) -> VlcResult<SoutStreamControlReply> {
            match cmd {
                SoutStreamControl::IdSpuHighlight { id, highlight } => {
                    self.state
                        .lock()
                        .unwrap()
                        .highlights
                        .push((id, highlight.clone()));
                    Ok(SoutStreamControlReply::Ack)
                }
                SoutStreamControl::IsSynchronous => {
                    let sync = self.state.lock().unwrap().synchronous;
                    Ok(SoutStreamControlReply::Bool(sync))
                }
                SoutStreamControl::WantsSubstreams => Ok(SoutStreamControlReply::Bool(false)),
            }
        }

        fn flush(&mut self, id: SoutStreamId) {
            self.state.lock().unwrap().flushed.push(id);
        }
    }

    #[test]
    fn parse_dest_chain_handles_direct_and_mrl_destinations() {
        assert_eq!(
            sout_parse_dest_chain(false, "#transcode{vcodec=h264}:std{access=file,dst=out.ts}")
                .unwrap(),
            "transcode{vcodec=h264}:std{access=file,dst=out.ts}"
        );
        assert_eq!(
            sout_parse_dest_chain(false, "rtp/ts://239.255.1.1:5004").unwrap(),
            "rtp{mux=\"ts\",proto=\"udp\",dst=\"239.255.1.1\",port=\"5004\"}"
        );
        assert_eq!(
            sout_parse_dest_chain(false, "rtp/ts://[::1]:5004").unwrap(),
            "rtp{mux=\"ts\",proto=\"udp\",dst=\"[::1]\",port=\"5004\"}"
        );
        assert_eq!(
            sout_parse_dest_chain(true, "file/mp4://clip.mp4").unwrap(),
            "duplicate{dst=display,dst=standard{mux=\"mp4\",access=\"file\",dst=\"clip.mp4\"}}"
        );
        assert!(sout_parse_dest_chain(false, "").is_err());
    }

    #[test]
    fn input_lifecycle_and_flush_sets_discontinuity_flag() {
        let (ops, state) = MockSoutOps::new();
        let mut sout = sout_NewInstance(false, "#dummy", |chain| {
            Ok(SoutStream::new("mock", chain, Box::new(ops)))
        })
        .unwrap();

        let bad_fmt = SoutEsFormat::new(EsCategory::Video, VlcFourcc(0));
        assert!(sout_InputNew(&mut sout, &bad_fmt, "video/0").is_err());

        let fmt = SoutEsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        let mut input = sout_InputNew(&mut sout, &fmt, "video/0").unwrap();
        let id = input.id();
        assert!(!input.is_flushed());

        let mut f1 = VlcFrame::new(vec![1, 2, 3]);
        f1.pts = vlc_tick_from_ms(100);
        sout_InputSendBuffer(&mut sout, &mut input, f1).unwrap();

        sout_InputFlush(&mut sout, &mut input);
        assert!(input.is_flushed());

        let mut f2 = VlcFrame::new(vec![4, 5, 6]);
        f2.pts = vlc_tick_from_ms(200);
        sout_InputSendBuffer(&mut sout, &mut input, f2).unwrap();
        assert!(!input.is_flushed());

        let f3 = VlcFrame::new(vec![7, 8]);
        sout_InputSendBuffer(&mut sout, &mut input, f3).unwrap();

        sout_InputDelete(&mut sout, input).unwrap();
        assert!(sout.is_synchronous());
        assert!(!sout.wants_substreams());

        let st = state.lock().unwrap();
        assert_eq!(st.added, vec![(VlcFourcc::from_bytes(*b"h264"), "video/0".to_string())]);
        assert_eq!(st.flushed, vec![id]);
        assert_eq!(st.deleted, vec![id]);
        assert_eq!(st.sent.len(), 3);
        assert_eq!(st.sent[0].1.flags & VLC_FRAME_FLAG_DISCONTINUITY, 0);
        assert_ne!(st.sent[1].1.flags & VLC_FRAME_FLAG_DISCONTINUITY, 0);
        assert_eq!(st.sent[2].1.flags & VLC_FRAME_FLAG_DISCONTINUITY, 0);
    }

    #[test]
    fn input_control_forwards_spu_highlight_and_discriminant() {
        let (ops, state) = MockSoutOps::new();
        let mut sout = SoutStream::new("mock", "dummy", Box::new(ops));
        let fmt = SoutEsFormat::new(EsCategory::Spu, VlcFourcc::from_bytes(*b"spu "));
        let input = sout_InputNew(&mut sout, &fmt, "spu/1").unwrap();
        let id = input.id();

        let mut palette = VideoPalette::default();
        palette.entries = 2;
        palette.palette[0] = [0, 0, 0, 0];
        palette.palette[1] = [255, 255, 255, 255];

        let hl = VlcSpuHighlight {
            x_start: 10,
            x_end: 110,
            y_start: 20,
            y_end: 60,
            palette,
        };
        let query = SoutInputQuery::SetSpuHighlight(hl.clone());
        assert_eq!(
            query.query_code(),
            sout_input_query_e::SOUT_INPUT_SET_SPU_HIGHLIGHT
        );
        assert_eq!(
            SoutStreamControl::IdSpuHighlight {
                id,
                highlight: &hl,
            }
            .query_code(),
            sout_stream_query_e::SOUT_STREAM_ID_SPU_HIGHLIGHT
        );

        sout_InputControl(&mut sout, &input, query).unwrap();
        sout_InputDelete(&mut sout, input).unwrap();

        let st = state.lock().unwrap();
        assert_eq!(st.highlights, vec![(id, hl)]);
    }
}
