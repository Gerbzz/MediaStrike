//! Pure-Rust port of `videolan/vlc` `modules/spu/dynamicoverlay/dynamicoverlay_commands.c`.
//!
//! Dynamic overlay plugin command descriptors, argument parsers, response unparsers,
//! overlay lifecycle management, and command execution handlers.
//!
//! Upstream provenance:
//! - File: `modules/spu/dynamicoverlay/dynamicoverlay_commands.c`
//! - Copyright (C) 2008 VLC authors and VideoLAN
//! - Authors: Søren Bøg <avacore@videolan.org>, Jean-Paul Saman <jpsaman@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::{HashMap, VecDeque};

use crate::prelude::*;

/// Text style feature flag constants matching `include/vlc_text_style.h`.
pub const STYLE_NO_DEFAULTS: u16 = 0x0;
pub const STYLE_HAS_FONT_COLOR: u16 = 1 << 0;
pub const STYLE_HAS_FONT_ALPHA: u16 = 1 << 1;

pub const STYLE_ALPHA_OPAQUE: u8 = 0xFF;
pub const STYLE_ALPHA_TRANSPARENT: u8 = 0x00;

/// FourCC code for plain text overlay payloads (`VLC_CODEC_TEXT`).
pub const VLC_CODEC_TEXT: VlcFourcc = VlcFourcc::from_bytes(*b"TEXT");

/// Text style descriptor (`text_style_t` subset used by dynamicoverlay).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextStyle {
    pub features: u16,
    pub font_size: i32,
    pub font_color: u32,
    pub font_alpha: u8,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self::new(STYLE_NO_DEFAULTS)
    }
}

impl TextStyle {
    /// Creates a new text style (`text_style_Create`).
    pub fn new(features: u16) -> Self {
        Self {
            features,
            font_size: 0,
            font_color: 0,
            font_alpha: 0,
        }
    }
}

/// A single image plane inside an [`OverlayPicture`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

/// Minimal pure-Rust picture descriptor (`picture_t`) for overlay images.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlayPicture {
    pub fourcc: VlcFourcc,
    pub width: i32,
    pub height: i32,
    pub planes: Vec<PicturePlane>,
}

impl OverlayPicture {
    /// Allocates an [`OverlayPicture`] (`picture_New`) with plane geometry derived
    /// from the fourcc chroma format and dimensions.
    pub fn new(fourcc: VlcFourcc, width: i32, height: i32) -> VlcResult<Self> {
        if width <= 0 || height <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid picture dimensions {width}x{height}"
            )));
        }
        let w = width as usize;
        let h = height as usize;

        let planes = match &fourcc.to_bytes() {
            b"I420" | b"YV12" => {
                let cw = w.div_ceil(2);
                let ch = h.div_ceil(2);
                vec![
                    Self::alloc_plane(w, h),
                    Self::alloc_plane(cw, ch),
                    Self::alloc_plane(cw, ch),
                ]
            }
            b"NV12" | b"NV21" => {
                let ch = h.div_ceil(2);
                vec![Self::alloc_plane(w, h), Self::alloc_plane(w, ch)]
            }
            b"GREY" | b"Y800" => vec![Self::alloc_plane(w, h)],
            b"RV16" | b"YUYV" | b"YUY2" | b"UYVY" => vec![Self::alloc_plane(w * 2, h)],
            b"RV24" | b"RGB3" => vec![Self::alloc_plane(w * 3, h)],
            // RGBA, BGRA, ARGB, YUVA, RV32, etc.
            _ => vec![Self::alloc_plane(w * 4, h)],
        };

        Ok(Self {
            fourcc,
            width,
            height,
            planes,
        })
    }

    fn alloc_plane(visible_pitch: usize, visible_lines: usize) -> PicturePlane {
        let pitch = visible_pitch;
        let size = pitch.saturating_mul(visible_lines);
        PicturePlane {
            pixels: vec![0u8; size],
            pitch,
            visible_lines,
            visible_pitch,
        }
    }
}

/// Overlay payload kind (`overlay_t::type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OverlayType {
    #[default]
    Unset,
    Text,
    Picture,
}

/// Overlay payload data (`overlay_t::data`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum OverlayData {
    #[default]
    None,
    Text(Vec<u8>),
    Picture(OverlayPicture),
}

impl OverlayData {
    /// Returns the text payload as a UTF-8 string up to the first NUL terminator, if any.
    pub fn as_text_str(&self) -> Option<String> {
        match self {
            Self::Text(bytes) => {
                let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
                Some(String::from_utf8_lossy(&bytes[..end]).into_owned())
            }
            _ => None,
        }
    }
}

/// Overlay descriptor (`overlay_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Overlay {
    pub x: i32,
    pub y: i32,
    pub alpha: i32,
    pub active: bool,
    pub overlay_type: OverlayType,
    pub fontstyle: TextStyle,
    pub data: OverlayData,
}

impl Default for Overlay {
    fn default() -> Self {
        overlay_create()
    }
}

/// Allocates and initializes a new [`Overlay`] (`OverlayCreate`).
pub fn overlay_create() -> Overlay {
    Overlay {
        x: 0,
        y: 0,
        alpha: 0xFF,
        active: false,
        overlay_type: OverlayType::Unset,
        fontstyle: TextStyle::new(STYLE_NO_DEFAULTS),
        data: OverlayData::None,
    }
}

/// Destroys an [`Overlay`] (`OverlayDestroy`), releasing its resources.
pub fn overlay_destroy(ovl: Overlay) {
    drop(ovl);
}

/// Command response buffer (`buffer_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OverlayBuffer {
    data: Vec<u8>,
}

impl OverlayBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_str(&mut self, s: &str) {
        self.data.extend_from_slice(s.as_bytes());
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.data
    }

    pub fn as_str(&self) -> String {
        String::from_utf8_lossy(&self.data).into_owned()
    }

    pub fn clear(&mut self) {
        self.data.clear();
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
}

/// Command parameters and results (`commandparams_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommandParams {
    pub id: usize,
    pub shmid: i32,
    pub fourcc: VlcFourcc,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub alpha: i32,
    pub fontstyle: TextStyle,
    pub visible: bool,
}

pub type ParserFn = fn(&[u8], &mut CommandParams) -> VlcResult<()>;
pub type ExecuteFn = fn(&mut FilterState, &CommandParams, &mut CommandParams) -> VlcResult<()>;
pub type UnparseFn = fn(&CommandParams, &mut OverlayBuffer) -> VlcResult<()>;

/// Command descriptor (`commanddesc_t` / `commanddesc_static_t`).
#[derive(Clone)]
pub struct CommandDesc {
    pub command: String,
    pub atomic: bool,
    pub parser: ParserFn,
    pub execute: ExecuteFn,
    pub unparse: UnparseFn,
}

impl std::fmt::Debug for CommandDesc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CommandDesc")
            .field("command", &self.command)
            .field("atomic", &self.atomic)
            .finish()
    }
}

/// Queued command instance (`command_t`).
#[derive(Debug, Clone)]
pub struct Command {
    pub command: CommandDesc,
    pub status: i32,
    pub params: CommandParams,
    pub results: CommandParams,
}

/// Command queue (`queue_t`).
#[derive(Debug, Clone, Default)]
pub struct CommandQueue {
    items: VecDeque<Command>,
}

impl CommandQueue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn enqueue(&mut self, cmd: Command) {
        self.items.push_back(cmd);
    }

    pub fn dequeue(&mut self) -> Option<Command> {
        self.items.pop_front()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Transfers all commands from `source` to the tail of `self` (`QueueTransfer`).
    pub fn transfer_from(&mut self, source: &mut CommandQueue) {
        while let Some(cmd) = source.items.pop_front() {
            self.items.push_back(cmd);
        }
    }
}

/// Dynamic overlay filter state (`filter_t` / `filter_sys_t`).
#[derive(Debug, Default)]
pub struct FilterState {
    pub commands: Vec<CommandDesc>,
    pub updated: bool,
    pub atomic: bool,
    pub atomic_queue: CommandQueue,
    pub pending_queue: CommandQueue,
    pub processed_queue: CommandQueue,
    pub overlays: Vec<Overlay>,
    /// Safe in-memory shared-memory segment map keyed by `shmid`.
    pub shm_segments: HashMap<i32, Vec<u8>>,
    /// Diagnostic messages emitted during command registration / execution.
    pub logs: Vec<String>,
}

impl FilterState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers an in-memory shared-memory payload for `DataSharedMem`.
    pub fn insert_shm(&mut self, shmid: i32, data: Vec<u8>) {
        self.shm_segments.insert(shmid, data);
    }

    /// Removes an in-memory shared-memory payload.
    pub fn remove_shm(&mut self, shmid: i32) -> Option<Vec<u8>> {
        self.shm_segments.remove(&shmid)
    }

    fn msg_err(&mut self, msg: impl Into<String>) {
        self.logs.push(format!("error: {}", msg.into()));
    }

    fn msg_dbg(&mut self, msg: impl Into<String>) {
        self.logs.push(format!("debug: {}", msg.into()));
    }
}

/*****************************************************************************
 * Command parsers
 *****************************************************************************/

fn skip_space(cmd: &mut &[u8]) -> VlcResult<()> {
    let orig_len = cmd.len();
    while let Some(&b) = cmd.first() {
        if b.is_ascii_whitespace() {
            *cmd = &cmd[1..];
        } else {
            break;
        }
    }
    if cmd.len() == orig_len {
        return Err(VlcError::Generic("expected whitespace".into()));
    }
    Ok(())
}

fn parse_digit(cmd: &mut &[u8]) -> VlcResult<i32> {
    let mut s = *cmd;
    while let Some(&b) = s.first() {
        if b.is_ascii_whitespace() {
            s = &s[1..];
        } else {
            break;
        }
    }

    let mut neg = false;
    if let Some(&b) = s.first() {
        if b == b'-' {
            neg = true;
            s = &s[1..];
        } else if b == b'+' {
            s = &s[1..];
        }
    }

    let mut acc: i64 = 0;
    let mut has_digits = false;
    while let Some(&b) = s.first() {
        if b.is_ascii_digit() {
            has_digits = true;
            acc = acc.saturating_mul(10).saturating_add((b - b'0') as i64);
            if neg {
                if -acc < i32::MIN as i64 {
                    return Err(VlcError::Generic("integer out of i32 range".into()));
                }
            } else if acc > i32::MAX as i64 {
                return Err(VlcError::Generic("integer out of i32 range".into()));
            }
            s = &s[1..];
        } else {
            break;
        }
    }

    if !has_digits {
        return Err(VlcError::Generic("expected base-10 integer".into()));
    }

    let value = if neg { (-acc) as i32 } else { acc as i32 };
    *cmd = s;
    Ok(value)
}

fn parse_param_id(cmd: &mut &[u8]) -> VlcResult<usize> {
    let digit = parse_digit(cmd)?;
    if digit < 0 {
        return Err(VlcError::Generic("overlay id must be non-negative".into()));
    }
    Ok(digit as usize)
}

fn parse_char<'a>(cmd: &mut &'a [u8], count: usize) -> VlcResult<&'a [u8]> {
    if cmd.len() < count {
        return Err(VlcError::Generic("unexpected end of command".into()));
    }
    let (head, tail) = cmd.split_at(count);
    *cmd = tail;
    Ok(head)
}

fn starts_with_digit(cmd: &[u8]) -> bool {
    cmd.first().is_some_and(|b| b.is_ascii_digit())
}

pub fn parser_data_shared_mem(mut cmd: &[u8], params: &mut CommandParams) -> VlcResult<()> {
    // Parse: 0 128 128 RGBA 9404459
    let _ = skip_space(&mut cmd);
    if starts_with_digit(cmd) {
        params.id = parse_param_id(&mut cmd)?;
    }
    let _ = skip_space(&mut cmd);
    if starts_with_digit(cmd) {
        params.width = parse_digit(&mut cmd)?;
    }
    let _ = skip_space(&mut cmd);
    if starts_with_digit(cmd) {
        params.height = parse_digit(&mut cmd)?;
    }
    let _ = skip_space(&mut cmd);
    if cmd.first().is_none_or(|b| b.is_ascii()) {
        let fourcc_bytes = parse_char(&mut cmd, 4)?;
        params.fourcc = VlcFourcc::from_bytes([
            fourcc_bytes[0],
            fourcc_bytes[1],
            fourcc_bytes[2],
            fourcc_bytes[3],
        ]);
    }
    let _ = skip_space(&mut cmd);
    if starts_with_digit(cmd) {
        params.shmid = parse_digit(&mut cmd)?;
    }
    Ok(())
}

pub fn parser_id(mut cmd: &[u8], params: &mut CommandParams) -> VlcResult<()> {
    let _ = skip_space(&mut cmd);
    if starts_with_digit(cmd) {
        params.id = parse_param_id(&mut cmd)?;
    }
    Ok(())
}

pub fn parser_none(_cmd: &[u8], _params: &mut CommandParams) -> VlcResult<()> {
    Ok(())
}

pub fn parser_set_alpha(mut cmd: &[u8], params: &mut CommandParams) -> VlcResult<()> {
    let _ = skip_space(&mut cmd);
    if starts_with_digit(cmd) {
        params.id = parse_param_id(&mut cmd)?;
    }
    let _ = skip_space(&mut cmd);
    if starts_with_digit(cmd) {
        params.alpha = parse_digit(&mut cmd)?;
    }
    Ok(())
}

pub fn parser_set_position(mut cmd: &[u8], params: &mut CommandParams) -> VlcResult<()> {
    let _ = skip_space(&mut cmd);
    if starts_with_digit(cmd) {
        params.id = parse_param_id(&mut cmd)?;
    }
    let _ = skip_space(&mut cmd);
    if starts_with_digit(cmd) {
        params.x = parse_digit(&mut cmd)?;
    }
    let _ = skip_space(&mut cmd);
    if starts_with_digit(cmd) {
        params.y = parse_digit(&mut cmd)?;
    }
    Ok(())
}

pub fn parser_set_text_alpha(mut cmd: &[u8], params: &mut CommandParams) -> VlcResult<()> {
    let _ = skip_space(&mut cmd);
    if starts_with_digit(cmd) {
        params.id = parse_param_id(&mut cmd)?;
    }
    let _ = skip_space(&mut cmd);
    if starts_with_digit(cmd) {
        let value = parse_digit(&mut cmd)?;
        params.fontstyle.font_alpha = value as u8;
    }
    Ok(())
}

pub fn parser_set_text_color(mut cmd: &[u8], params: &mut CommandParams) -> VlcResult<()> {
    let mut r: i32 = 0;
    let mut g: i32 = 0;
    let mut b: i32 = 0;

    let _ = skip_space(&mut cmd);
    if starts_with_digit(cmd) {
        params.id = parse_param_id(&mut cmd)?;
    }
    let _ = skip_space(&mut cmd);
    if starts_with_digit(cmd) {
        r = parse_digit(&mut cmd)?;
    }
    let _ = skip_space(&mut cmd);
    if starts_with_digit(cmd) {
        g = parse_digit(&mut cmd)?;
    }
    let _ = skip_space(&mut cmd);
    if starts_with_digit(cmd) {
        b = parse_digit(&mut cmd)?;
    }

    params.fontstyle.font_color = ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
    Ok(())
}

pub fn parser_set_text_size(mut cmd: &[u8], params: &mut CommandParams) -> VlcResult<()> {
    let _ = skip_space(&mut cmd);
    if starts_with_digit(cmd) {
        params.id = parse_param_id(&mut cmd)?;
    }
    let _ = skip_space(&mut cmd);
    if starts_with_digit(cmd) {
        params.fontstyle.font_size = parse_digit(&mut cmd)?;
    }
    Ok(())
}

pub fn parser_set_visibility(mut cmd: &[u8], params: &mut CommandParams) -> VlcResult<()> {
    let _ = skip_space(&mut cmd);
    if starts_with_digit(cmd) {
        params.id = parse_param_id(&mut cmd)?;
    }
    let _ = skip_space(&mut cmd);
    if starts_with_digit(cmd) {
        let vis = parse_digit(&mut cmd)?;
        params.visible = vis == 1;
    }
    Ok(())
}

/*****************************************************************************
 * Command unparser functions
 *****************************************************************************/

pub fn unparse_default(_results: &CommandParams, _output: &mut OverlayBuffer) -> VlcResult<()> {
    Ok(())
}

pub fn unparse_gen_image(results: &CommandParams, output: &mut OverlayBuffer) -> VlcResult<()> {
    output.push_str(&format!(" {}", results.id));
    Ok(())
}

pub fn unparse_get_alpha(results: &CommandParams, output: &mut OverlayBuffer) -> VlcResult<()> {
    output.push_str(&format!(" {}", results.alpha));
    Ok(())
}

pub fn unparse_get_position(results: &CommandParams, output: &mut OverlayBuffer) -> VlcResult<()> {
    output.push_str(&format!(" {} {}", results.x, results.y));
    Ok(())
}

pub fn unparse_get_text_alpha(
    results: &CommandParams,
    output: &mut OverlayBuffer,
) -> VlcResult<()> {
    output.push_str(&format!(" {}", results.fontstyle.font_alpha));
    Ok(())
}

pub fn unparse_get_text_color(
    results: &CommandParams,
    output: &mut OverlayBuffer,
) -> VlcResult<()> {
    let c = results.fontstyle.font_color;
    let r = (c & 0x00ff_0000) >> 16;
    let g = (c & 0x0000_ff00) >> 8;
    let b = c & 0x0000_00ff;
    output.push_str(&format!(" {r} {g} {b}"));
    Ok(())
}

pub fn unparse_get_text_size(
    results: &CommandParams,
    output: &mut OverlayBuffer,
) -> VlcResult<()> {
    output.push_str(&format!(" {}", results.fontstyle.font_size));
    Ok(())
}

pub fn unparse_get_visibility(
    results: &CommandParams,
    output: &mut OverlayBuffer,
) -> VlcResult<()> {
    output.push_str(&format!(" {}", if results.visible { 1 } else { 0 }));
    Ok(())
}

fn list_get(overlays: &[Overlay], idx: usize) -> Option<&Overlay> {
    overlays.get(idx)
}

fn list_get_mut(overlays: &mut [Overlay], idx: usize) -> Option<&mut Overlay> {
    overlays.get_mut(idx)
}

/*****************************************************************************
 * Command functions
 *****************************************************************************/

pub fn exec_data_shared_mem(
    sys: &mut FilterState,
    params: &CommandParams,
    _results: &mut CommandParams,
) -> VlcResult<()> {
    if list_get(&sys.overlays, params.id).is_none() {
        sys.msg_err(format!("Invalid overlay: {}", params.id));
        return Err(VlcError::Generic(format!("Invalid overlay: {}", params.id)));
    }

    let Some(shm_data) = sys.shm_segments.get(&params.shmid).cloned() else {
        sys.msg_err("Unable to access shared memory");
        return Err(VlcError::Generic("Unable to access shared memory".into()));
    };
    let shm_size = shm_data.len();

    if params.fourcc == VLC_CODEC_TEXT {
        if params.height != 1 || params.width < 1 {
            sys.msg_err(
                "Invalid width and/or height. when specifying text height \
                 must be 1 and width the number of bytes in the string, \
                 including the null terminator",
            );
            return Err(VlcError::Generic("invalid text dimensions".into()));
        }

        let width_bytes = params.width as usize;
        if width_bytes > shm_size {
            sys.msg_err(format!(
                "Insufficient data in shared memory. need {}, got {}",
                params.width, shm_size
            ));
            return Err(VlcError::Generic("insufficient data in shared memory".into()));
        }

        let ovl = &mut sys.overlays[params.id];
        ovl.data = OverlayData::Text(shm_data[..width_bytes].to_vec());
        ovl.overlay_type = OverlayType::Text;
        sys.updated = ovl.active;
    } else {
        let mut pic = OverlayPicture::new(params.fourcc, params.width, params.height)?;
        let needed_size: usize = pic
            .planes
            .iter()
            .map(|p| p.visible_lines.saturating_mul(p.visible_pitch))
            .sum();

        if needed_size > shm_size {
            sys.msg_err(format!(
                "Insufficient data in shared memory. need {}, got {}",
                needed_size, shm_size
            ));
            return Err(VlcError::Generic("insufficient data in shared memory".into()));
        }

        let mut in_offset = 0usize;
        for plane in &mut pic.planes {
            let vp = plane.visible_pitch;
            let pitch = plane.pitch;
            for line in 0..plane.visible_lines {
                let dst_start = line * pitch;
                let dst_end = dst_start + vp;
                let src_end = in_offset + vp;
                plane.pixels[dst_start..dst_end].copy_from_slice(&shm_data[in_offset..src_end]);
                in_offset = src_end;
            }
        }

        let ovl = &mut sys.overlays[params.id];
        ovl.data = OverlayData::Picture(pic);
        ovl.overlay_type = OverlayType::Picture;
        sys.updated = ovl.active;
    }

    Ok(())
}

pub fn exec_delete_image(
    sys: &mut FilterState,
    params: &CommandParams,
    _results: &mut CommandParams,
) -> VlcResult<()> {
    sys.updated = true;

    if params.id >= sys.overlays.len() {
        return Err(VlcError::InvalidArg(format!(
            "overlay index {} out of bounds",
            params.id
        )));
    }

    let del = sys.overlays.remove(params.id);
    overlay_destroy(del);
    Ok(())
}

pub fn exec_end_atomic(
    sys: &mut FilterState,
    _params: &CommandParams,
    _results: &mut CommandParams,
) -> VlcResult<()> {
    sys.pending_queue.transfer_from(&mut sys.atomic_queue);
    sys.atomic = false;
    Ok(())
}

pub fn exec_gen_image(
    sys: &mut FilterState,
    _params: &CommandParams,
    results: &mut CommandParams,
) -> VlcResult<()> {
    let ovl = overlay_create();
    sys.overlays.push(ovl);
    results.id = sys.overlays.len() - 1;
    Ok(())
}

pub fn exec_get_alpha(
    sys: &mut FilterState,
    params: &CommandParams,
    results: &mut CommandParams,
) -> VlcResult<()> {
    let ovl = list_get(&sys.overlays, params.id)
        .ok_or_else(|| VlcError::Generic("invalid overlay id".into()))?;
    results.alpha = ovl.alpha;
    Ok(())
}

pub fn exec_get_position(
    sys: &mut FilterState,
    params: &CommandParams,
    results: &mut CommandParams,
) -> VlcResult<()> {
    let ovl = list_get(&sys.overlays, params.id)
        .ok_or_else(|| VlcError::Generic("invalid overlay id".into()))?;
    results.x = ovl.x;
    results.y = ovl.y;
    Ok(())
}

pub fn exec_get_text_alpha(
    sys: &mut FilterState,
    params: &CommandParams,
    results: &mut CommandParams,
) -> VlcResult<()> {
    let ovl = list_get(&sys.overlays, params.id)
        .ok_or_else(|| VlcError::Generic("invalid overlay id".into()))?;
    results.fontstyle.font_alpha = ovl.fontstyle.font_alpha;
    results.fontstyle.features |= STYLE_HAS_FONT_ALPHA;
    Ok(())
}

pub fn exec_get_text_color(
    sys: &mut FilterState,
    params: &CommandParams,
    results: &mut CommandParams,
) -> VlcResult<()> {
    let ovl = list_get(&sys.overlays, params.id)
        .ok_or_else(|| VlcError::Generic("invalid overlay id".into()))?;
    results.fontstyle.font_color = ovl.fontstyle.font_color;
    results.fontstyle.features |= STYLE_HAS_FONT_COLOR;
    Ok(())
}

pub fn exec_get_text_size(
    sys: &mut FilterState,
    params: &CommandParams,
    results: &mut CommandParams,
) -> VlcResult<()> {
    let ovl = list_get(&sys.overlays, params.id)
        .ok_or_else(|| VlcError::Generic("invalid overlay id".into()))?;
    results.fontstyle.font_size = ovl.fontstyle.font_size;
    Ok(())
}

pub fn exec_get_visibility(
    sys: &mut FilterState,
    params: &CommandParams,
    results: &mut CommandParams,
) -> VlcResult<()> {
    let ovl = list_get(&sys.overlays, params.id)
        .ok_or_else(|| VlcError::Generic("invalid overlay id".into()))?;
    results.visible = ovl.active;
    Ok(())
}

pub fn exec_set_alpha(
    sys: &mut FilterState,
    params: &CommandParams,
    _results: &mut CommandParams,
) -> VlcResult<()> {
    let ovl = list_get_mut(&mut sys.overlays, params.id)
        .ok_or_else(|| VlcError::Generic("invalid overlay id".into()))?;
    ovl.alpha = params.alpha;
    sys.updated = ovl.active;
    Ok(())
}

pub fn exec_set_position(
    sys: &mut FilterState,
    params: &CommandParams,
    _results: &mut CommandParams,
) -> VlcResult<()> {
    let ovl = list_get_mut(&mut sys.overlays, params.id)
        .ok_or_else(|| VlcError::Generic("invalid overlay id".into()))?;
    ovl.x = params.x;
    ovl.y = params.y;
    sys.updated = ovl.active;
    Ok(())
}

pub fn exec_set_text_alpha(
    sys: &mut FilterState,
    params: &CommandParams,
    _results: &mut CommandParams,
) -> VlcResult<()> {
    let ovl = list_get_mut(&mut sys.overlays, params.id)
        .ok_or_else(|| VlcError::Generic("invalid overlay id".into()))?;
    ovl.fontstyle.font_alpha = params.fontstyle.font_alpha;
    ovl.fontstyle.features |= STYLE_HAS_FONT_ALPHA;
    sys.updated = ovl.active;
    Ok(())
}

pub fn exec_set_text_color(
    sys: &mut FilterState,
    params: &CommandParams,
    _results: &mut CommandParams,
) -> VlcResult<()> {
    let ovl = list_get_mut(&mut sys.overlays, params.id)
        .ok_or_else(|| VlcError::Generic("invalid overlay id".into()))?;
    ovl.fontstyle.font_color = params.fontstyle.font_color;
    ovl.fontstyle.features |= STYLE_HAS_FONT_COLOR;
    sys.updated = ovl.active;
    Ok(())
}

pub fn exec_set_text_size(
    sys: &mut FilterState,
    params: &CommandParams,
    _results: &mut CommandParams,
) -> VlcResult<()> {
    let ovl = list_get_mut(&mut sys.overlays, params.id)
        .ok_or_else(|| VlcError::Generic("invalid overlay id".into()))?;
    ovl.fontstyle.font_size = params.fontstyle.font_size;
    sys.updated = ovl.active;
    Ok(())
}

pub fn exec_set_visibility(
    sys: &mut FilterState,
    params: &CommandParams,
    _results: &mut CommandParams,
) -> VlcResult<()> {
    let ovl = list_get_mut(&mut sys.overlays, params.id)
        .ok_or_else(|| VlcError::Generic("invalid overlay id".into()))?;
    ovl.active = params.visible;
    sys.updated = true;
    Ok(())
}

pub fn exec_start_atomic(
    sys: &mut FilterState,
    _params: &CommandParams,
    _results: &mut CommandParams,
) -> VlcResult<()> {
    sys.atomic = true;
    Ok(())
}

/*****************************************************************************
 * Command registration table
 *****************************************************************************/

#[derive(Copy, Clone)]
struct StaticCommandDesc {
    command: &'static str,
    atomic: bool,
    parser: ParserFn,
    execute: ExecuteFn,
    unparse: UnparseFn,
}

const COMMANDS: &[StaticCommandDesc] = &[
    StaticCommandDesc {
        command: "DataSharedMem",
        atomic: true,
        parser: parser_data_shared_mem,
        execute: exec_data_shared_mem,
        unparse: unparse_default,
    },
    StaticCommandDesc {
        command: "DeleteImage",
        atomic: true,
        parser: parser_id,
        execute: exec_delete_image,
        unparse: unparse_default,
    },
    StaticCommandDesc {
        command: "EndAtomic",
        atomic: false,
        parser: parser_none,
        execute: exec_end_atomic,
        unparse: unparse_default,
    },
    StaticCommandDesc {
        command: "GenImage",
        atomic: false,
        parser: parser_none,
        execute: exec_gen_image,
        unparse: unparse_gen_image,
    },
    StaticCommandDesc {
        command: "GetAlpha",
        atomic: false,
        parser: parser_id,
        execute: exec_get_alpha,
        unparse: unparse_get_alpha,
    },
    StaticCommandDesc {
        command: "GetPosition",
        atomic: false,
        parser: parser_id,
        execute: exec_get_position,
        unparse: unparse_get_position,
    },
    StaticCommandDesc {
        command: "GetTextAlpha",
        atomic: false,
        parser: parser_id,
        execute: exec_get_text_alpha,
        unparse: unparse_get_text_alpha,
    },
    StaticCommandDesc {
        command: "GetTextColor",
        atomic: false,
        parser: parser_id,
        execute: exec_get_text_color,
        unparse: unparse_get_text_color,
    },
    StaticCommandDesc {
        command: "GetTextSize",
        atomic: true,
        parser: parser_id,
        execute: exec_get_text_size,
        unparse: unparse_get_text_size,
    },
    StaticCommandDesc {
        command: "GetVisibility",
        atomic: false,
        parser: parser_id,
        execute: exec_get_visibility,
        unparse: unparse_get_visibility,
    },
    StaticCommandDesc {
        command: "SetAlpha",
        atomic: true,
        parser: parser_set_alpha,
        execute: exec_set_alpha,
        unparse: unparse_default,
    },
    StaticCommandDesc {
        command: "SetPosition",
        atomic: true,
        parser: parser_set_position,
        execute: exec_set_position,
        unparse: unparse_default,
    },
    StaticCommandDesc {
        command: "SetTextAlpha",
        atomic: true,
        parser: parser_set_text_alpha,
        execute: exec_set_text_alpha,
        unparse: unparse_default,
    },
    StaticCommandDesc {
        command: "SetTextColor",
        atomic: true,
        parser: parser_set_text_color,
        execute: exec_set_text_color,
        unparse: unparse_default,
    },
    StaticCommandDesc {
        command: "SetTextSize",
        atomic: true,
        parser: parser_set_text_size,
        execute: exec_set_text_size,
        unparse: unparse_default,
    },
    StaticCommandDesc {
        command: "SetVisibility",
        atomic: true,
        parser: parser_set_visibility,
        execute: exec_set_visibility,
        unparse: unparse_default,
    },
    StaticCommandDesc {
        command: "StartAtomic",
        atomic: true,
        parser: parser_none,
        execute: exec_start_atomic,
        unparse: unparse_default,
    },
];

/// Registers all built-in dynamic overlay commands (`RegisterCommand`).
pub fn register_command(sys: &mut FilterState) {
    sys.commands.clear();
    sys.commands.reserve(COMMANDS.len());
    for desc in COMMANDS {
        sys.commands.push(CommandDesc {
            command: desc.command.to_string(),
            atomic: desc.atomic,
            parser: desc.parser,
            execute: desc.execute,
            unparse: desc.unparse,
        });
    }

    sys.msg_dbg(format!("{} commands are available", sys.commands.len()));
    let names: Vec<String> = sys.commands.iter().map(|c| c.command.clone()).collect();
    for name in names {
        sys.msg_dbg(format!("    {name}"));
    }
}

/// Unregisters all dynamic overlay commands (`UnregisterCommand`).
pub fn unregister_command(sys: &mut FilterState) {
    sys.commands.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_and_unregister_commands() {
        let mut sys = FilterState::new();
        register_command(&mut sys);
        assert_eq!(sys.commands.len(), 17);
        assert_eq!(sys.commands[0].command, "DataSharedMem");
        assert!(sys.commands[0].atomic);
        assert_eq!(sys.commands[8].command, "GetTextSize");
        assert!(sys.commands[8].atomic);
        assert_eq!(sys.commands[16].command, "StartAtomic");

        unregister_command(&mut sys);
        assert!(sys.commands.is_empty());
    }

    #[test]
    fn parse_and_unparse_overlay_properties() {
        let mut params = CommandParams::default();
        parser_set_text_color(b" 2 12 128 255", &mut params).unwrap();
        assert_eq!(params.id, 2);
        assert_eq!(params.fontstyle.font_color, (12 << 16) | (128 << 8) | 255);

        let mut buf = OverlayBuffer::new();
        unparse_get_text_color(&params, &mut buf).unwrap();
        assert_eq!(buf.as_str(), " 12 128 255");

        let mut dsm_params = CommandParams::default();
        parser_data_shared_mem(b" 0 128 128 RGBA 9404459", &mut dsm_params).unwrap();
        assert_eq!(dsm_params.id, 0);
        assert_eq!(dsm_params.width, 128);
        assert_eq!(dsm_params.height, 128);
        assert_eq!(dsm_params.fourcc, VlcFourcc::from_bytes(*b"RGBA"));
        assert_eq!(dsm_params.shmid, 9404459);
    }

    #[test]
    fn overlay_lifecycle_and_atomic_queue_transfer() {
        let mut sys = FilterState::new();
        let params = CommandParams::default();
        let mut res = CommandParams::default();

        exec_gen_image(&mut sys, &params, &mut res).unwrap();
        assert_eq!(res.id, 0);
        assert_eq!(sys.overlays.len(), 1);
        assert_eq!(sys.overlays[0].alpha, 0xFF);
        assert!(!sys.overlays[0].active);

        let mut vis_params = CommandParams {
            id: 0,
            visible: true,
            ..Default::default()
        };
        exec_set_visibility(&mut sys, &vis_params, &mut res).unwrap();
        assert!(sys.updated);
        exec_get_visibility(&mut sys, &vis_params, &mut res).unwrap();
        assert!(res.visible);

        let pos_params = CommandParams {
            id: 0,
            x: 40,
            y: 80,
            ..Default::default()
        };
        exec_set_position(&mut sys, &pos_params, &mut res).unwrap();
        exec_get_position(&mut sys, &pos_params, &mut res).unwrap();
        assert_eq!((res.x, res.y), (40, 80));

        // Atomic start/end transfers atomic_queue into pending_queue.
        exec_start_atomic(&mut sys, &params, &mut res).unwrap();
        assert!(sys.atomic);
        register_command(&mut sys);
        sys.atomic_queue.enqueue(Command {
            command: sys.commands[10].clone(),
            status: 0,
            params: CommandParams::default(),
            results: CommandParams::default(),
        });
        exec_end_atomic(&mut sys, &params, &mut res).unwrap();
        assert!(!sys.atomic);
        assert!(sys.atomic_queue.is_empty());
        assert_eq!(sys.pending_queue.len(), 1);

        vis_params.id = 0;
        exec_delete_image(&mut sys, &vis_params, &mut res).unwrap();
        assert!(sys.overlays.is_empty());
        assert!(exec_delete_image(&mut sys, &vis_params, &mut res).is_err());
    }

    #[test]
    fn shared_mem_text_and_picture_loading() {
        let mut sys = FilterState::new();
        let mut res = CommandParams::default();
        exec_gen_image(&mut sys, &CommandParams::default(), &mut res).unwrap();

        sys.insert_shm(100, b"Hello\0".to_vec());
        let text_params = CommandParams {
            id: 0,
            width: 6,
            height: 1,
            fourcc: VLC_CODEC_TEXT,
            shmid: 100,
            ..Default::default()
        };
        exec_data_shared_mem(&mut sys, &text_params, &mut res).unwrap();
        assert_eq!(sys.overlays[0].overlay_type, OverlayType::Text);
        assert_eq!(sys.overlays[0].data.as_text_str().as_deref(), Some("Hello"));

        // 2x2 RGBA = 16 bytes
        sys.insert_shm(101, vec![0xAA; 16]);
        let pic_params = CommandParams {
            id: 0,
            width: 2,
            height: 2,
            fourcc: VlcFourcc::from_bytes(*b"RGBA"),
            shmid: 101,
            ..Default::default()
        };
        exec_data_shared_mem(&mut sys, &pic_params, &mut res).unwrap();
        assert_eq!(sys.overlays[0].overlay_type, OverlayType::Picture);
        match &sys.overlays[0].data {
            OverlayData::Picture(pic) => {
                assert_eq!(pic.planes.len(), 1);
                assert_eq!(pic.planes[0].pixels, vec![0xAA; 16]);
            }
            _ => panic!("expected picture overlay data"),
        }
    }
}
