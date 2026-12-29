//! Pure-Rust port of `videolan/vlc` `include/vlc_video_splitter.h`.
//!
//! Upstream provenance:
//! - File: `include/vlc_video_splitter.h` ("video splitter" related structures and functions)
//! - Copyright (C) 2009 Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module defines the structures, traits, and helper functions used by
//! video splitter filters, which split a single input [`Picture`] into one or
//! more output [`Picture`] streams with distinct [`VideoFormat`] descriptors.

use crate::prelude::*;

/// Video format descriptor mirroring `video_format_t` (`<vlc_es.h>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    /// Chroma four-character code (e.g. `I420`, `RV32`).
    pub chroma: VlcFourcc,
    /// Total coded width in pixels.
    pub width: u32,
    /// Total coded height in pixels.
    pub height: u32,
    /// Horizontal crop offset in pixels.
    pub x_offset: u32,
    /// Vertical crop offset in pixels.
    pub y_offset: u32,
    /// Visible width in pixels.
    pub visible_width: u32,
    /// Visible height in pixels.
    pub visible_height: u32,
    /// Bits per pixel (0 means default 32 bpp / 4 bytes per pixel when allocating).
    pub bits_per_pixel: u32,
    /// Sample aspect ratio (`i_sar_num` / `i_sar_den`).
    pub sar: VlcRational,
    /// Frame rate (`i_frame_rate` / `i_frame_rate_base`).
    pub frame_rate: VlcRational,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            x_offset: 0,
            y_offset: 0,
            visible_width: 0,
            visible_height: 0,
            bits_per_pixel: 0,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::new(0, 1),
        }
    }
}

impl VideoFormat {
    /// Creates a new [`VideoFormat`] with visible dimensions equal to coded dimensions.
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            x_offset: 0,
            y_offset: 0,
            visible_width: width,
            visible_height: height,
            bits_per_pixel: 0,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::new(0, 1),
        }
    }

    /// Computes the required single-buffer byte size for this format, checking for overflow.
    pub fn buffer_byte_len(&self) -> VlcResult<usize> {
        if self.width == 0 || self.height == 0 {
            return Err(VlcError::InvalidArg(
                "video format width and height must be non-zero".to_string(),
            ));
        }
        let bpp_bytes: usize = if self.bits_per_pixel == 0 {
            4
        } else {
            (self.bits_per_pixel.div_ceil(8) as usize).max(1)
        };
        let pixels = (self.width as usize)
            .checked_mul(self.height as usize)
            .ok_or(VlcError::NoMem)?;
        pixels.checked_mul(bpp_bytes).ok_or(VlcError::NoMem)
    }
}

/// Decoded video picture buffer mirroring `picture_t` (`<vlc_picture.h>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// Picture format descriptor.
    pub format: VideoFormat,
    /// Backing pixel buffer.
    pub data: Vec<u8>,
    /// Presentation timestamp (`VLC_TICK_INVALID` if unset).
    pub pts: VlcTick,
    /// Force display even if late.
    pub force: bool,
    /// Whether the picture is progressive.
    pub progressive: bool,
    /// Whether top field comes first when interlaced.
    pub top_field_first: bool,
    /// Number of displayed fields (typically 2 for progressive frames).
    pub nb_fields: u32,
}

impl Picture {
    /// Allocates a new zero-initialized [`Picture`] matching `fmt` (`picture_NewFromFormat`).
    pub fn new_from_format(fmt: &VideoFormat) -> VlcResult<Self> {
        let byte_len = fmt.buffer_byte_len()?;
        Ok(Self {
            format: fmt.clone(),
            data: vec![0u8; byte_len],
            pts: VLC_TICK_INVALID,
            force: false,
            progressive: true,
            top_field_first: false,
            nb_fields: 2,
        })
    }
}

/// Window mouse event type (`vlc_window_mouse_event_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WindowMouseEventType {
    /// Pointer moved to `(x, y)`.
    Moved,
    /// Mouse button pressed.
    Pressed,
    /// Mouse button released.
    Released,
    /// Mouse button double-clicked.
    DoubleClick,
}

/// Window mouse event mirroring `struct vlc_window_mouse_event`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct WindowMouseEvent {
    /// Type of mouse event.
    pub event_type: WindowMouseEventType,
    /// Horizontal coordinate in output window pixels.
    pub x: i32,
    /// Vertical coordinate in output window pixels.
    pub y: i32,
    /// Button index or bitmask.
    pub button_mask: u32,
}

/// Configuration key-value pair mirroring `config_chain_t` entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigOption {
    /// Option name.
    pub name: String,
    /// Optional option value (`None` for flag options).
    pub value: Option<String>,
}

/// Structure describing a video splitter output's properties (`video_splitter_output_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoSplitterOutput {
    /// Video format of this split output.
    pub fmt: VideoFormat,
    /// Video output module name (`None` for default, matching `psz_module == NULL`).
    pub psz_module: Option<String>,
}

impl VideoSplitterOutput {
    /// Creates an output descriptor with the given format and optional vout module name.
    pub fn new(fmt: VideoFormat, psz_module: Option<String>) -> Self {
        Self { fmt, psz_module }
    }
}

/// Trait implemented by concrete video splitter modules (`pf_filter`, `mouse`, and `p_sys`).
pub trait VideoSplitterModule {
    /// Initializes the splitter module for `input_fmt` and returns the fixed output descriptors.
    fn open(
        &mut self,
        input_fmt: &VideoFormat,
        cfg: &[ConfigOption],
    ) -> VlcResult<Vec<VideoSplitterOutput>>;

    /// Splits `src` into `dst`, where `dst.len() == outputs.len()`.
    fn filter(
        &mut self,
        outputs: &[VideoSplitterOutput],
        dst: &mut [Picture],
        src: &Picture,
    ) -> VlcResult<()>;

    /// Reports whether this module handles mouse events (`splitter->mouse != NULL`).
    fn has_mouse_handler(&self) -> bool {
        false
    }

    /// Translates/handles a mouse event on output `idx` (`splitter->mouse`).
    fn mouse(&mut self, idx: usize, event: &mut WindowMouseEvent) -> VlcResult<()> {
        let _ = (idx, event);
        Ok(())
    }

    /// Releases module-specific state on splitter teardown.
    fn close(&mut self) {}
}

/// C-style snake_case alias for [`VideoSplitterOutput`].
#[allow(non_camel_case_types)]
pub type video_splitter_output_t = VideoSplitterOutput;

/// C-style snake_case alias for [`VideoSplitter`].
#[allow(non_camel_case_types)]
pub type video_splitter_t = VideoSplitter;

/// Video splitter filter instance mirroring `struct video_splitter_t`.
pub struct VideoSplitter {
    /// Splitter module name passed to `video_splitter_New`.
    pub name: String,
    /// Configuration chain (`p_cfg`).
    pub cfg: Vec<ConfigOption>,
    /// Input video format (`fmt`), immutable after creation.
    fmt: VideoFormat,
    /// Fixed output descriptors (`i_output` / `p_output`), set only during `open()`.
    outputs: Vec<VideoSplitterOutput>,
    /// Active splitter module implementation (`p_module` + `pf_filter` + `mouse` + `p_sys`).
    module: Box<dyn VideoSplitterModule>,
    /// Tracks whether `close()` has already been invoked.
    closed: bool,
}

impl VideoSplitter {
    /// Creates and opens a new [`VideoSplitter`] (`video_splitter_New`).
    ///
    /// Calls `module.open(&fmt, &cfg)` to establish the immutable output list.
    pub fn new(
        name: impl Into<String>,
        fmt: VideoFormat,
        cfg: Vec<ConfigOption>,
        mut module: Box<dyn VideoSplitterModule>,
    ) -> VlcResult<Self> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "video splitter name must not be empty".to_string(),
            ));
        }
        let outputs = module.open(&fmt, &cfg)?;
        if outputs.is_empty() {
            module.close();
            return Err(VlcError::Generic(
                "video splitter module produced zero outputs".to_string(),
            ));
        }
        Ok(Self {
            name,
            cfg,
            fmt,
            outputs,
            module,
            closed: false,
        })
    }

    /// Returns the immutable input [`VideoFormat`] (`splitter->fmt`).
    pub fn input_format(&self) -> &VideoFormat {
        &self.fmt
    }

    /// Returns the number of configured outputs (`splitter->i_output`).
    pub fn output_count(&self) -> usize {
        self.outputs.len()
    }

    /// Returns the immutable slice of output descriptors (`splitter->p_output`).
    pub fn outputs(&self) -> &[VideoSplitterOutput] {
        &self.outputs
    }

    /// Allocates an array of output pictures matching each output format (`video_splitter_NewPicture`).
    ///
    /// If allocating any output picture fails, all previously allocated pictures are released
    /// (dropped) and `Err(VlcError::Generic(...))` is returned, matching `VLC_EGENERIC`.
    pub fn new_pictures(&self) -> VlcResult<Vec<Picture>> {
        let mut pics = Vec::with_capacity(self.outputs.len());
        for out in &self.outputs {
            match Picture::new_from_format(&out.fmt) {
                Ok(pic) => pics.push(pic),
                Err(_) => {
                    pics.clear();
                    return Err(VlcError::Generic("can't get output pictures".to_string()));
                }
            }
        }
        Ok(pics)
    }

    /// Releases a vector of output pictures created by [`Self::new_pictures`] (`video_splitter_DeletePicture`).
    pub fn delete_pictures(&self, pics: &mut Vec<Picture>) {
        pics.clear();
    }

    /// Executes the splitter filter on `src`, writing into `dst` (`video_splitter_Filter`).
    pub fn filter(&mut self, dst: &mut [Picture], src: &Picture) -> VlcResult<()> {
        if dst.len() != self.outputs.len() {
            return Err(VlcError::InvalidArg(format!(
                "expected {} destination pictures, got {}",
                self.outputs.len(),
                dst.len()
            )));
        }
        self.module.filter(&self.outputs, dst, src)
    }

    /// Dispatches a mouse event for output `index` (`video_splitter_Mouse`).
    ///
    /// When the module provides no mouse handler (`splitter->mouse == NULL`),
    /// succeeds immediately without modifying `event`.
    pub fn mouse(&mut self, index: usize, event: &mut WindowMouseEvent) -> VlcResult<()> {
        if !self.module.has_mouse_handler() {
            return Ok(());
        }
        if index >= self.outputs.len() {
            return Err(VlcError::InvalidArg(format!(
                "output index {index} out of range (outputs = {})",
                self.outputs.len()
            )));
        }
        self.module.mouse(index, event)
    }

    /// Closes and drops the video splitter (`video_splitter_Delete`).
    pub fn delete(mut self) {
        if !self.closed {
            self.module.close();
            self.closed = true;
        }
    }
}

impl Drop for VideoSplitter {
    fn drop(&mut self) {
        if !self.closed {
            self.module.close();
            self.closed = true;
        }
    }
}

/// Functional wrapper matching `video_splitter_New`.
pub fn video_splitter_new(
    name: impl Into<String>,
    fmt: VideoFormat,
    cfg: Vec<ConfigOption>,
    module: Box<dyn VideoSplitterModule>,
) -> VlcResult<VideoSplitter> {
    VideoSplitter::new(name, fmt, cfg, module)
}

/// Functional wrapper matching `video_splitter_Delete`.
pub fn video_splitter_delete(splitter: VideoSplitter) {
    splitter.delete();
}

/// Functional wrapper matching `video_splitter_NewPicture`.
pub fn video_splitter_new_picture(splitter: &VideoSplitter) -> VlcResult<Vec<Picture>> {
    splitter.new_pictures()
}

/// Functional wrapper matching `video_splitter_DeletePicture`.
pub fn video_splitter_delete_picture(splitter: &VideoSplitter, pics: &mut Vec<Picture>) {
    splitter.delete_pictures(pics);
}

/// Functional wrapper matching `video_splitter_Filter`.
pub fn video_splitter_filter(
    splitter: &mut VideoSplitter,
    dst: &mut [Picture],
    src: &Picture,
) -> VlcResult<()> {
    splitter.filter(dst, src)
}

/// Functional wrapper matching `video_splitter_Mouse`.
pub fn video_splitter_mouse(
    splitter: &mut VideoSplitter,
    index: usize,
    event: &mut WindowMouseEvent,
) -> VlcResult<()> {
    splitter.mouse(index, event)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };

    struct CloneSplitter {
        count: usize,
        with_mouse: bool,
        closed_flag: Arc<AtomicBool>,
    }

    impl VideoSplitterModule for CloneSplitter {
        fn open(
            &mut self,
            input_fmt: &VideoFormat,
            _cfg: &[ConfigOption],
        ) -> VlcResult<Vec<VideoSplitterOutput>> {
            Ok((0..self.count)
                .map(|i| {
                    VideoSplitterOutput::new(
                        input_fmt.clone(),
                        if i == 0 { None } else { Some("dummy".to_string()) },
                    )
                })
                .collect())
        }

        fn filter(
            &mut self,
            _outputs: &[VideoSplitterOutput],
            dst: &mut [Picture],
            src: &Picture,
        ) -> VlcResult<()> {
            for out_pic in dst.iter_mut() {
                if out_pic.data.len() != src.data.len() {
                    return Err(VlcError::InvalidArg("buffer size mismatch".to_string()));
                }
                out_pic.data.copy_from_slice(&src.data);
                out_pic.pts = src.pts;
            }
            Ok(())
        }

        fn has_mouse_handler(&self) -> bool {
            self.with_mouse
        }

        fn mouse(&mut self, idx: usize, event: &mut WindowMouseEvent) -> VlcResult<()> {
            event.x += (idx as i32) * 100;
            Ok(())
        }

        fn close(&mut self) {
            self.closed_flag.store(true, Ordering::SeqCst);
        }
    }

    struct BadSecondOutputSplitter;

    impl VideoSplitterModule for BadSecondOutputSplitter {
        fn open(
            &mut self,
            input_fmt: &VideoFormat,
            _cfg: &[ConfigOption],
        ) -> VlcResult<Vec<VideoSplitterOutput>> {
            let mut invalid_fmt = input_fmt.clone();
            invalid_fmt.width = 0;
            Ok(vec![
                VideoSplitterOutput::new(input_fmt.clone(), None),
                VideoSplitterOutput::new(invalid_fmt, None),
            ])
        }

        fn filter(
            &mut self,
            _outputs: &[VideoSplitterOutput],
            _dst: &mut [Picture],
            _src: &Picture,
        ) -> VlcResult<()> {
            Ok(())
        }
    }

    #[test]
    fn splitter_new_picture_filter_and_delete() {
        let closed = Arc::new(AtomicBool::new(false));
        let fourcc = VlcFourcc::from_bytes(*b"RV32");
        let fmt = VideoFormat::new(fourcc, 4, 2);

        let mut splitter = video_splitter_new(
            "clone",
            fmt.clone(),
            vec![ConfigOption {
                name: "clone-count".to_string(),
                value: Some("2".to_string()),
            }],
            Box::new(CloneSplitter {
                count: 2,
                with_mouse: false,
                closed_flag: Arc::clone(&closed),
            }),
        )
        .expect("splitter should open");

        assert_eq!(splitter.output_count(), 2);
        assert_eq!(splitter.input_format(), &fmt);
        assert_eq!(splitter.outputs()[0].psz_module, None);
        assert_eq!(splitter.outputs()[1].psz_module.as_deref(), Some("dummy"));

        let mut src = Picture::new_from_format(&fmt).expect("src picture");
        src.pts = vlc_tick_from_ms(42);
        src.data.fill(0x5A);

        let mut dst = video_splitter_new_picture(&splitter).expect("dst pictures");
        assert_eq!(dst.len(), 2);

        video_splitter_filter(&mut splitter, &mut dst, &src).expect("filter succeeds");
        for pic in &dst {
            assert_eq!(pic.pts, vlc_tick_from_ms(42));
            assert!(pic.data.iter().all(|&b| b == 0x5A));
        }

        video_splitter_delete_picture(&splitter, &mut dst);
        assert!(dst.is_empty());

        video_splitter_delete(splitter);
        assert!(closed.load(Ordering::SeqCst));
    }

    #[test]
    fn new_picture_fails_cleanly_on_invalid_output_format() {
        let fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"I420"), 8, 8);
        let splitter = video_splitter_new(
            "broken",
            fmt,
            Vec::new(),
            Box::new(BadSecondOutputSplitter),
        )
        .expect("splitter opens");

        let err = video_splitter_new_picture(&splitter).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
    }

    #[test]
    fn mouse_dispatch_respects_handler_and_bounds() {
        let closed = Arc::new(AtomicBool::new(false));
        let fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"RV32"), 16, 16);

        let mut no_mouse = video_splitter_new(
            "clone",
            fmt.clone(),
            Vec::new(),
            Box::new(CloneSplitter {
                count: 2,
                with_mouse: false,
                closed_flag: Arc::clone(&closed),
            }),
        )
        .unwrap();

        let mut ev = WindowMouseEvent {
            event_type: WindowMouseEventType::Moved,
            x: 10,
            y: 20,
            button_mask: 0,
        };
        video_splitter_mouse(&mut no_mouse, 99, &mut ev).expect("null mouse handler is no-op");
        assert_eq!(ev.x, 10);

        let mut with_mouse = video_splitter_new(
            "wall",
            fmt,
            Vec::new(),
            Box::new(CloneSplitter {
                count: 2,
                with_mouse: true,
                closed_flag: closed,
            }),
        )
        .unwrap();

        video_splitter_mouse(&mut with_mouse, 1, &mut ev).expect("valid index translates mouse");
        assert_eq!(ev.x, 110);

        let oob = video_splitter_mouse(&mut with_mouse, 2, &mut ev).unwrap_err();
        assert!(matches!(oob, VlcError::InvalidArg(_)));
    }

    #[test]
    fn filter_rejects_mismatched_dst_count_and_empty_name() {
        let fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"RV32"), 4, 4);
        let closed = Arc::new(AtomicBool::new(false));

        let empty_name = video_splitter_new(
            "   ",
            fmt.clone(),
            Vec::new(),
            Box::new(CloneSplitter {
                count: 1,
                with_mouse: false,
                closed_flag: Arc::clone(&closed),
            }),
        );
        assert!(matches!(empty_name, Err(VlcError::InvalidArg(_))));

        let mut splitter = video_splitter_new(
            "clone",
            fmt.clone(),
            Vec::new(),
            Box::new(CloneSplitter {
                count: 2,
                with_mouse: false,
                closed_flag: closed,
            }),
        )
        .unwrap();

        let src = Picture::new_from_format(&fmt).unwrap();
        let mut wrong_dst = vec![Picture::new_from_format(&fmt).unwrap()];
        let err = video_splitter_filter(&mut splitter, &mut wrong_dst, &src).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
