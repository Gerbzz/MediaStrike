//! Pure-Rust port of `videolan/vlc` `include/vlc_filter.h` — filter structures,
//! operations, blender helpers, and filter chain management API.
//!
//! Upstream source: `videolan/vlc` (`include/vlc_filter.h`).
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later (preserving upstream VLC provenance).

use std::any::Any;
use std::collections::HashMap;
use std::sync::Arc;

use crate::prelude::*;

/// Capability string for video filters (`set_callback_video_filter`).
pub const CAP_VIDEO_FILTER: &str = "video filter";
/// Capability string for video converters (`set_callback_video_converter`).
pub const CAP_VIDEO_CONVERTER: &str = "video converter";
/// Capability string for text renderers (`set_callback_text_renderer`).
pub const CAP_TEXT_RENDERER: &str = "text renderer";
/// Capability string for subpicture filters (`set_callback_sub_filter`).
pub const CAP_SUB_FILTER: &str = "sub filter";
/// Capability string for subpicture sources (`set_callback_sub_source`).
pub const CAP_SUB_SOURCE: &str = "sub source";
/// Capability string for video blending (`set_callback_video_blending`).
pub const CAP_VIDEO_BLENDING: &str = "video blending";
/// Shortcut for deinterlace video filters (`add_shortcut("deinterlace")`).
pub const SHORTCUT_DEINTERLACE: &str = "deinterlace";

/// Packet / audio block buffer alias (`block_t`).
pub type VlcBlock = VlcFrame;

/// Filter capability categories corresponding to VLC module capabilities.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FilterCapability {
    VideoFilter,
    VideoConverter,
    TextRenderer,
    SubFilter,
    SubSource,
    VideoBlending,
}

impl FilterCapability {
    /// Returns the canonical VLC capability name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::VideoFilter => CAP_VIDEO_FILTER,
            Self::VideoConverter => CAP_VIDEO_CONVERTER,
            Self::TextRenderer => CAP_TEXT_RENDERER,
            Self::SubFilter => CAP_SUB_FILTER,
            Self::SubSource => CAP_SUB_SOURCE,
            Self::VideoBlending => CAP_VIDEO_BLENDING,
        }
    }

    /// Parses a VLC capability string into a `FilterCapability`.
    pub fn from_capability_str(s: &str) -> Option<Self> {
        match s {
            CAP_VIDEO_FILTER => Some(Self::VideoFilter),
            CAP_VIDEO_CONVERTER => Some(Self::VideoConverter),
            CAP_TEXT_RENDERER => Some(Self::TextRenderer),
            CAP_SUB_FILTER => Some(Self::SubFilter),
            CAP_SUB_SOURCE => Some(Self::SubSource),
            CAP_VIDEO_BLENDING => Some(Self::VideoBlending),
            _ => None,
        }
    }
}

/// Hardware decoder device type (`enum vlc_decoder_device_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcDecoderDeviceType {
    #[default]
    None,
    Vaapi,
    Vdpau,
    Dxva2,
    D3d11va,
    VideoToolbox,
    Awp,
    Nvdec,
    Mmal,
    Android,
}

/// Hardware decoder device handle (`vlc_decoder_device`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcDecoderDevice {
    pub device_type: VlcDecoderDeviceType,
    pub name: String,
}

impl VlcDecoderDevice {
    pub fn new(device_type: VlcDecoderDeviceType, name: impl Into<String>) -> Self {
        Self {
            device_type,
            name: name.into(),
        }
    }
}

/// Video context associated with hardware/opaque frames (`vlc_video_context`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcVideoContext {
    pub id: u64,
    pub device: Option<VlcDecoderDevice>,
    pub private_tag: String,
}

impl VlcVideoContext {
    pub fn new(id: u64, device: Option<VlcDecoderDevice>) -> Self {
        Self {
            id,
            device,
            private_tag: String::new(),
        }
    }
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcVideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
    pub frame_rate: VlcRational,
    pub rmask: u32,
    pub gmask: u32,
    pub bmask: u32,
}

impl Default for VlcVideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            x_offset: 0,
            y_offset: 0,
            visible_width: 0,
            visible_height: 0,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::new(0, 1),
            rmask: 0,
            gmask: 0,
            bmask: 0,
        }
    }
}

impl VlcVideoFormat {
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            ..Self::default()
        }
    }

    /// Bytes per pixel for packed RGBA/BGRA/RGB24 formats, or 1 for planar/luma fallback.
    pub fn bytes_per_pixel(&self) -> usize {
        match &self.chroma.to_bytes() {
            b"RGBA" | b"BGRA" | b"ARGB" | b"ABGR" | b"RV32" => 4,
            b"RGB2" | b"RV24" => 3,
            b"RV16" | b"RV15" | b"YUY2" | b"UYVY" => 2,
            _ => 1,
        }
    }

    /// Checks whether the chroma properties match another video format.
    pub fn is_same_chroma(&self, other: &Self) -> bool {
        self.chroma == other.chroma
            && self.rmask == other.rmask
            && self.gmask == other.gmask
            && self.bmask == other.bmask
    }
}

/// Audio format description (`audio_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcAudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub channels: u16,
    pub physical_channels: u32,
    pub bitspersample: u16,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
}

impl Default for VlcAudioFormat {
    fn default() -> Self {
        Self {
            format: VlcFourcc::default(),
            rate: 0,
            channels: 0,
            physical_channels: 0,
            bitspersample: 0,
            bytes_per_frame: 0,
            frame_length: 0,
        }
    }
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcEsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub video: VlcVideoFormat,
    pub audio: VlcAudioFormat,
    pub packetized: bool,
}

impl VlcEsFormat {
    pub fn new_video(fmt: VlcVideoFormat) -> Self {
        Self {
            cat: EsCategory::Video,
            codec: fmt.chroma,
            video: fmt,
            audio: VlcAudioFormat::default(),
            packetized: true,
        }
    }

    pub fn new_audio(fmt: VlcAudioFormat) -> Self {
        Self {
            cat: EsCategory::Audio,
            codec: fmt.format,
            video: VlcVideoFormat::default(),
            audio: fmt,
            packetized: true,
        }
    }

    pub fn new_spu(codec: VlcFourcc) -> Self {
        Self {
            cat: EsCategory::Spu,
            codec,
            video: VlcVideoFormat::default(),
            audio: VlcAudioFormat::default(),
            packetized: true,
        }
    }
}

/// A single picture plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlane {
    pub data: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub pixel_pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

/// Video picture frame (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPicture {
    pub format: VlcVideoFormat,
    pub planes: Vec<VlcPlane>,
    pub date: VlcTick,
    pub force: bool,
    pub progressive: bool,
    pub top_field_first: bool,
    pub nb_fields: u8,
}

impl VlcPicture {
    /// Allocates a picture matching `fmt` (`picture_NewFromFormat`).
    /// Returns `None` if dimensions are zero or overflow occurs.
    pub fn new_from_format(fmt: &VlcVideoFormat) -> Option<Self> {
        if fmt.width == 0 || fmt.height == 0 {
            return None;
        }
        let bpp = fmt.bytes_per_pixel();
        let w = fmt.width as usize;
        let h = fmt.height as usize;
        let pitch = w.checked_mul(bpp)?;
        let size = pitch.checked_mul(h)?;

        let plane = VlcPlane {
            data: vec![0u8; size],
            lines: h,
            pitch,
            pixel_pitch: bpp,
            visible_lines: (fmt.visible_height as usize).min(h),
            visible_pitch: (fmt.visible_width as usize).saturating_mul(bpp).min(pitch),
        };

        Some(Self {
            format: fmt.clone(),
            planes: vec![plane],
            date: VLC_TICK_INVALID,
            force: false,
            progressive: true,
            top_field_first: true,
            nb_fields: 2,
        })
    }

    /// Copies frame timing and interlacing properties (`picture_CopyProperties`).
    pub fn copy_properties(&mut self, src: &Self) {
        self.date = src.date;
        self.force = src.force;
        self.progressive = src.progressive;
        self.top_field_first = src.top_field_first;
        self.nb_fields = src.nb_fields;
    }
}

/// Subpicture region (`subpicture_region_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcSubpictureRegion {
    pub format: VlcVideoFormat,
    pub picture: Option<VlcPicture>,
    pub text: Option<String>,
    pub x: i32,
    pub y: i32,
    pub alpha: u8,
    pub align: i32,
}

impl Default for VlcSubpictureRegion {
    fn default() -> Self {
        Self {
            format: VlcVideoFormat::default(),
            picture: None,
            text: None,
            x: 0,
            y: 0,
            alpha: 255,
            align: 0,
        }
    }
}

/// Subpicture overlay (`subpicture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcSubpicture {
    pub regions: Vec<VlcSubpictureRegion>,
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemer: bool,
    pub fade: bool,
    pub absolute: bool,
    pub original_picture_width: u32,
    pub original_picture_height: u32,
    pub alpha: u8,
}

impl Default for VlcSubpicture {
    fn default() -> Self {
        Self {
            regions: Vec::new(),
            start: VLC_TICK_INVALID,
            stop: VLC_TICK_INVALID,
            ephemer: false,
            fade: false,
            absolute: false,
            original_picture_width: 0,
            original_picture_height: 0,
            alpha: 255,
        }
    }
}

/// Audio loudness measurement (`struct vlc_audio_loudness`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcAudioLoudness {
    pub loudness_momentary: f64,
    pub loudness_shortterm: f64,
    pub loudness_integrated: f64,
    pub loudness_range: f64,
    pub truepeak: f64,
}

/// 360-degree / spatial audio viewpoint (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

impl Default for VlcViewpoint {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: 80.0,
        }
    }
}

/// Video mouse state (`struct vlc_mouse_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcMouse {
    pub x: i32,
    pub y: i32,
    pub pressed: i32,
    pub double_click: bool,
}

/// Demuxed input attachment (`input_attachment_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcInputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

/// Configuration chain entry (`config_chain_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ConfigChainEntry {
    pub name: String,
    pub value: Option<String>,
}

impl ConfigChainEntry {
    pub fn new(name: impl Into<String>, value: Option<String>) -> Self {
        Self {
            name: name.into(),
            value,
        }
    }
}

/// Parsed filter invocation from a VLC filter chain string (`name{opt=val,flag}`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ParsedFilterSpec {
    pub name: String,
    pub cfg: Vec<ConfigChainEntry>,
}

/// Parses a VLC filter chain string such as `"adjust{contrast=1.2,hue=15}:marq{marquee='a:b'}"`.
pub fn parse_filter_chain_string(input: &str) -> VlcResult<Vec<ParsedFilterSpec>> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }

    let mut specs = Vec::new();
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut brace_depth = 0usize;
    let mut quote: Option<char> = None;
    let mut escaped = false;

    for ch in trimmed.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' {
            current.push(ch);
            escaped = true;
            continue;
        }
        if let Some(q) = quote {
            current.push(ch);
            if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '\'' | '"' => {
                quote = Some(ch);
                current.push(ch);
            }
            '{' => {
                brace_depth += 1;
                current.push(ch);
            }
            '}' => {
                if brace_depth == 0 {
                    return Err(VlcError::InvalidArg("unmatched '}' in filter chain string".into()));
                }
                brace_depth -= 1;
                current.push(ch);
            }
            ':' if brace_depth == 0 => {
                parts.push(current.trim().to_string());
                current.clear();
            }
            _ => current.push(ch),
        }
    }

    if escaped {
        return Err(VlcError::InvalidArg("trailing escape in filter chain string".into()));
    }
    if quote.is_some() {
        return Err(VlcError::InvalidArg("unterminated quote in filter chain string".into()));
    }
    if brace_depth != 0 {
        return Err(VlcError::InvalidArg("unclosed '{' in filter chain string".into()));
    }

    parts.push(current.trim().to_string());

    for part in parts {
        if part.is_empty() {
            continue;
        }
        let spec = if let Some(open_idx) = part.find('{') {
            if !part.ends_with('}') {
                return Err(VlcError::InvalidArg(format!(
                    "malformed filter options in '{part}'"
                )));
            }
            let name = part[..open_idx].trim();
            if name.is_empty() {
                return Err(VlcError::InvalidArg("empty filter name before '{'".into()));
            }
            let inner = &part[open_idx + 1..part.len() - 1];
            let cfg = parse_config_chain_options(inner)?;
            ParsedFilterSpec {
                name: name.to_string(),
                cfg,
            }
        } else {
            ParsedFilterSpec {
                name: part,
                cfg: Vec::new(),
            }
        };
        specs.push(spec);
    }

    Ok(specs)
}

fn parse_config_chain_options(inner: &str) -> VlcResult<Vec<ConfigChainEntry>> {
    let mut entries = Vec::new();
    if inner.trim().is_empty() {
        return Ok(entries);
    }

    let mut tokens = Vec::new();
    let mut buf = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;

    for ch in inner.chars() {
        if escaped {
            buf.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            } else {
                buf.push(ch);
            }
            continue;
        }
        match ch {
            '\'' | '"' => quote = Some(ch),
            ',' => {
                tokens.push(buf.trim().to_string());
                buf.clear();
            }
            _ => buf.push(ch),
        }
    }
    tokens.push(buf.trim().to_string());

    for tok in tokens {
        if tok.is_empty() {
            continue;
        }
        if let Some((k, v)) = tok.split_once('=') {
            let key = k.trim();
            if key.is_empty() {
                return Err(VlcError::InvalidArg("empty option name in config chain".into()));
            }
            entries.push(ConfigChainEntry::new(key, Some(v.trim().to_string())));
        } else {
            entries.push(ConfigChainEntry::new(tok, None));
        }
    }

    Ok(entries)
}

/// Callback invoked when a proxied non-command variable changes (`restart_cb`).
pub type ProxyRestartCallback = Arc<dyn Fn(&str, &VlcValue, &VlcValue) + Send + Sync>;

/// Lightweight object metadata (`vlc_object_t` variables, warnings, proxy links).
#[derive(Clone, Default)]
pub struct VlcObjectMeta {
    pub object_name: String,
    pub vars: HashMap<String, VlcValue>,
    pub command_vars: HashMap<String, bool>,
    pub warnings: Vec<String>,
    pub proxy_targets: Vec<(String, Option<ProxyRestartCallback>)>,
}

impl std::fmt::Debug for VlcObjectMeta {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcObjectMeta")
            .field("object_name", &self.object_name)
            .field("vars", &self.vars)
            .field("warnings", &self.warnings)
            .field("proxy_count", &self.proxy_targets.len())
            .finish()
    }
}

impl VlcObjectMeta {
    pub fn new(object_name: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
            ..Self::default()
        }
    }

    pub fn warn(&mut self, msg: impl Into<String>) {
        self.warnings.push(msg.into());
    }

    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue, is_command: bool) {
        let key = name.into();
        self.vars.insert(key.clone(), value);
        self.command_vars.insert(key, is_command);
    }

    pub fn get_var(&self, name: &str) -> Option<&VlcValue> {
        self.vars.get(name)
    }
}

/// Loaded module metadata (`module_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcModuleInfo {
    pub name: String,
    pub capability: FilterCapability,
    pub priority: i32,
    pub shortcuts: Vec<String>,
}

/// Video filter owner callbacks (`struct filter_video_callbacks`).
#[derive(Clone, Default)]
pub struct FilterVideoCallbacks {
    pub buffer_new: Option<Arc<dyn Fn(&FilterState) -> Option<VlcPicture> + Send + Sync>>,
    pub hold_device: Option<Arc<dyn Fn(&FilterState) -> Option<VlcDecoderDevice> + Send + Sync>>,
}

/// Audio filter owner callbacks (`struct filter_audio_callbacks`).
#[derive(Clone, Default)]
pub struct FilterAudioCallbacks {
    pub meter_loudness_on_changed:
        Option<Arc<dyn Fn(&FilterState, &VlcAudioLoudness) + Send + Sync>>,
}

/// Subpicture filter owner callbacks (`struct filter_subpicture_callbacks`).
#[derive(Clone, Default)]
pub struct FilterSubpictureCallbacks {
    pub buffer_new: Option<Arc<dyn Fn(&FilterState) -> Option<VlcSubpicture> + Send + Sync>>,
}

/// Safe discriminated representation of the C union inside `filter_owner_t`.
#[derive(Clone, Default)]
pub enum FilterOwnerCallbacks {
    #[default]
    None,
    Video(FilterVideoCallbacks),
    Audio(FilterAudioCallbacks),
    Sub(FilterSubpictureCallbacks),
}

/// Filter owner callbacks and attachment hook (`filter_owner_t`).
#[derive(Clone, Default)]
pub struct FilterOwner {
    pub callbacks: FilterOwnerCallbacks,
    pub get_attachments:
        Option<Arc<dyn Fn(&FilterState) -> VlcResult<Vec<VlcInputAttachment>> + Send + Sync>>,
    pub sys: Option<Arc<dyn Any + Send + Sync>>,
}

impl FilterOwner {
    pub fn video(callbacks: FilterVideoCallbacks) -> Self {
        Self {
            callbacks: FilterOwnerCallbacks::Video(callbacks),
            ..Self::default()
        }
    }

    pub fn audio(callbacks: FilterAudioCallbacks) -> Self {
        Self {
            callbacks: FilterOwnerCallbacks::Audio(callbacks),
            ..Self::default()
        }
    }

    pub fn sub(callbacks: FilterSubpictureCallbacks) -> Self {
        Self {
            callbacks: FilterOwnerCallbacks::Sub(callbacks),
            ..Self::default()
        }
    }
}

/// Filter kind discriminator corresponding to the operation union in `vlc_filter_operations`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FilterKind {
    VideoFilter,
    AudioFilter,
    VideoBlending,
    SubSource,
    SubFilter,
    TextRenderer,
}

/// Mutable state of a `filter_t` excluding `ops` and `owner`, allowing clean split borrows.
pub struct FilterState {
    pub obj: VlcObjectMeta,
    pub module: Option<VlcModuleInfo>,
    pub sys: Option<Box<dyn Any + Send>>,
    pub fmt_in: VlcEsFormat,
    pub vctx_in: Option<VlcVideoContext>,
    pub fmt_out: VlcEsFormat,
    pub vctx_out: Option<VlcVideoContext>,
    pub allow_fmt_out_change: bool,
    pub name: Option<String>,
    pub cfg: Vec<ConfigChainEntry>,
}

impl Default for FilterState {
    fn default() -> Self {
        Self {
            obj: VlcObjectMeta::default(),
            module: None,
            sys: None,
            fmt_in: VlcEsFormat::default(),
            vctx_in: None,
            fmt_out: VlcEsFormat::default(),
            vctx_out: None,
            allow_fmt_out_change: false,
            name: None,
            cfg: Vec::new(),
        }
    }
}

/// Execution environment passed to `FilterOps` methods (`filter_t *` in C).
pub struct FilterEnv<'a> {
    pub state: &'a mut FilterState,
    pub owner: &'a FilterOwner,
}

impl<'a> FilterEnv<'a> {
    /// Allocates an output picture (`filter_NewPicture`).
    pub fn new_picture(&mut self) -> Option<VlcPicture> {
        let mut pic = None;
        if let FilterOwnerCallbacks::Video(video_cb) = &self.owner.callbacks {
            if let Some(buffer_new) = &video_cb.buffer_new {
                pic = buffer_new(self.state);
            }
        }
        if pic.is_none() {
            pic = VlcPicture::new_from_format(&self.state.fmt_out.video);
        }
        if pic.is_none() {
            self.state.obj.warn("can't get output picture");
        }
        pic
    }

    /// Holds the decoder device from the filter owner (`filter_HoldDecoderDevice`).
    pub fn hold_decoder_device(&self) -> Option<VlcDecoderDevice> {
        match &self.owner.callbacks {
            FilterOwnerCallbacks::Video(video_cb) => video_cb
                .hold_device
                .as_ref()
                .and_then(|cb| cb(self.state)),
            _ => None,
        }
    }

    /// Holds the decoder device only if its type matches `device_type`
    /// (`filter_HoldDecoderDeviceType`).
    pub fn hold_decoder_device_type(
        &self,
        device_type: VlcDecoderDeviceType,
    ) -> Option<VlcDecoderDevice> {
        let dev = self.hold_decoder_device()?;
        if dev.device_type == device_type {
            Some(dev)
        } else {
            None
        }
    }

    /// Reports audio loudness measurements to the filter owner (`filter_SendAudioLoudness`).
    pub fn send_audio_loudness(&self, loudness: &VlcAudioLoudness) -> VlcResult<()> {
        match &self.owner.callbacks {
            FilterOwnerCallbacks::Audio(audio_cb) => {
                if let Some(cb) = &audio_cb.meter_loudness_on_changed {
                    cb(self.state, loudness);
                    Ok(())
                } else {
                    Err(VlcError::Unsupported(
                        "meter_loudness.on_changed callback not set".into(),
                    ))
                }
            }
            _ => Err(VlcError::Unsupported("filter owner is not audio".into())),
        }
    }

    /// Allocates an output subpicture (`filter_NewSubpicture`).
    pub fn new_subpicture(&mut self) -> Option<VlcSubpicture> {
        let subpic = match &self.owner.callbacks {
            FilterOwnerCallbacks::Sub(sub_cb) => sub_cb
                .buffer_new
                .as_ref()
                .and_then(|cb| cb(self.state)),
            _ => None,
        };
        if subpic.is_none() {
            self.state.obj.warn("can't get output subpicture");
        }
        subpic
    }

    /// Retrieves input attachments from the owner (`filter_GetInputAttachments`).
    pub fn get_input_attachments(&self) -> VlcResult<Vec<VlcInputAttachment>> {
        match &self.owner.get_attachments {
            Some(cb) => cb(self.state),
            None => Err(VlcError::Generic("no attachment callback".into())),
        }
    }
}

/// Filter implementation interface (`struct vlc_filter_operations`).
pub trait FilterOps: Send {
    fn kind(&self) -> FilterKind;

    /// Filter a picture (`filter_video`).
    fn filter_video(&mut self, _env: &mut FilterEnv<'_>, _pic: VlcPicture) -> Option<VlcPicture> {
        None
    }

    /// Filter an audio block (`filter_audio`).
    fn filter_audio(&mut self, _env: &mut FilterEnv<'_>, _block: VlcBlock) -> Option<VlcBlock> {
        None
    }

    /// Blend a subpicture onto a destination picture (`blend_video`).
    fn blend_video(
        &mut self,
        _env: &mut FilterEnv<'_>,
        _dst: &mut VlcPicture,
        _src: &VlcPicture,
        _x: i32,
        _y: i32,
        _alpha: i32,
    ) {
    }

    /// Generate a subpicture (`source_sub`).
    fn source_sub(&mut self, _env: &mut FilterEnv<'_>, _date: VlcTick) -> Option<VlcSubpicture> {
        None
    }

    /// Filter a subpicture (`filter_sub`).
    fn filter_sub(
        &mut self,
        _env: &mut FilterEnv<'_>,
        _subpic: VlcSubpicture,
    ) -> Option<VlcSubpicture> {
        None
    }

    /// Render a text region (`render`).
    fn render(
        &mut self,
        _env: &mut FilterEnv<'_>,
        _region: &VlcSubpictureRegion,
        _chroma_list: &[VlcFourcc],
    ) -> Option<VlcSubpictureRegion> {
        None
    }

    /// Drain buffered audio frames (`drain_audio`).
    fn drain_audio(&mut self, _env: &mut FilterEnv<'_>) -> Option<VlcBlock> {
        None
    }

    /// Discard internal buffers (`flush`).
    fn flush(&mut self, _env: &mut FilterEnv<'_>) {}

    /// Update spatial viewpoint (`change_viewpoint`).
    fn change_viewpoint(&mut self, _env: &mut FilterEnv<'_>, _vp: &VlcViewpoint) {}

    /// Transform output mouse coordinates back to input coordinates (`video_mouse`).
    /// Returning `Ok(())` propagates the change; returning `Err` suppresses propagation.
    fn video_mouse(
        &mut self,
        _env: &mut FilterEnv<'_>,
        _new_mouse: &mut VlcMouse,
        _old_mouse: &VlcMouse,
    ) -> VlcResult<()> {
        Ok(())
    }

    /// Release filter resources (`close`).
    fn close(&mut self, _state: &mut FilterState) {}
}

/// Filter activation signature (`vlc_filter_open`).
pub type VlcFilterOpen = fn(&mut Filter) -> VlcResult<()>;

/// Descriptor matching VLC's `set_callback_*` filter module macros.
#[derive(Clone)]
pub struct FilterModuleDescriptor {
    pub name: String,
    pub capability: FilterCapability,
    pub priority: i32,
    pub shortcuts: Vec<String>,
    pub open: VlcFilterOpen,
}

impl FilterModuleDescriptor {
    pub fn matches_name(&self, query: &str) -> bool {
        self.name == query || self.shortcuts.iter().any(|s| s == query)
    }
}

/// Equivalent of `set_deinterlace_callback(activate)`.
pub fn deinterlace_descriptor(name: impl Into<String>, open: VlcFilterOpen) -> FilterModuleDescriptor {
    FilterModuleDescriptor {
        name: name.into(),
        capability: FilterCapability::VideoFilter,
        priority: 0,
        shortcuts: vec![SHORTCUT_DEINTERLACE.to_string()],
        open,
    }
}

/// Equivalent of `set_callback_video_filter(activate)`.
pub fn video_filter_descriptor(
    name: impl Into<String>,
    open: VlcFilterOpen,
) -> FilterModuleDescriptor {
    video_filter_priority_descriptor(name, open, 0)
}

/// Equivalent of `set_callback_video_filter_priority(activate, priority)`.
pub fn video_filter_priority_descriptor(
    name: impl Into<String>,
    open: VlcFilterOpen,
    priority: i32,
) -> FilterModuleDescriptor {
    FilterModuleDescriptor {
        name: name.into(),
        capability: FilterCapability::VideoFilter,
        priority,
        shortcuts: Vec::new(),
        open,
    }
}

/// Equivalent of `set_callback_video_converter(activate, priority)`.
pub fn video_converter_descriptor(
    name: impl Into<String>,
    open: VlcFilterOpen,
    priority: i32,
) -> FilterModuleDescriptor {
    FilterModuleDescriptor {
        name: name.into(),
        capability: FilterCapability::VideoConverter,
        priority,
        shortcuts: Vec::new(),
        open,
    }
}

/// Equivalent of `set_callback_text_renderer(activate, priority)`.
pub fn text_renderer_descriptor(
    name: impl Into<String>,
    open: VlcFilterOpen,
    priority: i32,
) -> FilterModuleDescriptor {
    FilterModuleDescriptor {
        name: name.into(),
        capability: FilterCapability::TextRenderer,
        priority,
        shortcuts: Vec::new(),
        open,
    }
}

/// Equivalent of `set_callback_sub_filter(activate)`.
pub fn sub_filter_descriptor(name: impl Into<String>, open: VlcFilterOpen) -> FilterModuleDescriptor {
    FilterModuleDescriptor {
        name: name.into(),
        capability: FilterCapability::SubFilter,
        priority: 0,
        shortcuts: Vec::new(),
        open,
    }
}

/// Equivalent of `set_callback_sub_source(activate, priority)`.
pub fn sub_source_descriptor(
    name: impl Into<String>,
    open: VlcFilterOpen,
    priority: i32,
) -> FilterModuleDescriptor {
    FilterModuleDescriptor {
        name: name.into(),
        capability: FilterCapability::SubSource,
        priority,
        shortcuts: Vec::new(),
        open,
    }
}

/// Equivalent of `set_callback_video_blending(activate, priority)`.
pub fn video_blending_descriptor(
    name: impl Into<String>,
    open: VlcFilterOpen,
    priority: i32,
) -> FilterModuleDescriptor {
    FilterModuleDescriptor {
        name: name.into(),
        capability: FilterCapability::VideoBlending,
        priority,
        shortcuts: Vec::new(),
        open,
    }
}

/// Registry of filter module descriptors for `vlc_filter_LoadModule`.
#[derive(Clone, Default)]
pub struct FilterRegistry {
    descriptors: Vec<FilterModuleDescriptor>,
}

impl FilterRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, desc: FilterModuleDescriptor) {
        self.descriptors.push(desc);
    }

    pub fn candidates(
        &self,
        cap: FilterCapability,
        name: Option<&str>,
        strict: bool,
    ) -> Vec<&FilterModuleDescriptor> {
        let mut matches: Vec<&FilterModuleDescriptor> = self
            .descriptors
            .iter()
            .filter(|d| d.capability == cap)
            .filter(|d| {
                if d.priority <= 0 && name.is_none() {
                    return false;
                }
                match name {
                    Some(n) if !n.is_empty() => d.matches_name(n) || !strict,
                    _ => true,
                }
            })
            .collect();

        matches.sort_by(|a, b| {
            let a_exact = name.is_some_and(|n| a.matches_name(n));
            let b_exact = name.is_some_and(|n| b.matches_name(n));
            b_exact
                .cmp(&a_exact)
                .then_with(|| b.priority.cmp(&a.priority))
        });
        matches
    }
}

/// Core VLC filter instance (`struct filter_t`).
pub struct Filter {
    pub state: FilterState,
    pub ops: Option<Box<dyn FilterOps + Send>>,
    pub owner: FilterOwner,
}

impl Default for Filter {
    fn default() -> Self {
        Self {
            state: FilterState::default(),
            ops: None,
            owner: FilterOwner::default(),
        }
    }
}

impl Drop for Filter {
    fn drop(&mut self) {
        self.unload_module();
    }
}

impl Filter {
    pub fn new(fmt_in: VlcEsFormat, fmt_out: VlcEsFormat, owner: FilterOwner) -> Self {
        Self {
            state: FilterState {
                fmt_in,
                fmt_out,
                ..FilterState::default()
            },
            ops: None,
            owner,
        }
    }

    /// Loads the highest-priority matching module (`vlc_filter_LoadModule`).
    pub fn load_module(
        &mut self,
        registry: &FilterRegistry,
        cap: FilterCapability,
        name: Option<&str>,
        strict: bool,
    ) -> VlcResult<()> {
        let candidates = registry.candidates(cap, name, strict);
        for desc in candidates {
            self.state.module = Some(VlcModuleInfo {
                name: desc.name.clone(),
                capability: desc.capability,
                priority: desc.priority,
                shortcuts: desc.shortcuts.clone(),
            });
            match (desc.open)(self) {
                Ok(()) => return Ok(()),
                Err(_) => {
                    self.ops = None;
                    self.state.sys = None;
                    self.state.module = None;
                }
            }
        }
        Err(VlcError::NotFound(format!(
            "no module found for capability '{}' (name={name:?})",
            cap.as_str()
        )))
    }

    /// Unloads the active filter module and invokes `ops.close` (`vlc_filter_UnloadModule`).
    pub fn unload_module(&mut self) {
        if let Some(mut ops) = self.ops.take() {
            ops.close(&mut self.state);
        }
        self.state.sys = None;
        self.state.module = None;
    }

    /// Allocates a new output picture (`filter_NewPicture`).
    pub fn new_picture(&mut self) -> Option<VlcPicture> {
        let mut env = FilterEnv {
            state: &mut self.state,
            owner: &self.owner,
        };
        env.new_picture()
    }

    /// Filters a video picture through `ops.filter_video`.
    pub fn filter_video(&mut self, pic: VlcPicture) -> Option<VlcPicture> {
        let mut ops = self.ops.take()?;
        let mut env = FilterEnv {
            state: &mut self.state,
            owner: &self.owner,
        };
        let out = ops.filter_video(&mut env, pic);
        self.ops = Some(ops);
        out
    }

    /// Filters an audio block through `ops.filter_audio`.
    pub fn filter_audio(&mut self, block: VlcBlock) -> Option<VlcBlock> {
        let mut ops = self.ops.take()?;
        let mut env = FilterEnv {
            state: &mut self.state,
            owner: &self.owner,
        };
        let out = ops.filter_audio(&mut env, block);
        self.ops = Some(ops);
        out
    }

    /// Flushes internal buffers (`filter_Flush`).
    pub fn flush(&mut self) {
        if let Some(mut ops) = self.ops.take() {
            let mut env = FilterEnv {
                state: &mut self.state,
                owner: &self.owner,
            };
            ops.flush(&mut env);
            self.ops = Some(ops);
        }
    }

    /// Updates filter viewpoint (`filter_ChangeViewpoint`).
    pub fn change_viewpoint(&mut self, vp: &VlcViewpoint) {
        if let Some(mut ops) = self.ops.take() {
            let mut env = FilterEnv {
                state: &mut self.state,
                owner: &self.owner,
            };
            ops.change_viewpoint(&mut env, vp);
            self.ops = Some(ops);
        }
    }

    /// Drains an audio filter (`filter_DrainAudio`).
    pub fn drain_audio(&mut self) -> Option<VlcBlock> {
        let mut ops = self.ops.take()?;
        let mut env = FilterEnv {
            state: &mut self.state,
            owner: &self.owner,
        };
        let out = ops.drain_audio(&mut env);
        self.ops = Some(ops);
        out
    }

    /// Transforms mouse state (`ops.video_mouse`).
    pub fn video_mouse(&mut self, new_mouse: &mut VlcMouse, old_mouse: &VlcMouse) -> VlcResult<()> {
        if let Some(mut ops) = self.ops.take() {
            let mut env = FilterEnv {
                state: &mut self.state,
                owner: &self.owner,
            };
            let res = ops.video_mouse(&mut env, new_mouse, old_mouse);
            self.ops = Some(ops);
            res
        } else {
            Ok(())
        }
    }

    /// Holds the decoder device (`filter_HoldDecoderDevice`).
    pub fn hold_decoder_device(&self) -> Option<VlcDecoderDevice> {
        match &self.owner.callbacks {
            FilterOwnerCallbacks::Video(video_cb) => video_cb
                .hold_device
                .as_ref()
                .and_then(|cb| cb(&self.state)),
            _ => None,
        }
    }

    /// Holds a decoder device matching `device_type` (`filter_HoldDecoderDeviceType`).
    pub fn hold_decoder_device_type(
        &self,
        device_type: VlcDecoderDeviceType,
    ) -> Option<VlcDecoderDevice> {
        let dev = self.hold_decoder_device()?;
        if dev.device_type == device_type {
            Some(dev)
        } else {
            None
        }
    }

    /// Sends loudness metrics (`filter_SendAudioLoudness`).
    pub fn send_audio_loudness(&self, loudness: &VlcAudioLoudness) -> VlcResult<()> {
        match &self.owner.callbacks {
            FilterOwnerCallbacks::Audio(audio_cb) => {
                if let Some(cb) = &audio_cb.meter_loudness_on_changed {
                    cb(&self.state, loudness);
                    Ok(())
                } else {
                    Err(VlcError::Unsupported(
                        "meter_loudness.on_changed callback not set".into(),
                    ))
                }
            }
            _ => Err(VlcError::Unsupported("filter owner is not audio".into())),
        }
    }

    /// Allocates an output subpicture (`filter_NewSubpicture`).
    pub fn new_subpicture(&mut self) -> Option<VlcSubpicture> {
        let mut env = FilterEnv {
            state: &mut self.state,
            owner: &self.owner,
        };
        env.new_subpicture()
    }

    /// Retrieves input attachments (`filter_GetInputAttachments`).
    pub fn get_input_attachments(&self) -> VlcResult<Vec<VlcInputAttachment>> {
        match &self.owner.get_attachments {
            Some(cb) => cb(&self.state),
            None => Err(VlcError::Generic("no attachment callback".into())),
        }
    }
}

/// Deletes and unloads a filter (`vlc_filter_Delete`).
pub fn vlc_filter_delete(mut filter: Filter) {
    filter.unload_module();
}

/// Maps filter variables onto a proxy object and binds restart callbacks (`filter_AddProxyCallbacks`).
pub fn filter_add_proxy_callbacks(
    proxy: &mut VlcObjectMeta,
    filter: &Filter,
    restart_cb: Option<ProxyRestartCallback>,
) {
    for (name, val) in &filter.state.obj.vars {
        let is_cmd = filter
            .state
            .obj
            .command_vars
            .get(name)
            .copied()
            .unwrap_or(false);
        proxy.set_var(name.clone(), val.clone(), is_cmd);
    }
    proxy
        .proxy_targets
        .push((filter.state.obj.object_name.clone(), restart_cb));
}

/// Unbinds proxy callbacks from the proxy object without deleting mapped variables
/// (`filter_DelProxyCallbacks`).
pub fn filter_del_proxy_callbacks(proxy: &mut VlcObjectMeta, filter: &Filter) {
    proxy
        .proxy_targets
        .retain(|(name, _)| name != &filter.state.obj.object_name);
}

/// Forwards a variable update on the proxy object to the filter, invoking `restart_cb`
/// when a non-command variable changes.
pub fn filter_forward_proxy_var(
    proxy: &mut VlcObjectMeta,
    filter: &mut Filter,
    var_name: &str,
    new_val: VlcValue,
) {
    let old_val = filter
        .state
        .obj
        .get_var(var_name)
        .cloned()
        .unwrap_or(VlcValue::Void);
    let is_cmd = filter
        .state
        .obj
        .command_vars
        .get(var_name)
        .copied()
        .unwrap_or(false);

    proxy.set_var(var_name.to_string(), new_val.clone(), is_cmd);
    filter
        .state
        .obj
        .set_var(var_name.to_string(), new_val.clone(), is_cmd);

    if !is_cmd {
        for (target_name, cb_opt) in &proxy.proxy_targets {
            if target_name == &filter.state.obj.object_name {
                if let Some(cb) = cb_opt {
                    cb(var_name, &old_val, &new_val);
                }
            }
        }
    }
}

/// Generic wrapper equivalent to `VIDEO_FILTER_WRAPPER*` macros.
/// Allocates `out_pic` via `env.new_picture()`, runs `process(env, &in_pic, &mut out_pic)`,
/// copies frame properties (`copy_properties`), and returns `out_pic`.
pub struct VideoFrameFilterWrapper<F, C = fn(&mut FilterState)>
where
    F: FnMut(&mut FilterEnv<'_>, &VlcPicture, &mut VlcPicture) + Send,
    C: FnMut(&mut FilterState) + Send,
{
    pub process: F,
    pub close_cb: Option<C>,
}

impl<F> VideoFrameFilterWrapper<F, fn(&mut FilterState)>
where
    F: FnMut(&mut FilterEnv<'_>, &VlcPicture, &mut VlcPicture) + Send,
{
    pub fn new(process: F) -> Self {
        Self {
            process,
            close_cb: None,
        }
    }
}

impl<F, C> VideoFrameFilterWrapper<F, C>
where
    F: FnMut(&mut FilterEnv<'_>, &VlcPicture, &mut VlcPicture) + Send,
    C: FnMut(&mut FilterState) + Send,
{
    pub fn with_close(process: F, close_cb: C) -> Self {
        Self {
            process,
            close_cb: Some(close_cb),
        }
    }
}

impl<F, C> FilterOps for VideoFrameFilterWrapper<F, C>
where
    F: FnMut(&mut FilterEnv<'_>, &VlcPicture, &mut VlcPicture) + Send,
    C: FnMut(&mut FilterState) + Send,
{
    fn kind(&self) -> FilterKind {
        FilterKind::VideoFilter
    }

    fn filter_video(&mut self, env: &mut FilterEnv<'_>, pic: VlcPicture) -> Option<VlcPicture> {
        let mut out_pic = env.new_picture()?;
        (self.process)(env, &pic, &mut out_pic);
        out_pic.copy_properties(&pic);
        Some(out_pic)
    }

    fn close(&mut self, state: &mut FilterState) {
        if let Some(cb) = &mut self.close_cb {
            cb(state);
        }
    }
}

/// Video blender handle (`vlc_blender_t`).
pub type VlcBlender = Filter;

#[derive(Default)]
struct BuiltinBlenderOps;

impl FilterOps for BuiltinBlenderOps {
    fn kind(&self) -> FilterKind {
        FilterKind::VideoBlending
    }

    fn blend_video(
        &mut self,
        _env: &mut FilterEnv<'_>,
        dst: &mut VlcPicture,
        src: &VlcPicture,
        dst_x: i32,
        dst_y: i32,
        alpha: i32,
    ) {
        blend_pictures_plane0(dst, src, dst_x, dst_y, alpha);
    }
}

fn blend_pictures_plane0(
    dst: &mut VlcPicture,
    src: &VlcPicture,
    dst_x: i32,
    dst_y: i32,
    alpha: i32,
) {
    let Some(dst_plane) = dst.planes.first_mut() else {
        return;
    };
    let Some(src_plane) = src.planes.first() else {
        return;
    };
    let dst_bpp = dst_plane.pixel_pitch.max(1);
    let src_bpp = src_plane.pixel_pitch.max(1);
    let global_alpha = alpha.clamp(0, 255) as u32;
    if global_alpha == 0 {
        return;
    }

    let dst_w = dst.format.width as i32;
    let dst_h = dst.format.height as i32;
    let src_w = src.format.width as i32;
    let src_h = src.format.height as i32;

    for sy in 0..src_h {
        let dy = dst_y + sy;
        if dy < 0 || dy >= dst_h {
            continue;
        }
        for sx in 0..src_w {
            let dx = dst_x + sx;
            if dx < 0 || dx >= dst_w {
                continue;
            }
            let src_idx = (sy as usize) * src_plane.pitch + (sx as usize) * src_bpp;
            let dst_idx = (dy as usize) * dst_plane.pitch + (dx as usize) * dst_bpp;
            if src_idx + src_bpp > src_plane.data.len() || dst_idx + dst_bpp > dst_plane.data.len() {
                continue;
            }

            let pixel_alpha = if src_bpp >= 4 {
                (src_plane.data[src_idx + 3] as u32 * global_alpha + 127) / 255
            } else {
                global_alpha
            };
            let inv_alpha = 255 - pixel_alpha;
            let channels = dst_bpp.min(src_bpp).min(3);
            for c in 0..channels {
                let s = src_plane.data[src_idx + c] as u32;
                let d = dst_plane.data[dst_idx + c] as u32;
                dst_plane.data[dst_idx + c] = ((s * pixel_alpha + d * inv_alpha + 127) / 255) as u8;
            }
        }
    }
}

/// Creates a blend filter (`filter_NewBlend`).
/// Only chroma properties of `dst_chroma` are copied into the blender's output format.
pub fn filter_new_blend(dst_chroma: &VlcVideoFormat) -> VlcResult<VlcBlender> {
    let mut fmt_out_video = VlcVideoFormat::default();
    fmt_out_video.chroma = dst_chroma.chroma;
    fmt_out_video.rmask = dst_chroma.rmask;
    fmt_out_video.gmask = dst_chroma.gmask;
    fmt_out_video.bmask = dst_chroma.bmask;

    let mut blender = Filter::new(
        VlcEsFormat::default(),
        VlcEsFormat::new_video(fmt_out_video),
        FilterOwner::default(),
    );
    blender.state.module = Some(VlcModuleInfo {
        name: "blend".into(),
        capability: FilterCapability::VideoBlending,
        priority: 100,
        shortcuts: Vec::new(),
    });
    blender.ops = Some(Box::new(BuiltinBlenderOps::default()));
    Ok(blender)
}

/// Configures blend filter dimensions and source format (`filter_ConfigureBlend`).
pub fn filter_configure_blend(
    blender: &mut VlcBlender,
    dst_width: i32,
    dst_height: i32,
    src: &VlcVideoFormat,
) -> VlcResult<()> {
    if dst_width <= 0 || dst_height <= 0 {
        return Err(VlcError::InvalidArg(
            "blend destination dimensions must be positive".into(),
        ));
    }
    blender.state.fmt_out.video.width = dst_width as u32;
    blender.state.fmt_out.video.height = dst_height as u32;
    blender.state.fmt_out.video.visible_width = dst_width as u32;
    blender.state.fmt_out.video.visible_height = dst_height as u32;
    blender.state.fmt_in = VlcEsFormat::new_video(src.clone());
    Ok(())
}

/// Blends `src` onto `dst` at `(dst_x, dst_y)` with opacity `alpha` (`filter_Blend`).
pub fn filter_blend(
    blender: &mut VlcBlender,
    dst: &mut VlcPicture,
    dst_x: i32,
    dst_y: i32,
    src: &VlcPicture,
    alpha: i32,
) -> VlcResult<()> {
    let mut ops = blender
        .ops
        .take()
        .ok_or_else(|| VlcError::Generic("blender has no active operations".into()))?;
    let mut env = FilterEnv {
        state: &mut blender.state,
        owner: &blender.owner,
    };
    ops.blend_video(&mut env, dst, src, dst_x, dst_y, alpha);
    blender.ops = Some(ops);
    Ok(())
}

/// Destroys a blend filter (`filter_DeleteBlend`).
pub fn filter_delete_blend(mut blender: VlcBlender) {
    blender.unload_module();
}

/// Dynamic filter chain (`filter_chain_t`).
pub struct FilterChain {
    capability: FilterCapability,
    conv_capability: Option<FilterCapability>,
    allow_fmt_out_change: bool,
    owner: FilterOwner,
    fmt_in: VlcEsFormat,
    vctx_in: Option<VlcVideoContext>,
    fmt_out: VlcEsFormat,
    filters: Vec<Filter>,
}

impl FilterChain {
    /// Creates a new SPU/text filter chain (`filter_chain_NewSPU`).
    pub fn new_spu(capability: FilterCapability) -> Self {
        Self {
            capability,
            conv_capability: None,
            allow_fmt_out_change: true,
            owner: FilterOwner::default(),
            fmt_in: VlcEsFormat::default(),
            vctx_in: None,
            fmt_out: VlcEsFormat::default(),
            filters: Vec::new(),
        }
    }

    /// Creates a new video filter chain (`filter_chain_NewVideo`).
    pub fn new_video(allow_fmt_out_change: bool, owner: FilterOwner) -> Self {
        Self {
            capability: FilterCapability::VideoFilter,
            conv_capability: Some(FilterCapability::VideoConverter),
            allow_fmt_out_change,
            owner,
            fmt_in: VlcEsFormat::default(),
            vctx_in: None,
            fmt_out: VlcEsFormat::default(),
            filters: Vec::new(),
        }
    }

    /// Clears all filters and resets input/output formats (`filter_chain_Reset`).
    pub fn reset(
        &mut self,
        fmt_in: &VlcEsFormat,
        vctx_in: Option<VlcVideoContext>,
        fmt_out: &VlcEsFormat,
    ) {
        self.clear();
        self.fmt_in = fmt_in.clone();
        self.vctx_in = vctx_in;
        self.fmt_out = fmt_out.clone();
    }

    /// Removes and unloads all filters in the chain (`filter_chain_Clear`).
    pub fn clear(&mut self) {
        for mut f in self.filters.drain(..) {
            f.unload_module();
        }
    }

    /// Deletes the filter chain (`filter_chain_Delete`).
    pub fn delete(mut self) {
        self.clear();
    }

    /// Appends a named filter to the chain (`filter_chain_AppendFilter`).
    pub fn append_filter(
        &mut self,
        registry: &FilterRegistry,
        name: &str,
        cfg: &[ConfigChainEntry],
        fmt_out: Option<&VlcEsFormat>,
    ) -> VlcResult<usize> {
        let in_fmt = self.get_fmt_out().clone();
        let in_vctx = self.get_video_ctx_out().cloned();
        let out_fmt = fmt_out.cloned().unwrap_or_else(|| in_fmt.clone());

        let mut filter = Filter::new(in_fmt, out_fmt, self.owner.clone());
        filter.state.vctx_in = in_vctx.clone();
        filter.state.vctx_out = in_vctx;
        filter.state.allow_fmt_out_change = self.allow_fmt_out_change;
        filter.state.name = Some(name.to_string());
        filter.state.cfg = cfg.to_vec();

        filter.load_module(registry, self.capability, Some(name), true)?;
        self.filters.push(filter);
        Ok(self.filters.len() - 1)
    }

    /// Appends a format converter to the chain (`filter_chain_AppendConverter`).
    pub fn append_converter(
        &mut self,
        registry: &FilterRegistry,
        fmt_out: &VlcEsFormat,
    ) -> VlcResult<()> {
        let conv_cap = self.conv_capability.ok_or_else(|| {
            VlcError::Unsupported("filter chain does not support converters".into())
        })?;
        let in_fmt = self.get_fmt_out().clone();
        let in_vctx = self.get_video_ctx_out().cloned();

        let mut filter = Filter::new(in_fmt, fmt_out.clone(), self.owner.clone());
        filter.state.vctx_in = in_vctx.clone();
        filter.state.vctx_out = in_vctx;
        filter.state.allow_fmt_out_change = self.allow_fmt_out_change;

        filter.load_module(registry, conv_cap, None, false)?;
        self.filters.push(filter);
        Ok(())
    }

    /// Parses `chain_str` and appends each filter (`filter_chain_AppendFromString`).
    /// Returns the number of filters appended; rolls back newly added filters on failure.
    pub fn append_from_string(
        &mut self,
        registry: &FilterRegistry,
        chain_str: &str,
    ) -> VlcResult<usize> {
        let specs = parse_filter_chain_string(chain_str)?;
        let initial_len = self.filters.len();
        for spec in &specs {
            if let Err(err) = self.append_filter(registry, &spec.name, &spec.cfg, None) {
                while self.filters.len() > initial_len {
                    if let Some(mut f) = self.filters.pop() {
                        f.unload_module();
                    }
                }
                return Err(err);
            }
        }
        Ok(specs.len())
    }

    /// Removes and unloads the filter at `index` (`filter_chain_DeleteFilter`).
    pub fn delete_filter(&mut self, index: usize) -> VlcResult<()> {
        if index >= self.filters.len() {
            return Err(VlcError::InvalidArg(format!(
                "filter index {index} out of range ({})",
                self.filters.len()
            )));
        }
        let mut removed = self.filters.remove(index);
        removed.unload_module();
        Ok(())
    }

    /// Returns `true` iff the chain contains no filters (`filter_chain_IsEmpty`).
    pub fn is_empty(&self) -> bool {
        self.filters.is_empty()
    }

    /// Number of active filters in the chain.
    pub fn len(&self) -> usize {
        self.filters.len()
    }

    /// Returns the output format of the last filter, or the chain's baseline format
    /// (`filter_chain_GetFmtOut`).
    pub fn get_fmt_out(&self) -> &VlcEsFormat {
        self.filters
            .last()
            .map(|f| &f.state.fmt_out)
            .unwrap_or(&self.fmt_out)
    }

    /// Returns the output video context of the last filter (`filter_chain_GetVideoCtxOut`).
    pub fn get_video_ctx_out(&self) -> Option<&VlcVideoContext> {
        match self.filters.last() {
            Some(f) => f.state.vctx_out.as_ref(),
            None => self.vctx_in.as_ref(),
        }
    }

    /// Runs `pic` sequentially through all video filters in the chain (`filter_chain_VideoFilter`).
    pub fn video_filter(&mut self, pic: VlcPicture) -> Option<VlcPicture> {
        let mut current = Some(pic);
        for filter in &mut self.filters {
            let p = current?;
            current = filter.filter_video(p);
        }
        current
    }

    /// Flushes all filters in the chain (`filter_chain_VideoFlush`).
    pub fn video_flush(&mut self) {
        for filter in &mut self.filters {
            filter.flush();
        }
    }

    /// Applies mouse coordinate transformations from output back to input
    /// (`filter_chain_MouseFilter`).
    pub fn mouse_filter(&mut self, new_mouse: &mut VlcMouse, old_mouse: &VlcMouse) -> VlcResult<()> {
        let mut current = *new_mouse;
        let prev = *old_mouse;
        for filter in self.filters.iter_mut().rev() {
            filter.video_mouse(&mut current, &prev)?;
        }
        *new_mouse = current;
        Ok(())
    }

    /// Invokes `cb` on each filter in the chain (`filter_chain_ForEach`).
    pub fn for_each<F>(&mut self, mut cb: F) -> VlcResult<()>
    where
        F: FnMut(&mut Filter) -> VlcResult<()>,
    {
        for filter in &mut self.filters {
            cb(filter)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct TestInvertFilter {
        closed: Arc<AtomicBool>,
    }

    impl FilterOps for TestInvertFilter {
        fn kind(&self) -> FilterKind {
            FilterKind::VideoFilter
        }

        fn filter_video(&mut self, env: &mut FilterEnv<'_>, pic: VlcPicture) -> Option<VlcPicture> {
            let mut out = env.new_picture()?;
            if let (Some(src_p), Some(dst_p)) = (pic.planes.first(), out.planes.first_mut()) {
                for (d, s) in dst_p.data.iter_mut().zip(src_p.data.iter()) {
                    *d = 255u8.saturating_sub(*s);
                }
            }
            out.copy_properties(&pic);
            Some(out)
        }

        fn video_mouse(
            &mut self,
            _env: &mut FilterEnv<'_>,
            new_mouse: &mut VlcMouse,
            _old_mouse: &VlcMouse,
        ) -> VlcResult<()> {
            new_mouse.x += 10;
            Ok(())
        }

        fn close(&mut self, _state: &mut FilterState) {
            self.closed.store(true, Ordering::SeqCst);
        }
    }

    struct ScaleMouseFilter {
        factor: i32,
        reject: bool,
    }

    impl FilterOps for ScaleMouseFilter {
        fn kind(&self) -> FilterKind {
            FilterKind::VideoFilter
        }

        fn video_mouse(
            &mut self,
            _env: &mut FilterEnv<'_>,
            new_mouse: &mut VlcMouse,
            _old_mouse: &VlcMouse,
        ) -> VlcResult<()> {
            if self.reject {
                return Err(VlcError::Generic("mouse change suppressed".into()));
            }
            new_mouse.x *= self.factor;
            Ok(())
        }
    }

    fn open_invert(filter: &mut Filter) -> VlcResult<()> {
        let closed = filter
            .owner
            .sys
            .as_ref()
            .and_then(|s| s.downcast_ref::<Arc<AtomicBool>>())
            .cloned()
            .unwrap_or_else(|| Arc::new(AtomicBool::new(false)));
        filter.ops = Some(Box::new(TestInvertFilter { closed }));
        Ok(())
    }

    fn open_scale_mouse(filter: &mut Filter) -> VlcResult<()> {
        let reject = filter
            .state
            .cfg
            .iter()
            .any(|e| e.name == "reject" && e.value.as_deref() == Some("1"));
        filter.ops = Some(Box::new(ScaleMouseFilter { factor: 2, reject }));
        Ok(())
    }

    #[test]
    fn test_descriptors_and_module_loading() {
        let closed = Arc::new(AtomicBool::new(false));
        let mut reg = FilterRegistry::new();
        reg.register(deinterlace_descriptor("yadif", open_invert));
        reg.register(video_filter_priority_descriptor("invert", open_invert, 50));

        let mut owner = FilterOwner::default();
        owner.sys = Some(Arc::new(closed.clone()));
        let mut f = Filter::new(VlcEsFormat::default(), VlcEsFormat::default(), owner);

        // Shortcut lookup for "deinterlace" resolves to "yadif"
        f.load_module(&reg, FilterCapability::VideoFilter, Some("deinterlace"), true)
            .expect("deinterlace shortcut should load");
        assert_eq!(f.state.module.as_ref().unwrap().name, "yadif");

        f.unload_module();
        assert!(closed.load(Ordering::SeqCst));
        assert!(f.state.module.is_none());
    }

    #[test]
    fn test_filter_chain_string_parsing_and_append() {
        let specs = parse_filter_chain_string(
            "adjust{contrast=1.2,hue=15}:marq{marquee='hello:world',flag}:invert",
        )
        .expect("valid chain string");
        assert_eq!(specs.len(), 3);
        assert_eq!(specs[0].name, "adjust");
        assert_eq!(specs[0].cfg[0], ConfigChainEntry::new("contrast", Some("1.2".into())));
        assert_eq!(specs[1].name, "marq");
        assert_eq!(
            specs[1].cfg[0],
            ConfigChainEntry::new("marquee", Some("hello:world".into()))
        );
        assert_eq!(specs[1].cfg[1], ConfigChainEntry::new("flag", None));
        assert_eq!(specs[2].name, "invert");

        assert!(parse_filter_chain_string("adjust{unclosed").is_err());

        let mut reg = FilterRegistry::new();
        reg.register(video_filter_descriptor("invert", open_invert));
        reg.register(video_filter_descriptor("scale_mouse", open_scale_mouse));

        let fmt = VlcEsFormat::new_video(VlcVideoFormat::new(VlcFourcc::from_bytes(*b"RGBA"), 4, 4));
        let mut chain = FilterChain::new_video(true, FilterOwner::default());
        chain.reset(&fmt, None, &fmt);
        assert!(chain.is_empty());

        let added = chain
            .append_from_string(&reg, "invert:scale_mouse{reject=0}")
            .expect("chain append should succeed");
        assert_eq!(added, 2);
        assert_eq!(chain.len(), 2);

        // Missing filter rolls back cleanly
        assert!(chain.append_from_string(&reg, "invert:nonexistent").is_err());
        assert_eq!(chain.len(), 2);
    }

    #[test]
    fn test_video_filter_wrapper_and_chain_execution() {
        let rgba = VlcFourcc::from_bytes(*b"RGBA");
        let vfmt = VlcVideoFormat::new(rgba, 2, 2);
        let fmt = VlcEsFormat::new_video(vfmt.clone());

        let mut filter = Filter::new(fmt.clone(), fmt, FilterOwner::default());
        filter.ops = Some(Box::new(VideoFrameFilterWrapper::new(
            |_env, src, dst| {
                for (d, s) in dst.planes[0].data.iter_mut().zip(src.planes[0].data.iter()) {
                    *d = s.saturating_add(10);
                }
            },
        )));

        let mut pic = VlcPicture::new_from_format(&vfmt).unwrap();
        pic.date = vlc_tick_from_ms(42);
        pic.planes[0].data.fill(100);

        let out = filter.filter_video(pic).expect("wrapper should produce output");
        assert_eq!(out.date, vlc_tick_from_ms(42));
        assert!(out.planes[0].data.iter().all(|&b| b == 110));
    }

    #[test]
    fn test_mouse_filter_reverse_order_and_suppression() {
        let mut reg = FilterRegistry::new();
        reg.register(video_filter_descriptor("invert", open_invert));
        reg.register(video_filter_descriptor("scale_mouse", open_scale_mouse));

        let fmt = VlcEsFormat::new_video(VlcVideoFormat::new(VlcFourcc::from_bytes(*b"RGBA"), 8, 8));
        let mut chain = FilterChain::new_video(false, FilterOwner::default());
        chain.reset(&fmt, None, &fmt);
        // Chain order: [0] invert (+10), [1] scale_mouse (*2)
        // Reverse order (output -> input): first *2, then +10 => (5 * 2) + 10 = 20
        chain
            .append_from_string(&reg, "invert:scale_mouse")
            .unwrap();

        let mut mouse = VlcMouse {
            x: 5,
            y: 3,
            pressed: 1,
            double_click: false,
        };
        let old = VlcMouse::default();
        chain.mouse_filter(&mut mouse, &old).unwrap();
        assert_eq!(mouse.x, 20);

        // When a filter rejects mouse propagation, original mouse state is untouched
        chain
            .append_from_string(&reg, "scale_mouse{reject=1}")
            .unwrap();
        let mut blocked = VlcMouse {
            x: 7,
            ..VlcMouse::default()
        };
        assert!(chain.mouse_filter(&mut blocked, &old).is_err());
        assert_eq!(blocked.x, 7);
    }

    #[test]
    fn test_blender_and_decoder_device_helpers() {
        let rgba = VlcFourcc::from_bytes(*b"RGBA");
        let vfmt = VlcVideoFormat::new(rgba, 4, 4);
        let mut blender = filter_new_blend(&vfmt).unwrap();
        filter_configure_blend(&mut blender, 4, 4, &VlcVideoFormat::new(rgba, 2, 2)).unwrap();

        let mut dst = VlcPicture::new_from_format(&vfmt).unwrap();
        let mut src = VlcPicture::new_from_format(&VlcVideoFormat::new(rgba, 2, 2)).unwrap();
        // Set opaque white (255, 255, 255, 255) in src
        src.planes[0].data.fill(255);

        filter_blend(&mut blender, &mut dst, 1, 1, &src, 255).unwrap();
        // Pixel (1,1) should be blended to 255 on RGB channels; (0,0) remains 0
        let pitch = dst.planes[0].pitch;
        assert_eq!(dst.planes[0].data[0], 0);
        assert_eq!(dst.planes[0].data[pitch + 4], 255);
        filter_delete_blend(blender);

        let owner = FilterOwner::video(FilterVideoCallbacks {
            buffer_new: None,
            hold_device: Some(Arc::new(|_| {
                Some(VlcDecoderDevice::new(VlcDecoderDeviceType::D3d11va, "gpu0"))
            })),
        });
        let f = Filter::new(VlcEsFormat::default(), VlcEsFormat::default(), owner);
        assert!(f
            .hold_decoder_device_type(VlcDecoderDeviceType::D3d11va)
            .is_some());
        assert!(f
            .hold_decoder_device_type(VlcDecoderDeviceType::Vaapi)
            .is_none());
    }
}
