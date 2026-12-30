//! Pure-Rust port of `videolan/vlc` `modules/codec/spudec/parse.c` (DVD SPU parser).
//!
//! Upstream source: `modules/codec/spudec/parse.c` (with definitions from
//! `modules/codec/spudec/spudec.h`).
//!
//! Original C authors: Sam Hocevar, Laurent Aimar, Gildas Bazin.
//! Licensed under LGPL-2.1-or-later, matching upstream VideoLAN VLC.

use crate::prelude::*;

/// FourCC for 8-bit palettized YUVP subpicture planes (`VLC_CODEC_YUVP`).
pub const VLC_CODEC_YUVP: VlcFourcc = VlcFourcc::from_bytes(*b"YUVP");

/// Maximum number of entries in a video palette (`VIDEO_PALETTE_COLORS_MAX`).
pub const VIDEO_PALETTE_COLORS_MAX: usize = 256;

/// Default chunk size used by SPU decoders (`SPU_CHUNK_SIZE`).
pub const SPU_CHUNK_SIZE: usize = 0x200;

/// SPU control commands (`SPU_CMD_*` from `spudec.h`).
pub const SPU_CMD_FORCE_DISPLAY: u8 = 0x00;
pub const SPU_CMD_START_DISPLAY: u8 = 0x01;
pub const SPU_CMD_STOP_DISPLAY: u8 = 0x02;
pub const SPU_CMD_SET_PALETTE: u8 = 0x03;
pub const SPU_CMD_SET_ALPHACHANNEL: u8 = 0x04;
pub const SPU_CMD_SET_COORDINATES: u8 = 0x05;
pub const SPU_CMD_SET_OFFSETS: u8 = 0x06;
pub const SPU_CMD_SET_COLCON: u8 = 0x07;
pub const SPU_CMD_END: u8 = 0xff;

/// Default fallback display duration (5.5 s = 500 * 11 ms) when no stop time is given.
pub const SPU_DEFAULT_DURATION_MS: i64 = 500 * 11;

/// Auto-crop height threshold for fullscreen subtitles.
pub const SPU_AUTO_CROP_HEIGHT_THRESHOLD: i32 = 250;

/// Color range matching VLC `video_color_range_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ColorRange {
    #[default]
    Undefined,
    Full,
    Limited,
}

/// DVD SPU stream format metadata (`subs.spu` in `es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpuFormat {
    pub b_palette: bool,
    pub palette: [u32; 16],
    pub i_original_frame_width: i32,
    pub i_original_frame_height: i32,
}

impl Default for SpuFormat {
    fn default() -> Self {
        Self {
            b_palette: false,
            palette: [0; 16],
            i_original_frame_width: 0,
            i_original_frame_height: 0,
        }
    }
}

/// Subtitle elementary stream format subset (`subs_format_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SubsFormat {
    pub spu: SpuFormat,
}

/// SPU decoder internal state (`decoder_sys_t` from `spudec.h`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SpuDecoderSys {
    pub b_packetizer: bool,
    pub b_disabletrans: bool,
    pub b_forcedonly: bool,
    pub i_pts: VlcTick,
    pub i_spu_size: usize,
    pub i_rle_size: usize,
    pub i_spu: usize,
    pub buffer: Vec<u8>,
}

/// Decoder context passed into SPU parsing routines (`decoder_t`).
#[derive(Debug, Clone, Default)]
pub struct SpuDecoder {
    pub sys: SpuDecoderSys,
    pub subs: SubsFormat,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

impl SpuDecoder {
    pub fn new(sys: SpuDecoderSys, subs: SubsFormat) -> Self {
        Self {
            sys,
            subs,
            warnings: Vec::new(),
            errors: Vec::new(),
        }
    }

    fn log_warn(&mut self, msg: impl Into<String>) {
        self.warnings.push(msg.into());
    }

    fn log_err(&mut self, msg: impl Into<String>) {
        self.errors.push(msg.into());
    }
}

/// Parsed SPU timing, geometry, and display flags (`spu_properties_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct SpuProperties {
    pub i_width: i32,
    pub i_height: i32,
    pub i_x: i32,
    pub i_y: i32,
    pub i_start: VlcTick,
    pub i_stop: VlcTick,
    pub b_ephemer: bool,
    pub b_subtitle: bool,
    pub b_forced: bool,
}

impl Default for SpuProperties {
    fn default() -> Self {
        Self {
            i_width: 0,
            i_height: 0,
            i_x: 0,
            i_y: 0,
            i_start: VLC_TICK_INVALID,
            i_stop: VLC_TICK_INVALID,
            b_ephemer: false,
            b_subtitle: true,
            b_forced: false,
        }
    }
}

/// Parsed SPU data state (`subpicture_data_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubpictureData {
    /// Byte offsets to top and bottom interlaced RLE fields (relative to `&buffer[4]`).
    pub pi_offset: [isize; 2],
    /// Color information.
    pub b_palette: bool,
    pub pi_alpha: [u8; 4],
    pub pi_yuv: [[u8; 3]; 4],
    /// PXCTLI commands storage (6 bytes per entry).
    pub pxctli: Vec<u8>,
    pub i_pxclti: usize,
    /// Auto-crop fullscreen subtitles.
    pub b_auto_crop: bool,
    pub i_y_top_offset: i32,
    pub i_y_bottom_offset: i32,
}

impl Default for SubpictureData {
    fn default() -> Self {
        Self {
            pi_offset: [-1, -1],
            b_palette: false,
            pi_alpha: [0x00, 0x0f, 0x0f, 0x0f],
            pi_yuv: [[0; 3]; 4],
            pxctli: Vec::new(),
            i_pxclti: 0,
            b_auto_crop: false,
            i_y_top_offset: 0,
            i_y_bottom_offset: 0,
        }
    }
}

/// YUVA palette (`video_palette_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoPalette {
    pub i_entries: usize,
    pub palette: [[u8; 4]; VIDEO_PALETTE_COLORS_MAX],
}

impl Default for VideoPalette {
    fn default() -> Self {
        Self {
            i_entries: 0,
            palette: [[0; 4]; VIDEO_PALETTE_COLORS_MAX],
        }
    }
}

/// Simplified video format for subpicture regions (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: i32,
    pub height: i32,
    pub visible_width: i32,
    pub visible_height: i32,
    pub sar: VlcRational,
    pub palette: Option<VideoPalette>,
    pub color_range: ColorRange,
}

impl VideoFormat {
    pub fn init(chroma: VlcFourcc) -> Self {
        Self {
            chroma,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            sar: VlcRational::default(),
            palette: None,
            color_range: ColorRange::Undefined,
        }
    }

    pub fn setup(
        &mut self,
        chroma: VlcFourcc,
        width: i32,
        height: i32,
        visible_width: i32,
        visible_height: i32,
        sar_num: u32,
        sar_den: u32,
    ) {
        self.chroma = chroma;
        self.width = width;
        self.height = height;
        self.visible_width = visible_width;
        self.visible_height = visible_height;
        self.sar = VlcRational::new(sar_num, sar_den);
    }
}

/// Single image plane (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub i_pitch: usize,
    pub i_visible_pitch: usize,
    pub i_lines: usize,
    pub i_visible_lines: usize,
}

/// Decoded picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
}

/// Subpicture region (`subpicture_region_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubpictureRegion {
    pub picture: Picture,
    pub b_absolute: bool,
    pub b_in_window: bool,
    pub i_x: i32,
    pub i_y: i32,
}

impl SubpictureRegion {
    pub fn from_format(fmt: VideoFormat) -> Option<Self> {
        if fmt.width <= 0 || fmt.height <= 0 {
            return None;
        }
        let w = fmt.width as usize;
        let h = fmt.height as usize;
        let vis_w = fmt.visible_width.max(0) as usize;
        let vis_h = fmt.visible_height.max(0) as usize;
        let total = w.checked_mul(h)?;
        let plane = Plane {
            pixels: vec![0u8; total],
            i_pitch: w,
            i_visible_pitch: vis_w.min(w),
            i_lines: h,
            i_visible_lines: vis_h.min(h),
        };
        Some(Self {
            picture: Picture {
                format: fmt,
                planes: vec![plane],
            },
            b_absolute: false,
            b_in_window: false,
            i_x: 0,
            i_y: 0,
        })
    }
}

/// Configuration passed to `update_dvd_spu` (`vlc_spu_updater_configuration`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct SubpictureUpdaterConfig {
    pub visible_width: i32,
    pub visible_height: i32,
}

/// Output subpicture (`subpicture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subpicture {
    pub i_original_picture_width: i32,
    pub i_original_picture_height: i32,
    pub i_start: VlcTick,
    pub i_stop: VlcTick,
    pub b_ephemer: bool,
    pub b_subtitle: bool,
    pub regions: Vec<SubpictureRegion>,
}

impl Default for Subpicture {
    fn default() -> Self {
        Self {
            i_original_picture_width: 0,
            i_original_picture_height: 0,
            i_start: VLC_TICK_INVALID,
            i_stop: VLC_TICK_INVALID,
            b_ephemer: false,
            b_subtitle: false,
            regions: Vec::new(),
        }
    }
}

/// Read a big-endian 16-bit integer (`GetWBE`).
#[inline]
pub fn get_wbe(buf: &[u8]) -> Option<u16> {
    if buf.len() < 2 {
        None
    } else {
        Some(u16::from_be_bytes([buf[0], buf[1]]))
    }
}

/// Read a nibble from `src` at nibble index `index` and shift it into `i_code` (`AddNibble`).
#[inline]
pub fn add_nibble(i_code: u32, src: &[u8], index: &mut usize) -> Option<u32> {
    let byte_idx = *index >> 1;
    let byte = *src.get(byte_idx)?;
    let nibble = if (*index & 0x1) != 0 {
        byte & 0x0f
    } else {
        byte >> 4
    };
    *index += 1;
    Some((i_code << 4) | u32::from(nibble))
}

/// Convert 4 CLUT palette indices into YUV entries (`CLUTIdxToYUV`).
pub fn clut_idx_to_yuv(subs: &SubsFormat, idx: &[u8; 4], yuv: &mut [[u8; 3]; 4]) {
    for i in 0..4 {
        let i_ayvu = subs.spu.palette[usize::from(idx[i] & 0x0f)];
        yuv[3 - i][0] = (i_ayvu >> 16) as u8;
        yuv[3 - i][1] = i_ayvu as u8;
        yuv[3 - i][2] = (i_ayvu >> 8) as u8;
    }
}

/// Apply PXCTLI per-column palette/contrast overrides (`ParsePXCTLI`).
pub fn parse_pxctli(
    dec: &mut SpuDecoder,
    spu_data: &SubpictureData,
    region: Option<&mut SubpictureRegion>,
) {
    let Some(region) = region else {
        return;
    };
    if !dec.subs.spu.b_palette {
        return;
    }

    let Some(plane) = region.picture.planes.first_mut() else {
        return;
    };
    let Some(palette) = region.picture.format.palette.as_mut() else {
        return;
    };

    for i in 0..spu_data.i_pxclti {
        let base = i * 6;
        if base + 6 > spu_data.pxctli.len() {
            break;
        }
        let i_col = get_wbe(&spu_data.pxctli[base..]).unwrap_or(0);
        let i_color = get_wbe(&spu_data.pxctli[base + 2..]).unwrap_or(0);
        let i_contrast = get_wbe(&spu_data.pxctli[base + 4..]).unwrap_or(0);

        let idx = [
            ((i_color >> 12) & 0x0f) as u8,
            ((i_color >> 8) & 0x0f) as u8,
            ((i_color >> 4) & 0x0f) as u8,
            (i_color & 0x0f) as u8,
        ];
        let mut yuv = [[0u8; 3]; 4];
        clut_idx_to_yuv(&dec.subs, &idx, &mut yuv);

        let alpha = [
            (i_contrast & 0x0f) as u8,
            ((i_contrast >> 4) & 0x0f) as u8,
            ((i_contrast >> 8) & 0x0f) as u8,
            ((i_contrast >> 12) & 0x0f) as u8,
        ];

        let mut index_map = [0usize; 4];
        for j in 0..4 {
            let yuvaentry = [yuv[j][0], yuv[j][1], yuv[j][2], alpha[j].wrapping_mul(0x11)];
            let mut i_index = VIDEO_PALETTE_COLORS_MAX;
            for k in (0..palette.i_entries.min(VIDEO_PALETTE_COLORS_MAX)).rev() {
                if palette.palette[k] == yuvaentry {
                    i_index = k;
                    break;
                }
            }

            if i_index == VIDEO_PALETTE_COLORS_MAX {
                if palette.i_entries >= VIDEO_PALETTE_COLORS_MAX {
                    dec.log_warn("Cannot create new color, skipping PXCTLI");
                    return;
                }
                i_index = palette.i_entries;
                palette.i_entries += 1;
                palette.palette[i_index] = yuvaentry;
            }
            index_map[j] = i_index;
        }

        let mut col = i32::from(i_col);
        if region.i_x >= col {
            col -= region.i_x;
        }
        let start_col = col.max(0) as usize;

        for j in 0..plane.i_visible_lines {
            let row_start = j * plane.i_pitch;
            let row_end = (row_start + plane.i_visible_pitch).min(plane.pixels.len());
            if row_start >= row_end {
                continue;
            }
            for k in start_col..plane.i_visible_pitch {
                let idx_px = row_start + k;
                if idx_px >= row_end {
                    break;
                }
                let px = plane.pixels[idx_px];
                if px < 4 {
                    plane.pixels[idx_px] = index_map[px as usize] as u8;
                }
            }
        }
    }
}

/// Update original picture dimensions from active video source (`UpdateDvdSpu`).
pub fn update_dvd_spu(spu: &mut Subpicture, cfg: &SubpictureUpdaterConfig) {
    spu.i_original_picture_width = cfg.visible_width;
    spu.i_original_picture_height = cfg.visible_height;
}

/// Validate sequence bounds, RLE offsets, and start time (`Validate`).
pub fn validate(
    dec: &mut SpuDecoder,
    i_index: usize,
    i_cur_seq: usize,
    i_next_seq: usize,
    spu_data: &SubpictureData,
    spu_properties: &SpuProperties,
) -> VlcResult<()> {
    if i_next_seq < i_cur_seq {
        dec.log_err(format!(
            "index mismatch (0x{i_next_seq:04x} < 0x{i_cur_seq:04x})"
        ));
        return Err(VlcError::Generic("SPU sequence index mismatch".into()));
    }

    if i_index > dec.sys.i_spu_size {
        dec.log_err(format!(
            "uh-oh, we went too far (0x{i_index:04x} > 0x{:04x})",
            dec.sys.i_spu_size
        ));
        return Err(VlcError::Generic("SPU sequence overflow".into()));
    }

    let i_spu_size = (dec.sys.i_spu as isize) - 4;
    if spu_data.pi_offset[0] < 0
        || spu_data.pi_offset[0] >= i_spu_size
        || spu_data.pi_offset[1] < 0
        || spu_data.pi_offset[1] >= i_spu_size
    {
        dec.log_err("invalid offset values");
        return Err(VlcError::Generic("invalid SPU RLE offset values".into()));
    }

    if spu_properties.i_start == VLC_TICK_INVALID {
        dec.log_err("no `start display' command");
        return Err(VlcError::Generic("no start display command in SPU".into()));
    }

    if i_index > i_next_seq && dec.sys.i_spu_size > i_index + 1 {
        dec.log_warn(format!(
            "{} padding bytes, we usually get 0 or 1 of them",
            dec.sys.i_spu_size - i_index
        ));
    }

    Ok(())
}

/// Parse an SPU packet and deliver valid subpictures to `pf_queue` (`ParsePacket`).
pub fn parse_packet<F>(dec: &mut SpuDecoder, pf_queue: F)
where
    F: FnMut(&mut SpuDecoder, Subpicture),
{
    let pts = dec.sys.i_pts;
    let _ = parse_control_seq(dec, pts, pf_queue);
}

/// Parse all SPU control sequences in the current packet (`ParseControlSeq`).
pub fn parse_control_seq<F>(
    dec: &mut SpuDecoder,
    i_pts: VlcTick,
    mut pf_queue: F,
) -> VlcResult<()>
where
    F: FnMut(&mut SpuDecoder, Subpicture),
{
    let mut i_index = 4usize.saturating_add(dec.sys.i_rle_size);
    let mut i_next_seq = 0usize;
    let mut i_cur_seq = 0usize;

    let mut i_command = SPU_CMD_END;
    let mut date: VlcTick = 0;
    let mut b_cmd_offset = false;
    let mut b_cmd_alpha = false;

    let mut spu_data_cmd = SubpictureData::default();
    let mut spu_data = spu_data_cmd.clone();
    let mut spu_properties = SpuProperties::default();

    while i_index < dec.sys.i_spu_size {
        if i_command == SPU_CMD_END {
            if i_index + 4 > dec.sys.i_spu_size || i_index + 4 > dec.sys.buffer.len() {
                dec.log_err("overflow in SPU command sequence");
                return Err(VlcError::Generic("overflow in SPU command sequence".into()));
            }

            b_cmd_offset = false;
            b_cmd_alpha = false;
            date = vlc_tick_from_ms(
                i64::from(get_wbe(&dec.sys.buffer[i_index..]).unwrap_or(0)) * 11,
            );

            i_cur_seq = i_index;
            i_next_seq = usize::from(get_wbe(&dec.sys.buffer[i_index + 2..]).unwrap_or(0));

            if i_next_seq > dec.sys.i_spu_size {
                dec.log_err("overflow in SPU next command sequence");
                return Err(VlcError::Generic(
                    "overflow in SPU next command sequence".into(),
                ));
            }

            i_index += 4;
        }

        i_command = if i_index < dec.sys.buffer.len() {
            dec.sys.buffer[i_index]
        } else {
            SPU_CMD_END - 1
        };

        match i_command {
            SPU_CMD_FORCE_DISPLAY => {
                spu_properties.i_start = i_pts + date;
                spu_properties.b_ephemer = true;
                spu_properties.b_subtitle = false;
                spu_properties.b_forced = true;
                i_index += 1;
            }
            SPU_CMD_START_DISPLAY => {
                spu_properties.i_start = i_pts + date;
                i_index += 1;
            }
            SPU_CMD_STOP_DISPLAY => {
                spu_properties.i_stop = i_pts + date;
                i_index += 1;
            }
            SPU_CMD_SET_PALETTE => {
                if i_index + 3 > dec.sys.i_spu_size || i_index + 3 > dec.sys.buffer.len() {
                    dec.log_err("overflow in SPU command");
                    return Err(VlcError::Generic("overflow in SPU palette command".into()));
                }

                if dec.subs.spu.b_palette {
                    spu_data_cmd.b_palette = true;
                    let b1 = dec.sys.buffer[i_index + 1];
                    let b2 = dec.sys.buffer[i_index + 2];
                    let idx = [(b1 >> 4) & 0x0f, b1 & 0x0f, (b2 >> 4) & 0x0f, b2 & 0x0f];
                    clut_idx_to_yuv(&dec.subs, &idx, &mut spu_data_cmd.pi_yuv);
                }

                i_index += 3;
            }
            SPU_CMD_SET_ALPHACHANNEL => {
                if i_index + 3 > dec.sys.i_spu_size || i_index + 3 > dec.sys.buffer.len() {
                    dec.log_err("overflow in SPU command");
                    return Err(VlcError::Generic("overflow in SPU alpha command".into()));
                }

                if !dec.sys.b_disabletrans {
                    b_cmd_alpha = true;
                    let b1 = dec.sys.buffer[i_index + 1];
                    let b2 = dec.sys.buffer[i_index + 2];
                    spu_data_cmd.pi_alpha[3] = (b1 >> 4) & 0x0f;
                    spu_data_cmd.pi_alpha[2] = b1 & 0x0f;
                    spu_data_cmd.pi_alpha[1] = (b2 >> 4) & 0x0f;
                    spu_data_cmd.pi_alpha[0] = b2 & 0x0f;
                }

                i_index += 3;
            }
            SPU_CMD_SET_COORDINATES => {
                if i_index + 7 > dec.sys.i_spu_size || i_index + 7 > dec.sys.buffer.len() {
                    dec.log_err("overflow in SPU command");
                    return Err(VlcError::Generic(
                        "overflow in SPU coordinates command".into(),
                    ));
                }

                let b = &dec.sys.buffer[i_index..i_index + 7];
                let x_start = (i32::from(b[1]) << 4) | (i32::from(b[2] >> 4) & 0x0f);
                let x_end = ((i32::from(b[2]) & 0x0f) << 8) | i32::from(b[3]);
                spu_properties.i_x = x_start;
                spu_properties.i_width = x_end - x_start + 1;

                let y_start = (i32::from(b[4]) << 4) | (i32::from(b[5] >> 4) & 0x0f);
                let y_end = ((i32::from(b[5]) & 0x0f) << 8) | i32::from(b[6]);
                spu_properties.i_y = y_start;
                spu_properties.i_height = y_end - y_start + 1;

                if spu_properties.i_width < 0 || spu_properties.i_height < 0 {
                    dec.log_err("integer overflow in SPU command");
                    return Err(VlcError::Generic(
                        "integer overflow in SPU coordinates".into(),
                    ));
                }

                if spu_properties.i_height > SPU_AUTO_CROP_HEIGHT_THRESHOLD {
                    spu_data.b_auto_crop = true;
                }

                i_index += 7;
            }
            SPU_CMD_SET_OFFSETS => {
                if i_index + 5 > dec.sys.i_spu_size || i_index + 5 > dec.sys.buffer.len() {
                    dec.log_err("overflow in SPU command");
                    return Err(VlcError::Generic("overflow in SPU offsets command".into()));
                }

                b_cmd_offset = true;
                spu_data.pi_offset[0] =
                    get_wbe(&dec.sys.buffer[i_index + 1..]).unwrap_or(0) as isize - 4;
                spu_data.pi_offset[1] =
                    get_wbe(&dec.sys.buffer[i_index + 3..]).unwrap_or(0) as isize - 4;
                i_index += 5;
            }
            SPU_CMD_SET_COLCON => {
                if i_index + 7 > dec.sys.i_spu_size || i_index + 7 > dec.sys.buffer.len() {
                    dec.log_err("overflow in SPU command");
                    return Err(VlcError::Generic("overflow in SPU COLCON command".into()));
                }

                spu_properties.i_start = i_pts + date;

                let pcxtli_count = usize::from(dec.sys.buffer[i_index + 5] >> 4);
                let data_start = i_index + 3 + 4;
                if dec.sys.i_spu_size > data_start + pcxtli_count {
                    let avail = dec
                        .sys
                        .i_spu_size
                        .min(dec.sys.buffer.len())
                        .saturating_sub(data_start);
                    let count = pcxtli_count.min(avail / 6);
                    let data_end = data_start + count * 6;
                    if data_end <= dec.sys.buffer.len() {
                        spu_data.pxctli = dec.sys.buffer[data_start..data_end].to_vec();
                        spu_data.i_pxclti = count;
                    }
                }

                let skip = usize::from(get_wbe(&dec.sys.buffer[i_index + 1..]).unwrap_or(0));
                i_index += 1 + skip;
            }
            SPU_CMD_END => {
                if b_cmd_offset {
                    spu_data.b_palette = spu_data_cmd.b_palette;
                    if spu_data_cmd.b_palette {
                        spu_data.pi_yuv = spu_data_cmd.pi_yuv;
                    }
                    if b_cmd_alpha {
                        spu_data.pi_alpha = spu_data_cmd.pi_alpha;
                    }
                }

                i_index += 1;

                if validate(dec, i_index, i_cur_seq, i_next_seq, &spu_data, &spu_properties).is_ok()
                    && (!dec.sys.b_forcedonly || spu_properties.b_forced)
                {
                    output_picture(dec, &spu_data, &spu_properties, &mut pf_queue);
                }
            }
            unknown => {
                dec.log_warn(format!("unknown SPU command 0x{unknown:02x}"));
                if i_index + 1 < i_next_seq {
                    if i_next_seq > 0
                        && i_next_seq - 1 < dec.sys.buffer.len()
                        && dec.sys.buffer[i_next_seq - 1] == SPU_CMD_END
                    {
                        i_index = i_next_seq;
                    } else {
                        dec.log_warn("cannot recover, dropping subtitle");
                        return Err(VlcError::Generic(
                            "unrecoverable unknown SPU command".into(),
                        ));
                    }
                } else {
                    i_command = SPU_CMD_END;
                    i_index += 1;
                }
            }
        }

        if i_command == SPU_CMD_END && i_index != i_next_seq {
            break;
        }
    }

    Ok(())
}

/// Parse the interlaced RLE payload into 16-bit `(len << 2) | color` codes (`ParseRLE`).
///
/// Returns the number of 16-bit codes written into `pixeldata`.
pub fn parse_rle(
    dec: &mut SpuDecoder,
    spu_data: &mut SubpictureData,
    spu_properties: &SpuProperties,
    pixeldata: &mut [u16],
) -> VlcResult<usize> {
    if spu_properties.i_width < 0 || spu_properties.i_height < 0 {
        return Err(VlcError::InvalidArg(
            "negative SPU width or height".into(),
        ));
    }
    if spu_data.pi_offset[0] < 0 || spu_data.pi_offset[1] < 0 {
        return Err(VlcError::Generic("negative SPU RLE offset".into()));
    }

    let i_width = spu_properties.i_width as usize;
    let i_height = spu_properties.i_height as usize;

    let mut dest_idx = 0usize;
    let mut dest_left = pixeldata.len();

    let mut i_id = 0usize;
    let mut pi_table = [
        (spu_data.pi_offset[0] as usize) << 1,
        (spu_data.pi_offset[1] as usize) << 1,
    ];

    let mut b_empty_top = true;
    let mut i_skipped_top = 0usize;
    let mut i_skipped_bottom = 0usize;
    let mut i_transparent_code = 0u32;

    let mut i_border: Option<usize> = None;
    let mut stats = [0usize; 4];

    if dec.sys.buffer.len() < 4 {
        dec.log_err("out of bounds while reading rle");
        return Err(VlcError::Generic("SPU buffer smaller than 4-byte header".into()));
    }
    let rle_src = &dec.sys.buffer[4..];

    let mut i_y = 0usize;
    while i_y < i_height && dest_left != 0 {
        let mut i_x = 0usize;

        while i_x < i_width && dest_left != 0 {
            let mut i_code: u32 = 0;
            let mut i_min: u32 = 1;
            while i_min <= 0x40 && i_code < i_min {
                if (pi_table[i_id] >> 1) + 4 >= dec.sys.i_spu_size {
                    dec.errors.push("out of bounds while reading rle".into());
                    return Err(VlcError::Generic("out of bounds while reading RLE".into()));
                }
                let Some(next_code) = add_nibble(i_code, rle_src, &mut pi_table[i_id]) else {
                    dec.errors.push("out of bounds while reading rle".into());
                    return Err(VlcError::Generic("unexpected end of RLE buffer".into()));
                };
                i_code = next_code;
                i_min <<= 2;
            }

            if i_code < 0x0004 {
                i_code |= ((i_width - i_x) as u32) << 2;
            }

            let run_len = (i_code >> 2) as usize;
            if run_len + i_x + i_y * i_width > i_height * i_width {
                dec.errors.push(format!(
                    "out of bounds, {run_len} at ({i_x},{i_y}) is out of {i_width}x{i_height}"
                ));
                return Err(VlcError::Generic("RLE run exceeds subtitle bounds".into()));
            }

            let color_idx = (i_code & 0x3) as usize;
            if spu_data.pi_alpha[color_idx] != 0x00 {
                i_border = Some(color_idx);
                stats[color_idx] += run_len;
            }

            if spu_data.b_auto_crop {
                if i_y == 0 {
                    if run_len == i_width && spu_data.pi_alpha[color_idx] == 0x00 {
                        i_transparent_code = i_code;
                    } else {
                        spu_data.b_auto_crop = false;
                    }
                }

                if i_code == i_transparent_code {
                    if b_empty_top {
                        i_skipped_top += 1;
                    } else {
                        if dest_left == 0 {
                            break;
                        }
                        pixeldata[dest_idx] = i_code as u16;
                        dest_idx += 1;
                        dest_left -= 1;
                        i_skipped_bottom += 1;
                    }
                } else {
                    if dest_left == 0 {
                        break;
                    }
                    pixeldata[dest_idx] = i_code as u16;
                    dest_idx += 1;
                    dest_left -= 1;
                    b_empty_top = false;
                    i_skipped_bottom = 0;
                }
            } else {
                if dest_left == 0 {
                    break;
                }
                pixeldata[dest_idx] = i_code as u16;
                dest_idx += 1;
                dest_left -= 1;
            }

            i_x += run_len;
        }

        if i_x > i_width {
            dec.log_err(format!("i_x overflowed, {i_x} > {i_width}"));
            return Err(VlcError::Generic("RLE line width overflow".into()));
        }

        if (pi_table[i_id] & 0x1) != 0 {
            pi_table[i_id] += 1;
        }

        i_id ^= 1;
        i_y += 1;
    }

    if i_y < i_height {
        dec.log_err("padding bytes found in RLE sequence");
        while i_y < i_height {
            if dest_left == 0 {
                break;
            }
            pixeldata[dest_idx] = (i_width << 2) as u16;
            dest_idx += 1;
            dest_left -= 1;
            i_y += 1;
        }
        return Err(VlcError::Generic("padding bytes found in RLE sequence".into()));
    }

    if i_skipped_top > 0 || i_skipped_bottom > 0 {
        spu_data.i_y_top_offset = i_skipped_top as i32;
        spu_data.i_y_bottom_offset = i_skipped_bottom as i32;
    }

    if !spu_data.b_palette {
        let mut i_inner: Option<usize> = None;
        let mut i_shade: Option<usize> = None;

        if let Some(border) = i_border {
            spu_data.pi_yuv[border][0] = 0x00;
            spu_data.pi_yuv[border][1] = 0x80;
            spu_data.pi_yuv[border][2] = 0x80;
            stats[border] = 0;
        }

        let mut i = 0usize;
        while i < 4 && i_inner.is_none() {
            if stats[i] != 0 {
                i_inner = Some(i);
            }
            i += 1;
        }

        while i < 4 && i_shade.is_none() {
            if stats[i] != 0 {
                let inner_idx = i_inner.unwrap_or(0);
                if stats[i] > stats[inner_idx] {
                    i_shade = i_inner;
                    i_inner = Some(i);
                } else {
                    i_shade = Some(i);
                }
            }
            i += 1;
        }

        if let Some(inner) = i_inner {
            spu_data.pi_yuv[inner][0] = 0xff;
            spu_data.pi_yuv[inner][1] = 0x80;
            spu_data.pi_yuv[inner][2] = 0x80;
        }

        if let Some(shade) = i_shade {
            spu_data.pi_yuv[shade][0] = 0x80;
            spu_data.pi_yuv[shade][1] = 0x80;
            spu_data.pi_yuv[shade][2] = 0x80;
        }
    }

    Ok(pixeldata.len() - dest_left)
}

/// Render expanded RLE codes into a YUVP subpicture region (`Render`).
pub fn render(
    dec: &mut SpuDecoder,
    spu: &mut Subpicture,
    pixeldata: &[u16],
    spu_data: &SubpictureData,
    spu_properties: &SpuProperties,
) -> VlcResult<()> {
    if spu_properties.i_width <= 0 {
        return Ok(());
    }
    if spu_properties.i_height <= spu_data.i_y_top_offset + spu_data.i_y_bottom_offset {
        return Ok(());
    }

    let width = spu_properties.i_width as usize;
    let height =
        (spu_properties.i_height - spu_data.i_y_top_offset - spu_data.i_y_bottom_offset) as usize;

    let mut fmt = VideoFormat::init(VLC_CODEC_YUVP);
    fmt.setup(
        VLC_CODEC_YUVP,
        width as i32,
        height as i32,
        width as i32,
        height as i32,
        0,
        1,
    );
    let mut palette = VideoPalette {
        i_entries: 4,
        ..VideoPalette::default()
    };
    for i_x in 0..4 {
        palette.palette[i_x][0] = spu_data.pi_yuv[i_x][0];
        palette.palette[i_x][1] = spu_data.pi_yuv[i_x][1];
        palette.palette[i_x][2] = spu_data.pi_yuv[i_x][2];
        palette.palette[i_x][3] = spu_data.pi_alpha[i_x].wrapping_mul(0x11);
    }
    fmt.palette = Some(palette);
    fmt.color_range = ColorRange::Limited;

    let Some(mut region) = SubpictureRegion::from_format(fmt) else {
        dec.log_err("cannot allocate SPU region");
        return Err(VlcError::Generic("cannot allocate SPU region".into()));
    };

    region.b_absolute = true;
    region.b_in_window = false;
    region.i_x = spu_properties.i_x;
    region.i_y = spu_properties.i_y + spu_data.i_y_top_offset;

    let mut src_idx = 0usize;
    {
        let plane = &mut region.picture.planes[0];
        let pitch = plane.i_pitch;

        for line_idx in 0..height {
            let row_offset = line_idx * pitch;
            let mut i_x = 0usize;
            while i_x < width {
                if src_idx >= pixeldata.len() {
                    dec.log_err("missing RLE data");
                    return Err(VlcError::Generic("missing RLE data".into()));
                }
                let code = pixeldata[src_idx];
                src_idx += 1;

                let i_color = (code & 0x3) as u8;
                let i_len = (code >> 2) as usize;
                let end = (i_x + i_len).min(width);
                plane.pixels[row_offset + i_x..row_offset + end].fill(i_color);
                i_x += i_len;
            }
        }
    }

    spu.regions.push(region);
    Ok(())
}

/// Build, decode, render, and queue an SPU subpicture (`OutputPicture`).
pub fn output_picture<F>(
    dec: &mut SpuDecoder,
    spu_data: &SubpictureData,
    spu_properties: &SpuProperties,
    pf_queue: &mut F,
) where
    F: FnMut(&mut SpuDecoder, Subpicture),
{
    let mut spu = Subpicture {
        i_original_picture_width: dec.subs.spu.i_original_frame_width,
        i_original_picture_height: dec.subs.spu.i_original_frame_height,
        i_start: spu_properties.i_start,
        i_stop: spu_properties.i_stop,
        b_ephemer: spu_properties.b_ephemer,
        b_subtitle: spu_properties.b_subtitle,
        regions: Vec::new(),
    };

    if (spu.i_stop == VLC_TICK_INVALID || spu.i_stop <= spu.i_start) && !spu.b_ephemer {
        spu.i_stop = spu.i_start + vlc_tick_from_ms(SPU_DEFAULT_DURATION_MS);
        spu.b_ephemer = true;
    }

    let mut pixeldata = vec![0u16; dec.sys.i_rle_size.saturating_mul(4)];
    let mut render_spu_data = spu_data.clone();

    let Ok(written) = parse_rle(dec, &mut render_spu_data, spu_properties, &mut pixeldata) else {
        return;
    };

    if render(
        dec,
        &mut spu,
        &pixeldata[..written],
        &render_spu_data,
        spu_properties,
    )
    .is_err()
    {
        return;
    }

    if !spu_data.pxctli.is_empty() {
        parse_pxctli(dec, spu_data, spu.regions.first_mut());
    }

    pf_queue(dec, spu);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_add_nibble_and_clut_to_yuv() {
        let src = [0xAB, 0xCD];
        let mut idx = 0usize;
        let mut code = 0u32;
        code = add_nibble(code, &src, &mut idx).unwrap();
        code = add_nibble(code, &src, &mut idx).unwrap();
        code = add_nibble(code, &src, &mut idx).unwrap();
        assert_eq!(code, 0x0ABC);
        assert_eq!(idx, 3);
        assert_eq!(add_nibble(code, &src, &mut idx).unwrap(), 0xABCD);
        assert!(add_nibble(0, &src, &mut idx).is_none());

        let mut subs = SubsFormat::default();
        subs.spu.palette[1] = 0x00_EB_80_80;
        subs.spu.palette[2] = 0x00_10_90_70;
        let mut yuv = [[0u8; 3]; 4];
        clut_idx_to_yuv(&subs, &[1, 2, 0, 0], &mut yuv);
        assert_eq!(yuv[3], [0xEB, 0x80, 0x80]);
        assert_eq!(yuv[2], [0x10, 0x70, 0x90]);
    }

    #[test]
    fn test_parse_packet_decodes_simple_spu() {
        // Minimal 4x2 SPU packet:
        // Header: 4 bytes (total size, rle_size / ctrl offset)
        // Even line (y=0): 4 px of color 1 -> nibble sequence 0x1, 0x1 (code 0x11 = (4<<2)|1)
        // Odd line (y=1): 4 px of color 2 -> nibble sequence 0x1, 0x2 (code 0x12 = (4<<2)|2)
        // Control seq at offset 6:
        //   date = 0 (2B), next_seq = 27 (2B)
        //   START_DISPLAY (0x01)
        //   SET_ALPHACHANNEL (0x04, 0xFF, 0xF0) -> alpha[0]=0, alpha[1..3]=15
        //   SET_COORDINATES (0x05, 0x00, 0x00, 0x03, 0x00, 0x00, 0x01) -> 4x2 at (0,0)
        //   SET_OFFSETS (0x06, 0x00, 0x04, 0x00, 0x05) -> offsets 0 and 1 relative to buffer[4]
        //   END (0xff)
        let mut packet = vec![
            0x00, 0x1b, 0x00, 0x06, // header (4 bytes)
            0x11, // even line RLE at offset 4 (pi_offset[0] = 0)
            0x12, // odd line RLE at offset 5 (pi_offset[1] = 1)
            0x00, 0x00, 0x00, 0x1b, // date=0, next_seq=27 (end of control seq)
            SPU_CMD_START_DISPLAY,
            SPU_CMD_SET_ALPHACHANNEL,
            0xff,
            0xf0,
            SPU_CMD_SET_COORDINATES,
            0x00,
            0x00,
            0x03,
            0x00,
            0x00,
            0x01,
            SPU_CMD_SET_OFFSETS,
            0x00,
            0x04,
            0x00,
            0x05,
            SPU_CMD_END,
        ];
        let total = packet.len() as u16;
        packet[0..2].copy_from_slice(&total.to_be_bytes());

        let sys = SpuDecoderSys {
            i_pts: VLC_TICK_0 + vlc_tick_from_sec(1),
            i_spu_size: packet.len(),
            i_rle_size: 2,
            i_spu: packet.len(),
            buffer: packet,
            ..SpuDecoderSys::default()
        };
        let mut dec = SpuDecoder::new(sys, SubsFormat::default());
        let mut out = Vec::new();
        parse_packet(&mut dec, |_d, spu| out.push(spu));

        assert_eq!(out.len(), 1);
        let spu = &out[0];
        assert_eq!(spu.i_start, VLC_TICK_0 + vlc_tick_from_sec(1));
        assert_eq!(
            spu.i_stop,
            spu.i_start + vlc_tick_from_ms(SPU_DEFAULT_DURATION_MS)
        );
        assert!(spu.b_ephemer);
        assert_eq!(spu.regions.len(), 1);
        let region = &spu.regions[0];
        assert_eq!(region.picture.format.chroma, VLC_CODEC_YUVP);
        assert_eq!(region.picture.planes[0].pixels, vec![1, 1, 1, 1, 2, 2, 2, 2]);
    }

    #[test]
    fn test_validate_rejects_bad_offsets_and_missing_start() {
        let sys = SpuDecoderSys {
            i_spu_size: 16,
            i_spu: 16,
            ..SpuDecoderSys::default()
        };
        let mut dec = SpuDecoder::new(sys, SubsFormat::default());
        let mut spu_data = SubpictureData::default();
        spu_data.pi_offset = [0, 12]; // 12 >= (16 - 4)
        let mut props = SpuProperties::default();
        props.i_start = 100;

        assert!(validate(&mut dec, 16, 6, 16, &spu_data, &props).is_err());

        spu_data.pi_offset = [0, 4];
        props.i_start = VLC_TICK_INVALID;
        assert!(validate(&mut dec, 16, 6, 16, &spu_data, &props).is_err());

        props.i_start = 100;
        assert!(validate(&mut dec, 16, 6, 16, &spu_data, &props).is_ok());
    }

    #[test]
    fn test_update_dvd_spu_and_pxctli() {
        let mut spu = Subpicture::default();
        update_dvd_spu(
            &mut spu,
            &SubpictureUpdaterConfig {
                visible_width: 720,
                visible_height: 480,
            },
        );
        assert_eq!(spu.i_original_picture_width, 720);
        assert_eq!(spu.i_original_picture_height, 480);

        let mut fmt = VideoFormat::init(VLC_CODEC_YUVP);
        fmt.setup(VLC_CODEC_YUVP, 4, 1, 4, 1, 1, 1);
        let mut pal = VideoPalette {
            i_entries: 4,
            ..VideoPalette::default()
        };
        pal.palette[0] = [0, 128, 128, 0];
        fmt.palette = Some(pal);
        let mut region = SubpictureRegion::from_format(fmt).unwrap();
        region.picture.planes[0].pixels = vec![0, 1, 2, 3];

        let mut subs = SubsFormat::default();
        subs.spu.b_palette = true;
        subs.spu.palette[1] = 0x00_AA_BB_CC;
        let mut dec = SpuDecoder::new(SpuDecoderSys::default(), subs);

        let mut spu_data = SubpictureData::default();
        // col=2, color=0x1111, contrast=0xffff
        spu_data.pxctli = vec![0x00, 0x02, 0x11, 0x11, 0xff, 0xff];
        spu_data.i_pxclti = 1;

        parse_pxctli(&mut dec, &spu_data, Some(&mut region));
        let px = &region.picture.planes[0].pixels;
        assert_eq!(&px[..2], &[0, 1]);
        assert!(px[2] >= 4 && px[3] >= 4);
    }
}
