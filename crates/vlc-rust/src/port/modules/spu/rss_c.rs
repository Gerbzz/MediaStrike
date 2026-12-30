//! Pure-Rust port of `videolan/vlc` `modules/spu/rss.c` (RSS / Atom feed subpicture filter).
//!
//! Upstream provenance:
//! - Original file: `modules/spu/rss.c` (VideoLAN / VLC)
//! - Authors: Antoine Cellerier, Rémi Duraffort
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//! - Specifications: Atom (RFC 4287), RSS 2.0

use std::fmt;
use std::sync::Mutex;

use crate::prelude::*;

/// Configuration prefix matching `#define CFG_PREFIX "rss-"`.
pub const CFG_PREFIX: &str = "rss-";

/// Default VLC fourcc for YUVA subpictures (`VLC_CODEC_YUVA`).
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");

/// Subpicture alignment bitflags (`SUBPICTURE_ALIGN_*` from `vlc_subpicture.h` / `common.h`).
pub const SUBPICTURE_ALIGN_CENTER: i32 = 0;
pub const SUBPICTURE_ALIGN_LEFT: i32 = 0x1;
pub const SUBPICTURE_ALIGN_RIGHT: i32 = 0x2;
pub const SUBPICTURE_ALIGN_TOP: i32 = 0x4;
pub const SUBPICTURE_ALIGN_BOTTOM: i32 = 0x8;

/// Text style feature flags (`STYLE_NO_DEFAULTS`, `STYLE_HAS_FONT_*`).
pub const STYLE_NO_DEFAULTS: u32 = 0;
pub const STYLE_HAS_FONT_COLOR: u32 = 1 << 0;
pub const STYLE_HAS_FONT_ALPHA: u32 = 1 << 1;

/// Module descriptor help and option strings.
pub const RSS_HELP: &str = "Display a RSS or ATOM Feed on your video";
pub const MSG_TEXT: &str = "Feed URLs";
pub const MSG_LONGTEXT: &str = "RSS/Atom feed '|' (pipe) separated URLs.";
pub const SPEED_TEXT: &str = "Speed of feeds";
pub const SPEED_LONGTEXT: &str = "Speed of the RSS/Atom feeds in microseconds (bigger is slower).";
pub const LENGTH_TEXT: &str = "Max length";
pub const LENGTH_LONGTEXT: &str = "Maximum number of characters displayed on the screen.";
pub const TTL_TEXT: &str = "Refresh time";
pub const TTL_LONGTEXT: &str =
    "Number of seconds between each forced refresh of the feeds. 0 means that the feeds are never updated.";
pub const IMAGE_TEXT: &str = "Feed images";
pub const IMAGE_LONGTEXT: &str = "Display feed images if available.";
pub const SIZE_TEXT: &str = "Font size, pixels";
pub const SIZE_LONGTEXT: &str =
    "Font size, in pixels. Default is 0 (use default font size).";
pub const COLOR_TEXT: &str = "Color";
pub const COLOR_LONGTEXT: &str = "Color of the text that will be rendered on the video. This must be an hexadecimal (like HTML colors). The first two chars are for red, then green, then blue. #000000 = black, #FF0000 = red, #00FF00 = green, #FFFF00 = yellow (red + green), #FFFFFF = white";
pub const TITLE_TEXT: &str = "Title display mode";
pub const TITLE_LONGTEXT: &str =
    "Title display mode. Default is 0 (hidden) if the feed has an image and feed images are enabled, 1 otherwise.";

pub const OPACITY_TEXT: &str = "Opacity";
pub const OPACITY_LONGTEXT: &str =
    "Opacity (inverse of transparency), from 0 for fully transparent to 255 for fully opaque.";
pub const POSX_TEXT: &str = "X offset";
pub const POSY_TEXT: &str = "Y offset";
pub const POSX_LONGTEXT: &str = "X offset, from top-left, or from relative position.";
pub const POSY_LONGTEXT: &str = "Y offset, from top-left, or from relative position.";
pub const POS_TEXT: &str = "Position";
pub const POS_LONGTEXT: &str = "Set the position on the video (-1=absolute, 0=center, 1=left, 2=right, 4=top, 8=bottom; you can also use combinations of these values, e.g. 6 = top-right).";

/// Color palette values (`pi_color_values`).
pub const COLOR_VALUES: [u32; 17] = [
    0xf000_0000,
    0x0000_0000,
    0x0080_8080,
    0x00C0_C0C0,
    0x00FF_FFFF,
    0x0080_0000,
    0x00FF_0000,
    0x00FF_00FF,
    0x00FF_FF00,
    0x0080_8000,
    0x0000_8000,
    0x0000_8080,
    0x0000_FF00,
    0x0080_0080,
    0x0000_0080,
    0x0000_00FF,
    0x0000_FFFF,
];

/// Color palette descriptions (`ppsz_color_descriptions`).
pub const COLOR_DESCRIPTIONS: [&str; 17] = [
    "Default", "Black", "Gray", "Silver", "White", "Maroon", "Red", "Fuchsia", "Yellow", "Olive",
    "Green", "Teal", "Lime", "Purple", "Navy", "Blue", "Aqua",
];

/// Position option values (`pi_pos_values` from `common.h`).
pub const POS_VALUES: [i32; 10] = [
    -1,
    0,
    SUBPICTURE_ALIGN_LEFT,
    SUBPICTURE_ALIGN_RIGHT,
    SUBPICTURE_ALIGN_TOP,
    SUBPICTURE_ALIGN_BOTTOM,
    SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT,
    SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_RIGHT,
    SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_LEFT,
    SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_RIGHT,
];

/// Position option descriptions (`ppsz_pos_descriptions` from `common.h`).
pub const POS_DESCRIPTIONS: [&str; 10] = [
    "Absolute",
    "Center",
    "Left",
    "Right",
    "Top",
    "Bottom",
    "Top-Left",
    "Top-Right",
    "Bottom-Left",
    "Bottom-Right",
];

/// Filter option names (`ppsz_filter_options`).
pub const FILTER_OPTIONS: [&str; 12] = [
    "urls", "x", "y", "position", "opacity", "color", "size", "speed", "length", "ttl", "images",
    "title",
];

/// Title display modes (`enum title_modes`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum TitleMode {
    #[default]
    Default = -1,
    Hide = 0,
    Prepend = 1,
    Scroll = 2,
}

impl TitleMode {
    /// Converts a raw integer option value into a `TitleMode`, falling back to `Default` if invalid.
    pub fn from_i32(val: i32) -> Self {
        match val {
            -1 => Self::Default,
            0 => Self::Hide,
            1 => Self::Prepend,
            2 => Self::Scroll,
            _ => Self::Default,
        }
    }
}

/// Title mode option values (`pi_title_modes`).
pub const TITLE_MODE_VALUES: [i32; 4] = [-1, 0, 1, 2];

/// Title mode option descriptions (`ppsz_title_modes`).
pub const TITLE_MODE_DESCRIPTIONS: [&str; 4] = [
    "Default",
    "Don't show",
    "Always visible",
    "Scroll with feed",
];

/// Converts microseconds to `VlcTick` (`VLC_TICK_FROM_US`).
pub const fn vlc_tick_from_us(us: i64) -> VlcTick {
    us.saturating_mul(CLOCK_FREQ / 1_000_000)
}

/// Minimal text style descriptor mirroring VLC `text_style_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TextStyle {
    pub font_alpha: i32,
    pub font_color: u32,
    pub font_size: i32,
    pub features: u32,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            font_alpha: 255,
            font_color: 0x00FF_FFFF,
            font_size: 0,
            features: STYLE_NO_DEFAULTS,
        }
    }
}

/// Picture buffer metadata mirroring VLC `picture_t` for feed logos/icons.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RssPicture {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub data: Vec<u8>,
}

impl RssPicture {
    /// Creates a new `RssPicture` with full visibility matching the provided dimensions.
    pub fn new(chroma: VlcFourcc, width: u32, height: u32, data: Vec<u8>) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            data,
        }
    }

    /// Computes resized output dimensions matching `LoadPicture` when `font_size > 0`.
    pub fn scaled_dimensions(&self, font_size: i32) -> (u32, u32) {
        if font_size <= 0 || self.visible_height == 0 {
            return (self.visible_width, self.visible_height);
        }
        let target_h = font_size as u32;
        let target_w = ((self.visible_width as u64) * (target_h as u64)
            / (self.visible_height as u64)) as u32;
        (target_w.max(1), target_h)
    }

    /// Resizes a 4-bytes-per-pixel YUVA picture to match `font_size` when `font_size > 0`.
    pub fn resize_for_font_size(&self, font_size: i32) -> VlcResult<Self> {
        if font_size <= 0 {
            return Ok(self.clone());
        }
        if self.visible_height == 0 || self.visible_width == 0 {
            return Err(VlcError::InvalidArg(
                "cannot resize picture with zero visible dimensions".to_string(),
            ));
        }
        let (dst_w, dst_h) = self.scaled_dimensions(font_size);
        let expected_src_bytes = (self.visible_width as usize)
            .saturating_mul(self.visible_height as usize)
            .saturating_mul(4);

        if self.data.is_empty() {
            return Ok(Self {
                chroma: self.chroma,
                width: dst_w,
                height: dst_h,
                visible_width: dst_w,
                visible_height: dst_h,
                data: Vec::new(),
            });
        }
        if self.data.len() < expected_src_bytes {
            return Err(VlcError::Generic(
                "picture buffer smaller than visible YUVA dimensions".to_string(),
            ));
        }

        let mut dst = vec![0u8; (dst_w as usize) * (dst_h as usize) * 4];
        let src_w = self.visible_width as usize;
        let src_h = self.visible_height as usize;
        let dw = dst_w as usize;
        let dh = dst_h as usize;

        for y in 0..dh {
            let sy = (y * src_h) / dh;
            for x in 0..dw {
                let sx = (x * src_w) / dw;
                let si = (sy * src_w + sx) * 4;
                let di = (y * dw + x) * 4;
                dst[di..di + 4].copy_from_slice(&self.data[si..si + 4]);
            }
        }

        Ok(Self {
            chroma: self.chroma,
            width: dst_w,
            height: dst_h,
            visible_width: dst_w,
            visible_height: dst_h,
            data: dst,
        })
    }
}

/// Output subpicture region mirroring `subpicture_region_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SubpictureRegion {
    pub text: Option<String>,
    pub style: Option<TextStyle>,
    pub picture: Option<RssPicture>,
    pub align: i32,
    pub x: i32,
    pub y: i32,
    pub absolute: bool,
    pub in_window: bool,
    pub visible_height: i32,
}

/// Output subpicture mirroring `subpicture_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Subpicture {
    pub regions: Vec<SubpictureRegion>,
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemer: bool,
}

/// Single RSS `<item>` or Atom `<entry>` (`rss_item_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct RssItem {
    pub title: String,
    pub description: Option<String>,
    pub link: Option<String>,
    has_title: bool,
}

impl RssItem {
    /// Creates a new empty `RssItem` with an unset title sentinel.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Parsed RSS or Atom feed (`rss_feed_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct RssFeed {
    pub url: String,
    pub title: String,
    pub description: Option<String>,
    pub link: Option<String>,
    pub image_url: Option<String>,
    pub picture: Option<RssPicture>,
    pub items: Vec<RssItem>,
    has_title: bool,
}

impl RssFeed {
    /// Creates a new feed initialized for `url`, matching `ParseUrls` / `FetchRSS`.
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            title: String::new(),
            description: None,
            link: None,
            image_url: None,
            picture: None,
            items: Vec::new(),
            has_title: false,
        }
    }
}

/// Configuration for the RSS/Atom filter matching `vlc_module_begin()` options.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RssConfig {
    pub urls: String,
    pub x: i32,
    pub y: i32,
    pub position: i32,
    pub opacity: i32,
    pub color: u32,
    pub size: i32,
    pub speed_us: i64,
    pub length: i32,
    pub ttl_sec: i64,
    pub images: bool,
    pub title: TitleMode,
}

impl Default for RssConfig {
    fn default() -> Self {
        Self {
            urls: String::new(),
            x: 0,
            y: 0,
            position: -1,
            opacity: 255,
            color: 0x00FF_FFFF,
            size: 0,
            speed_us: 100_000,
            length: 60,
            ttl_sec: 1800,
            images: true,
            title: TitleMode::Default,
        }
    }
}

impl RssConfig {
    /// Builds an `RssConfig` from key-value pairs using `CFG_PREFIX` or bare option names.
    pub fn from_options<'a, I>(opts: I) -> Self
    where
        I: IntoIterator<Item = (&'a str, &'a VlcValue)>,
    {
        let mut cfg = Self::default();
        for (raw_key, val) in opts {
            let key = raw_key.strip_prefix(CFG_PREFIX).unwrap_or(raw_key);
            match (key, val) {
                ("urls", VlcValue::String(s)) => cfg.urls = s.clone(),
                ("x", VlcValue::Int(v)) => cfg.x = *v as i32,
                ("y", VlcValue::Int(v)) => cfg.y = *v as i32,
                ("position", VlcValue::Int(v)) => cfg.position = *v as i32,
                ("opacity", VlcValue::Int(v)) => cfg.opacity = (*v as i32).clamp(0, 255),
                ("color", VlcValue::Int(v)) => cfg.color = *v as u32,
                ("size", VlcValue::Int(v)) => cfg.size = (*v as i32).clamp(0, 4096),
                ("speed", VlcValue::Int(v)) => cfg.speed_us = *v,
                ("length", VlcValue::Int(v)) => cfg.length = *v as i32,
                ("ttl", VlcValue::Int(v)) => cfg.ttl_sec = (*v).max(0),
                ("images", VlcValue::Bool(b)) => cfg.images = *b,
                ("title", VlcValue::Int(v)) => cfg.title = TitleMode::from_i32(*v as i32),
                _ => {}
            }
        }
        cfg
    }
}

/// Optional transport/image loader abstraction for `FetchRSS` / `Fetch`.
pub trait RssFetcher {
    /// Fetches raw XML bytes/text for the given feed URL.
    fn fetch_feed_xml(&self, url: &str) -> VlcResult<String>;

    /// Optionally fetches an image at `url` (decoded into YUVA if available).
    fn load_picture(&self, _url: &str) -> Option<RssPicture> {
        None
    }
}

/// Internal synchronized state corresponding to `filter_sys_t`.
#[derive(Debug, Clone)]
struct RssState {
    fetched: bool,
    xoff: i32,
    yoff: i32,
    pos: i32,
    speed: VlcTick,
    length: i32,
    marquee: String,
    style: TextStyle,
    last_date: VlcTick,
    feeds: Vec<RssFeed>,
    images: bool,
    title_mode: TitleMode,
    ttl: VlcTick,
    cur_feed: usize,
    cur_item: isize,
    cur_char: isize,
    warnings: Vec<String>,
}

impl RssState {
    fn init_current_context(&mut self) {
        self.cur_feed = 0;
        self.cur_item = if self.title_mode == TitleMode::Scroll {
            -1
        } else {
            0
        };
        /* Set current char to -1 such that it is increased to 0 in the first run
         * for displaying text */
        self.cur_char = -1;
    }

    fn switch_to_next_feed(&mut self) {
        if !self.feeds.is_empty() {
            self.cur_feed = (self.cur_feed + 1) % self.feeds.len();
        }
    }
}

/// Pure-Rust RSS / Atom subpicture source filter (`filter_t` + `filter_sys_t`).
pub struct RssFilter {
    state: Mutex<RssState>,
}

impl fmt::Debug for RssFilter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RssFilter").finish_non_exhaustive()
    }
}

impl RssFilter {
    /// Creates a new `RssFilter` from configuration, matching `CreateFilter`.
    pub fn create(config: &RssConfig) -> VlcResult<Self> {
        if config.urls.is_empty() {
            return Err(VlcError::Generic(
                "The list of urls must not be empty".to_string(),
            ));
        }
        if config.length < 0 {
            return Err(VlcError::InvalidArg(
                "length must be non-negative".to_string(),
            ));
        }

        let feeds = parse_urls(&config.urls)?;
        let ttl_sec = config.ttl_sec.max(0);
        let style = TextStyle {
            font_alpha: config.opacity,
            font_color: config.color,
            font_size: config.size,
            features: STYLE_HAS_FONT_ALPHA | STYLE_HAS_FONT_COLOR,
        };

        let mut warnings = Vec::new();
        if config.images && style.font_size == -1 {
            warnings.push(
                "rss-size wasn't specified. Feed images will thus be displayed without being resized"
                    .to_string(),
            );
        }

        let mut state = RssState {
            fetched: false,
            xoff: config.x,
            yoff: config.y,
            pos: config.position,
            speed: vlc_tick_from_us(config.speed_us),
            length: config.length,
            marquee: String::with_capacity((config.length as usize).saturating_add(1)),
            style,
            last_date: VLC_TICK_INVALID,
            feeds,
            images: config.images,
            title_mode: config.title,
            ttl: vlc_tick_from_sec(ttl_sec),
            cur_feed: 0,
            cur_item: 0,
            cur_char: -1,
            warnings,
        };
        state.init_current_context();

        Ok(Self {
            state: Mutex::new(state),
        })
    }

    /// Returns the configured refresh interval (`ttl`) as a `VlcTick`.
    pub fn refresh_interval(&self) -> VlcTick {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.ttl
    }

    /// Returns any non-fatal warnings emitted during initialization or fetch.
    pub fn warnings(&self) -> Vec<String> {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.warnings.clone()
    }

    /// Returns a snapshot of the currently stored feeds.
    pub fn feeds(&self) -> Vec<RssFeed> {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.feeds.clone()
    }

    /// Returns the last generated marquee string.
    pub fn current_marquee(&self) -> String {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.marquee.clone()
    }

    /// Replaces the current feeds with pre-parsed feeds and resets scrolling context (like `Fetch`).
    pub fn apply_fetched_feeds(&self, feeds: Vec<RssFeed>) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.feeds = feeds;
        guard.fetched = true;
        guard.init_current_context();
    }

    /// Fetches and parses all configured feeds using `fetcher`, matching `FetchRSS` + `Fetch`.
    pub fn fetch(&self, fetcher: &dyn RssFetcher) -> VlcResult<()> {
        let (urls, load_images, font_size) = {
            let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let urls: Vec<String> = guard.feeds.iter().map(|f| f.url.clone()).collect();
            (urls, guard.images, guard.style.font_size)
        };

        let mut new_feeds = Vec::with_capacity(urls.len());
        for url in urls {
            let mut feed = RssFeed::new(url);
            let xml = fetcher.fetch_feed_xml(&feed.url)?;
            parse_feed_xml(&xml, &mut feed)?;

            if load_images && feed.picture.is_none() {
                if let Some(ref img_url) = feed.image_url {
                    if let Some(pic) = fetcher.load_picture(img_url) {
                        feed.picture = if font_size > 0 {
                            pic.resize_for_font_size(font_size).ok()
                        } else {
                            Some(pic)
                        };
                    }
                }
            }
            new_feeds.push(feed);
        }

        self.apply_fetched_feeds(new_feeds);
        Ok(())
    }

    /// Advances the marquee state and outputs a `Subpicture` when due, matching `Filter()`.
    pub fn filter(&self, date: VlcTick) -> Option<Subpicture> {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());

        if !s.fetched && !s.feeds.is_empty() {
            return None;
        }
        if s.feeds.is_empty() {
            return None;
        }

        let cur_feed_idx = s.cur_feed;
        if s.feeds[cur_feed_idx].items.is_empty() {
            s.switch_to_next_feed();
            return None;
        }

        let initial_item = if s.title_mode == TitleMode::Scroll {
            -1
        } else {
            0
        };
        let speed_mult: i64 = if s.cur_char <= 0 && s.cur_item == initial_item {
            5
        } else {
            1
        };
        let next_tick = s.last_date.saturating_add(speed_mult.saturating_mul(s.speed));
        if next_tick > date {
            return None;
        }

        s.last_date = date;
        s.cur_char += 1;

        let end_of_title = {
            let feed = &s.feeds[s.cur_feed];
            let char_idx = s.cur_char.max(0) as usize;
            if s.cur_item == -1 {
                char_idx >= feed.title.len()
            } else {
                let item_idx = s.cur_item as usize;
                item_idx >= feed.items.len() || char_idx >= feed.items[item_idx].title.len()
            }
        };

        if end_of_title {
            s.cur_char = 0;
            s.cur_item += 1;
            let items_len = s.feeds[s.cur_feed].items.len() as isize;
            if s.cur_item >= items_len {
                s.cur_item = if s.title_mode == TitleMode::Scroll {
                    -1
                } else {
                    0
                };
                s.switch_to_next_feed();
            }
        }

        let feed = &s.feeds[s.cur_feed];
        if feed.items.is_empty() {
            return None;
        }

        let mut i_item = s.cur_item;
        let cur_char = s.cur_char.max(0) as usize;
        let max_bytes = (s.length.max(0) as usize).saturating_sub(1);
        let target_len = s.length.max(0) as usize;

        let mut buf = Vec::with_capacity(target_len);
        let has_pic = feed.picture.is_some();

        if (has_pic && s.title_mode == TitleMode::Default) || s.title_mode == TitleMode::Hide {
            if let Some(item) = i_item.try_into().ok().and_then(|idx: usize| feed.items.get(idx)) {
                append_bytes_clamped(&mut buf, max_bytes, slice_from_byte(&item.title, cur_char));
            }
        } else if (!has_pic && s.title_mode == TitleMode::Default)
            || s.title_mode == TitleMode::Prepend
        {
            if let Some(item) = i_item.try_into().ok().and_then(|idx: usize| feed.items.get(idx)) {
                append_bytes_clamped(&mut buf, max_bytes, feed.title.as_bytes());
                append_bytes_clamped(&mut buf, max_bytes, b" : ");
                append_bytes_clamped(&mut buf, max_bytes, slice_from_byte(&item.title, cur_char));
            }
        } else if i_item == -1 {
            append_bytes_clamped(&mut buf, max_bytes, slice_from_byte(&feed.title, cur_char));
            append_bytes_clamped(&mut buf, max_bytes, b" : ");
            if let Some(first_item) = feed.items.first() {
                append_bytes_clamped(&mut buf, max_bytes, first_item.title.as_bytes());
            }
            // Set i_item to 0 as the first item title was already printed.
            i_item = 0;
        } else if let Some(item) = i_item.try_into().ok().and_then(|idx: usize| feed.items.get(idx))
        {
            append_bytes_clamped(&mut buf, max_bytes, slice_from_byte(&item.title, cur_char));
        }

        while buf.len() < target_len {
            i_item += 1;
            let Ok(next_idx) = usize::try_from(i_item) else {
                break;
            };
            if next_idx >= feed.items.len() {
                break;
            }
            append_bytes_clamped(&mut buf, max_bytes, b" - ");
            append_bytes_clamped(&mut buf, max_bytes, feed.items[next_idx].title.as_bytes());
        }

        let marquee = sanitize_utf8_to_spaces(&buf);

        let (align, absolute, in_window) = if s.pos < 0 {
            (
                SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_TOP,
                true,
                false,
            )
        } else {
            (s.pos, false, false)
        };

        let visible_height = if s.style.font_size > 0 {
            s.style.font_size
        } else {
            0
        };

        let mut text_region = SubpictureRegion {
            text: Some(marquee.clone()),
            style: Some(s.style.clone()),
            picture: None,
            align,
            x: s.xoff,
            y: s.yoff,
            absolute,
            in_window,
            visible_height,
        };

        let mut regions = Vec::with_capacity(if feed.picture.is_some() { 2 } else { 1 });
        if let Some(ref pic) = feed.picture {
            let pic_region = SubpictureRegion {
                text: None,
                style: None,
                picture: Some(pic.clone()),
                align: SUBPICTURE_ALIGN_CENTER,
                x: text_region.x,
                y: text_region.y,
                absolute: false,
                in_window: false,
                visible_height: 0,
            };
            // Offset text to display right next to the image
            text_region.x = text_region.x.saturating_add(pic.visible_width as i32);
            regions.push(text_region);
            regions.push(pic_region);
        } else {
            regions.push(text_region);
        }

        s.marquee = marquee;

        Some(Subpicture {
            regions,
            start: date,
            stop: VLC_TICK_INVALID,
            ephemer: true,
        })
    }
}

/// Splits pipe-separated feed URLs into initialized `RssFeed` descriptors (`ParseUrls`).
pub fn parse_urls(urls: &str) -> VlcResult<Vec<RssFeed>> {
    if urls.is_empty() {
        return Err(VlcError::Generic(
            "The list of urls must not be empty".to_string(),
        ));
    }
    Ok(urls.split('|').map(RssFeed::new).collect())
}

/// Trims leading and trailing ASCII whitespace `' '`, `'\t'`, `'\n'`, `'\r'` (`removeWhiteChars`).
pub fn remove_white_chars(src: &str) -> String {
    src.trim_matches([' ', '\t', '\n', '\r']).to_string()
}

/// Parses an RSS 2.0 or Atom XML document into `feed`, matching `ParseFeed`.
pub fn parse_feed_xml(xml: &str, feed: &mut RssFeed) -> VlcResult<()> {
    let mut eltname: Option<String> = None;
    let mut is_item = false;
    let mut is_image = false;

    for token in tokenize_xml(xml)? {
        match token {
            XmlToken::StartElem {
                name,
                attrs,
                self_closing,
            } => {
                eltname = Some(name.clone());

                if name == "item" || name == "entry" {
                    is_item = true;
                    feed.items.push(RssItem::new());
                } else if name == "image" {
                    is_image = true;
                } else if name == "link" {
                    let mut rel: Option<String> = None;
                    let mut href: Option<String> = None;
                    for (attr_name, attr_val) in attrs {
                        if attr_name == "rel" {
                            rel = Some(attr_val);
                        } else if attr_name == "href" {
                            href = Some(attr_val);
                        }
                    }

                    if let (Some(rel), Some(href)) = (rel, href) {
                        if rel == "alternate" && !is_item && !is_image && feed.link.is_none() {
                            feed.link = Some(href);
                        } else if (rel == "logo" || rel == "icon")
                            && !is_item
                            && !is_image
                            && feed.image_url.is_none()
                        {
                            feed.image_url = Some(href);
                        }
                    }
                }

                if self_closing {
                    eltname = None;
                    if name == "item" || name == "entry" {
                        is_item = false;
                    } else if name == "image" {
                        is_image = false;
                    }
                }
            }
            XmlToken::EndElem { name } => {
                eltname = None;
                if name == "item" || name == "entry" {
                    is_item = false;
                } else if name == "image" {
                    is_image = false;
                }
            }
            XmlToken::Text(raw_text) => {
                let Some(ref elt) = eltname else {
                    continue;
                };
                let eltvalue = remove_white_chars(&raw_text);

                if is_item {
                    if let Some(item) = feed.items.last_mut() {
                        if elt == "title" && !item.has_title {
                            item.title = eltvalue;
                            item.has_title = true;
                        } else if elt == "link" && item.link.is_none() {
                            item.link = Some(eltvalue);
                        } else if (elt == "description" || elt == "summary")
                            && item.description.is_none()
                        {
                            item.description = Some(eltvalue);
                        }
                    }
                } else if is_image {
                    if elt == "url" && feed.image_url.is_none() {
                        feed.image_url = Some(eltvalue);
                    }
                } else if elt == "title" && !feed.has_title {
                    feed.title = eltvalue;
                    feed.has_title = true;
                } else if elt == "link" && feed.link.is_none() {
                    feed.link = Some(eltvalue);
                } else if (elt == "description" || elt == "subtitle") && feed.description.is_none()
                {
                    feed.description = Some(eltvalue);
                } else if (elt == "logo" || elt == "icon") && feed.image_url.is_none() {
                    feed.image_url = Some(eltvalue);
                }
            }
        }
    }

    Ok(())
}

fn slice_from_byte(s: &str, offset: usize) -> &[u8] {
    let bytes = s.as_bytes();
    if offset >= bytes.len() {
        &[]
    } else {
        &bytes[offset..]
    }
}

fn append_bytes_clamped(dst: &mut Vec<u8>, max_len: usize, src: &[u8]) {
    let remaining = max_len.saturating_sub(dst.len());
    if remaining == 0 || src.is_empty() {
        return;
    }
    let take = src.len().min(remaining);
    dst.extend_from_slice(&src[..take]);
}

/// Replaces any split or invalid UTF-8 byte sequence with ASCII spaces (`' '`),
/// matching `rss.c`'s `EnsureUTF8` + `' '` substitution pass.
fn sanitize_utf8_to_spaces(mut bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    while !bytes.is_empty() {
        match std::str::from_utf8(bytes) {
            Ok(valid) => {
                out.push_str(valid);
                break;
            }
            Err(err) => {
                let valid_len = err.valid_up_to();
                if valid_len > 0 {
                    if let Ok(prefix) = std::str::from_utf8(&bytes[..valid_len]) {
                        out.push_str(prefix);
                    }
                }
                let bad_len = err.error_len().unwrap_or(bytes.len() - valid_len);
                for _ in 0..bad_len {
                    out.push(' ');
                }
                bytes = &bytes[valid_len + bad_len..];
            }
        }
    }
    out
}

#[derive(Debug, Clone, Eq, PartialEq)]
enum XmlToken {
    StartElem {
        name: String,
        attrs: Vec<(String, String)>,
        self_closing: bool,
    },
    EndElem {
        name: String,
    },
    Text(String),
}

fn push_text_token(tokens: &mut Vec<XmlToken>, text: String) {
    if let Some(XmlToken::Text(prev)) = tokens.last_mut() {
        prev.push_str(&text);
    } else {
        tokens.push(XmlToken::Text(text));
    }
}

fn tokenize_xml(xml: &str) -> VlcResult<Vec<XmlToken>> {
    let mut tokens = Vec::new();
    let mut rest = xml;

    while !rest.is_empty() {
        if let Some(lt) = rest.find('<') {
            if lt > 0 {
                let text = unescape_xml(&rest[..lt]);
                push_text_token(&mut tokens, text);
            }
            rest = &rest[lt..];

            if let Some(after_cdata) = rest.strip_prefix("<![CDATA[") {
                let Some(end) = after_cdata.find("]]>") else {
                    return Err(VlcError::Generic("unterminated XML CDATA section".to_string()));
                };
                push_text_token(&mut tokens, after_cdata[..end].to_string());
                rest = &after_cdata[end + 3..];
            } else if let Some(after_comment) = rest.strip_prefix("<!--") {
                let Some(end) = after_comment.find("-->") else {
                    return Err(VlcError::Generic("unterminated XML comment".to_string()));
                };
                rest = &after_comment[end + 3..];
            } else if let Some(after_pi) = rest.strip_prefix("<?") {
                let Some(end) = after_pi.find("?>") else {
                    return Err(VlcError::Generic(
                        "unterminated XML processing instruction".to_string(),
                    ));
                };
                rest = &after_pi[end + 2..];
            } else if let Some(after_decl) = rest.strip_prefix("<!") {
                let Some(end) = after_decl.find('>') else {
                    return Err(VlcError::Generic(
                        "unterminated XML declaration".to_string(),
                    ));
                };
                rest = &after_decl[end + 1..];
            } else if let Some(after_close) = rest.strip_prefix("</") {
                let Some(end) = after_close.find('>') else {
                    return Err(VlcError::Generic("unterminated XML end tag".to_string()));
                };
                let name = after_close[..end].trim().to_string();
                tokens.push(XmlToken::EndElem { name });
                rest = &after_close[end + 1..];
            } else {
                let after_open = &rest[1..];
                let Some(end) = find_tag_end(after_open) else {
                    return Err(VlcError::Generic("unterminated XML start tag".to_string()));
                };
                let inner = &after_open[..end];
                let (self_closing, body) = if let Some(stripped) = inner.strip_suffix('/') {
                    (true, stripped)
                } else {
                    (false, inner)
                };
                let (name, attrs) = parse_tag_and_attrs(body);
                if !name.is_empty() {
                    tokens.push(XmlToken::StartElem {
                        name,
                        attrs,
                        self_closing,
                    });
                }
                rest = &after_open[end + 1..];
            }
        } else {
            push_text_token(&mut tokens, unescape_xml(rest));
            break;
        }
    }

    Ok(tokens)
}

fn find_tag_end(s: &str) -> Option<usize> {
    let mut quote: Option<char> = None;
    for (idx, ch) in s.char_indices() {
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => {}
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch == '>' => return Some(idx),
            None => {}
        }
    }
    None
}

fn parse_tag_and_attrs(body: &str) -> (String, Vec<(String, String)>) {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return (String::new(), Vec::new());
    }

    let name_end = trimmed
        .find(|c: char| c.is_ascii_whitespace())
        .unwrap_or(trimmed.len());
    let name = trimmed[..name_end].to_string();
    let mut rest = trimmed[name_end..].trim_start();
    let mut attrs = Vec::new();

    while !rest.is_empty() {
        let Some(eq_idx) = rest.find('=') else {
            break;
        };
        let attr_name = rest[..eq_idx].trim().to_string();
        rest = rest[eq_idx + 1..].trim_start();

        let first_quote = rest.chars().next().filter(|&c| c == '"' || c == '\'');
        let attr_val = if let Some(first) = first_quote {
            let after_quote = &rest[first.len_utf8()..];
            if let Some(close_idx) = after_quote.find(first) {
                let raw = &after_quote[..close_idx];
                rest = after_quote[close_idx + first.len_utf8()..].trim_start();
                unescape_xml(raw)
            } else {
                rest = "";
                String::new()
            }
        } else {
            let val_end = rest
                .find(|c: char| c.is_ascii_whitespace())
                .unwrap_or(rest.len());
            let raw = &rest[..val_end];
            rest = rest[val_end..].trim_start();
            unescape_xml(raw)
        };

        if !attr_name.is_empty() {
            attrs.push((attr_name, attr_val));
        }
    }

    (name, attrs)
}

fn unescape_xml(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after_amp = &rest[amp + 1..];
        if let Some(semi) = after_amp.find(';') {
            let entity = &after_amp[..semi];
            let decoded = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                    u32::from_str_radix(&entity[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                }
                _ if entity.starts_with('#') => entity[1..].parse::<u32>().ok().and_then(char::from_u32),
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
            } else {
                out.push('&');
                out.push_str(entity);
                out.push(';');
            }
            rest = &after_amp[semi + 1..];
        } else {
            out.push('&');
            rest = after_amp;
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockFetcher {
        xml: String,
        pic: Option<RssPicture>,
    }

    impl RssFetcher for MockFetcher {
        fn fetch_feed_xml(&self, _url: &str) -> VlcResult<String> {
            Ok(self.xml.clone())
        }

        fn load_picture(&self, _url: &str) -> Option<RssPicture> {
            self.pic.clone()
        }
    }

    #[test]
    fn parse_urls_and_trim_whitespace() {
        assert!(parse_urls("").is_err());
        let feeds = parse_urls("https://a.example/rss|https://b.example/atom").unwrap();
        assert_eq!(feeds.len(), 2);
        assert_eq!(feeds[0].url, "https://a.example/rss");
        assert_eq!(feeds[1].url, "https://b.example/atom");
        assert_eq!(remove_white_chars(" \t\nHello World\r\n "), "Hello World");
        assert_eq!(remove_white_chars("   \t\r\n  "), "");
    }

    #[test]
    fn parse_rss_and_atom_feeds() {
        let rss_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
        <rss version="2.0">
          <channel>
            <title>  VLC News  </title>
            <link>https://videolan.org</link>
            <description>Media updates</description>
            <image><url>https://videolan.org/logo.png</url></image>
            <item>
              <title>Release &amp; Notes</title>
              <link>https://videolan.org/1</link>
              <description><![CDATA[First item]]></description>
            </item>
            <item>
              <title>Second Item</title>
            </item>
          </channel>
        </rss>"#;

        let mut rss_feed = RssFeed::new("https://videolan.org/rss");
        parse_feed_xml(rss_xml, &mut rss_feed).unwrap();
        assert_eq!(rss_feed.title, "VLC News");
        assert_eq!(rss_feed.link.as_deref(), Some("https://videolan.org"));
        assert_eq!(rss_feed.image_url.as_deref(), Some("https://videolan.org/logo.png"));
        assert_eq!(rss_feed.items.len(), 2);
        assert_eq!(rss_feed.items[0].title, "Release & Notes");
        assert_eq!(rss_feed.items[0].description.as_deref(), Some("First item"));

        let atom_xml = r#"<feed xmlns="http://www.w3.org/2005/Atom">
          <title>Atom Feed</title>
          <subtitle>Atom Sub</subtitle>
          <link rel="alternate" href="https://example.org/"/>
          <link rel="icon" href="https://example.org/icon.png"/>
          <entry>
            <title>Entry One</title>
            <summary>Summary One</summary>
          </entry>
        </feed>"#;

        let mut atom_feed = RssFeed::new("https://example.org/atom");
        parse_feed_xml(atom_xml, &mut atom_feed).unwrap();
        assert_eq!(atom_feed.title, "Atom Feed");
        assert_eq!(atom_feed.description.as_deref(), Some("Atom Sub"));
        assert_eq!(atom_feed.link.as_deref(), Some("https://example.org/"));
        assert_eq!(atom_feed.image_url.as_deref(), Some("https://example.org/icon.png"));
        assert_eq!(atom_feed.items.len(), 1);
        assert_eq!(atom_feed.items[0].title, "Entry One");
    }

    #[test]
    fn filter_marquee_scrolling_and_image_offset() {
        let cfg = RssConfig {
            urls: "https://example.org/rss".to_string(),
            x: 10,
            y: 20,
            position: -1,
            opacity: 200,
            color: 0x00FF_0000,
            size: 16,
            speed_us: 1_000,
            length: 25,
            ttl_sec: 60,
            images: true,
            title: TitleMode::Default,
        };
        let filter = RssFilter::create(&cfg).unwrap();
        assert_eq!(filter.refresh_interval(), vlc_tick_from_sec(60));

        // Before fetch, Filter returns None.
        assert!(filter.filter(10_000).is_none());

        let fetcher = MockFetcher {
            xml: "<rss><channel><title>Feed</title><image><url>https://ex/i.png</url></image><item><title>Alpha</title></item><item><title>Beta</title></item></channel></rss>".to_string(),
            pic: Some(RssPicture::new(
                VLC_CODEC_YUVA,
                32,
                32,
                vec![0xFF; 32 * 32 * 4],
            )),
        };
        filter.fetch(&fetcher).unwrap();

        // First char waits 5 * speed (5_000).
        assert!(filter.filter(4_000).is_none());
        let spu1 = filter.filter(5_000).expect("first subpicture");
        assert!(spu1.ephemer);
        assert_eq!(spu1.start, 5_000);
        assert_eq!(spu1.stop, VLC_TICK_INVALID);
        assert_eq!(spu1.regions.len(), 2);
        // Image resized to font_size=16 keeps 1:1 aspect ratio -> width 16.
        assert_eq!(spu1.regions[0].text.as_deref(), Some("Alpha - Beta"));
        assert_eq!(spu1.regions[0].x, 10 + 16);
        assert_eq!(spu1.regions[0].y, 20);
        assert!(spu1.regions[0].absolute);
        assert_eq!(
            spu1.regions[0].align,
            SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_TOP
        );
        assert_eq!(spu1.regions[1].x, 10);
        assert_eq!(spu1.regions[1].picture.as_ref().unwrap().visible_width, 16);

        // At cur_char == 0 (start of feed), feed holds for 5 * speed (5_000) before scrolling.
        assert!(filter.filter(9_500).is_none());
        let spu2 = filter.filter(10_000).expect("second subpicture");
        assert_eq!(spu2.regions[0].text.as_deref(), Some("lpha - Beta"));

        // Subsequent characters advance after 1 * speed (1_000).
        assert!(filter.filter(10_500).is_none());
        let spu3 = filter.filter(11_000).expect("third subpicture");
        assert_eq!(spu3.regions[0].text.as_deref(), Some("pha - Beta"));
    }

    #[test]
    fn sanitize_split_utf8_bytes_to_spaces() {
        let mut bytes = "Café".as_bytes().to_vec();
        // Split the 2-byte 'é' (0xC3 0xA9) by dropping the trailing byte.
        bytes.pop();
        assert_eq!(sanitize_utf8_to_spaces(&bytes), "Caf ");
        // Leading continuation byte also becomes a space.
        let leading_cont = &"éx".as_bytes()[1..];
        assert_eq!(sanitize_utf8_to_spaces(leading_cont), " x");
    }
}
