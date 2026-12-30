//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/tests/NSStringHelpersTest.m`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/tests/NSStringHelpersTest.m` (with supporting helper
//!   definitions from `modules/gui/macosx/extensions/NSString+Helpers.h`,
//!   `modules/gui/macosx/extensions/NSString+Helpers.m`, `include/vlc_actions.h`,
//!   `include/vlc_tick.h`, and `src/text/strings.c`).
//! - Copyright (C) 2002-2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra, Jon Lech Johansen, Christophe Massiot, Derk-Jan Hartman,
//!   Felix Paul Kühne, Marvin Scholz, David Fuhrmann, Sigmund Augdal Helberg, Vincent Seguin
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`) /
//!   GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`).

use std::fs;
use std::path::Path;

use crate::prelude::*;

// ============================================================================
// Disc / Volume Type Constants (`NSString+Helpers.h` / `.m`)
// ============================================================================

pub const K_VLC_MEDIA_AUDIO_CD: &str = "AudioCD";
pub const K_VLC_MEDIA_DVD: &str = "DVD";
pub const K_VLC_MEDIA_AUDIO_DVD: &str = "AudioDVD";
pub const K_VLC_MEDIA_VCD: &str = "VCD";
pub const K_VLC_MEDIA_SVCD: &str = "SVCD";
pub const K_VLC_MEDIA_BD: &str = "Blu-ray";
pub const K_VLC_MEDIA_VIDEO_TS_FOLDER: &str = "VIDEO_TS";
pub const K_VLC_MEDIA_BDMV_FOLDER: &str = "BDMV";
pub const K_VLC_MEDIA_UNKNOWN: &str = "Unknown";

// ============================================================================
// VLC Key Constants (`include/vlc_actions.h`)
// ============================================================================

pub const KEY_UNSET: u32 = 0x0000_0000;
pub const KEY_BACKSPACE: u32 = 0x08;
pub const KEY_TAB: u32 = 0x09;
pub const KEY_ENTER: u32 = 0x0D;
pub const KEY_ESC: u32 = 0x1B;
pub const KEY_LEFT: u32 = 0x0020_0000;
pub const KEY_RIGHT: u32 = 0x0021_0000;
pub const KEY_UP: u32 = 0x0022_0000;
pub const KEY_DOWN: u32 = 0x0023_0000;

pub const fn key_f(n: u32) -> u32 {
    0x0023_0000 + (n << 16)
}

pub const KEY_F1: u32 = key_f(1);
pub const KEY_F2: u32 = key_f(2);
pub const KEY_F3: u32 = key_f(3);
pub const KEY_F4: u32 = key_f(4);
pub const KEY_F5: u32 = key_f(5);
pub const KEY_F6: u32 = key_f(6);
pub const KEY_F7: u32 = key_f(7);
pub const KEY_F8: u32 = key_f(8);
pub const KEY_F9: u32 = key_f(9);
pub const KEY_F10: u32 = key_f(10);
pub const KEY_F11: u32 = key_f(11);
pub const KEY_F12: u32 = key_f(12);

pub const KEY_HOME: u32 = 0x0047_0000;
pub const KEY_END: u32 = 0x0048_0000;
pub const KEY_INSERT: u32 = 0x0049_0000;
pub const KEY_DELETE: u32 = 0x004A_0000;
pub const KEY_MENU: u32 = 0x004B_0000;
pub const KEY_PAGEUP: u32 = 0x004C_0000;
pub const KEY_PAGEDOWN: u32 = 0x004D_0000;

// ============================================================================
// AppKit Key & Modifier Constants (`NSEvent.h` / `NSText.h`)
// ============================================================================

pub const NS_ENTER_CHARACTER: u16 = 0x0003;
pub const NS_BACKSPACE_CHARACTER: u16 = 0x0008;
pub const NS_TAB_CHARACTER: u16 = 0x0009;
pub const NS_CARRIAGE_RETURN_CHARACTER: u16 = 0x000D;
pub const NS_DELETE_CHARACTER: u16 = 0x007F;

pub const NS_UP_ARROW_FUNCTION_KEY: u16 = 0xF700;
pub const NS_DOWN_ARROW_FUNCTION_KEY: u16 = 0xF701;
pub const NS_LEFT_ARROW_FUNCTION_KEY: u16 = 0xF702;
pub const NS_RIGHT_ARROW_FUNCTION_KEY: u16 = 0xF703;
pub const NS_F1_FUNCTION_KEY: u16 = 0xF704;
pub const NS_F2_FUNCTION_KEY: u16 = 0xF705;
pub const NS_F3_FUNCTION_KEY: u16 = 0xF706;
pub const NS_F4_FUNCTION_KEY: u16 = 0xF707;
pub const NS_F5_FUNCTION_KEY: u16 = 0xF708;
pub const NS_F6_FUNCTION_KEY: u16 = 0xF709;
pub const NS_F7_FUNCTION_KEY: u16 = 0xF70A;
pub const NS_F8_FUNCTION_KEY: u16 = 0xF70B;
pub const NS_F9_FUNCTION_KEY: u16 = 0xF70C;
pub const NS_F10_FUNCTION_KEY: u16 = 0xF70D;
pub const NS_F11_FUNCTION_KEY: u16 = 0xF70E;
pub const NS_F12_FUNCTION_KEY: u16 = 0xF70F;
pub const NS_INSERT_FUNCTION_KEY: u16 = 0xF727;
pub const NS_HOME_FUNCTION_KEY: u16 = 0xF729;
pub const NS_END_FUNCTION_KEY: u16 = 0xF72B;
pub const NS_PAGE_UP_FUNCTION_KEY: u16 = 0xF72C;
pub const NS_PAGE_DOWN_FUNCTION_KEY: u16 = 0xF72D;
pub const NS_MENU_FUNCTION_KEY: u16 = 0xF735;

pub const NS_EVENT_MODIFIER_FLAG_SHIFT: u32 = 1 << 17;
pub const NS_EVENT_MODIFIER_FLAG_CONTROL: u32 = 1 << 18;
pub const NS_EVENT_MODIFIER_FLAG_OPTION: u32 = 1 << 19;
pub const NS_EVENT_MODIFIER_FLAG_COMMAND: u32 = 1 << 20;

const NSKEYS_TO_VLCKEYS: &[(u16, u32)] = &[
    (NS_UP_ARROW_FUNCTION_KEY, KEY_UP),
    (NS_DOWN_ARROW_FUNCTION_KEY, KEY_DOWN),
    (NS_LEFT_ARROW_FUNCTION_KEY, KEY_LEFT),
    (NS_RIGHT_ARROW_FUNCTION_KEY, KEY_RIGHT),
    (NS_F1_FUNCTION_KEY, KEY_F1),
    (NS_F2_FUNCTION_KEY, KEY_F2),
    (NS_F3_FUNCTION_KEY, KEY_F3),
    (NS_F4_FUNCTION_KEY, KEY_F4),
    (NS_F5_FUNCTION_KEY, KEY_F5),
    (NS_F6_FUNCTION_KEY, KEY_F6),
    (NS_F7_FUNCTION_KEY, KEY_F7),
    (NS_F8_FUNCTION_KEY, KEY_F8),
    (NS_F9_FUNCTION_KEY, KEY_F9),
    (NS_F10_FUNCTION_KEY, KEY_F10),
    (NS_F11_FUNCTION_KEY, KEY_F11),
    (NS_F12_FUNCTION_KEY, KEY_F12),
    (NS_INSERT_FUNCTION_KEY, KEY_INSERT),
    (NS_HOME_FUNCTION_KEY, KEY_HOME),
    (NS_END_FUNCTION_KEY, KEY_END),
    (NS_PAGE_UP_FUNCTION_KEY, KEY_PAGEUP),
    (NS_PAGE_DOWN_FUNCTION_KEY, KEY_PAGEDOWN),
    (NS_MENU_FUNCTION_KEY, KEY_MENU),
    (NS_TAB_CHARACTER, KEY_TAB),
    (NS_CARRIAGE_RETURN_CHARACTER, KEY_ENTER),
    (NS_ENTER_CHARACTER, KEY_ENTER),
    (NS_BACKSPACE_CHARACTER, KEY_BACKSPACE),
    (NS_DELETE_CHARACTER, KEY_DELETE),
];

// ============================================================================
// String & Time Helpers (`NSString+Helpers.m`)
// ============================================================================

/// Compares two optional strings by value, treating `(None, None)` as equal.
pub fn equal_or_both_nil(first: Option<&str>, second: Option<&str>) -> bool {
    match (first, second) {
        (None, None) => true,
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

/// Converts optional UTF-8 C bytes into a `String`, returning `Some("")` for `None`
/// and `None` if the bytes are not valid UTF-8 (`toNSStr`).
pub fn to_ns_str(bytes: Option<&[u8]>) -> Option<String> {
    match bytes {
        None => Some(String::new()),
        Some(raw) => std::str::from_utf8(raw).ok().map(str::to_string),
    }
}

/// Parses an integer prefix like Objective-C `-[NSString intValue]`.
fn ns_int_value(s: &str) -> i64 {
    let trimmed = s.trim_start();
    let mut chars = trimmed.chars().peekable();
    let mut sign: i64 = 1;
    if let Some(&c) = chars.peek() {
        if c == '-' {
            sign = -1;
            chars.next();
        } else if c == '+' {
            chars.next();
        }
    }
    let mut value: i64 = 0;
    for c in chars {
        if let Some(d) = c.to_digit(10) {
            value = value.saturating_mul(10).saturating_add(i64::from(d));
        } else {
            break;
        }
    }
    value.saturating_mul(sign)
}

/// Parses a colon-separated time string (`##`, `##:##`, `##:##:##`) into seconds.
pub fn time_in_seconds_from_string_with_colons(input: Option<&str>) -> i64 {
    let Some(s) = input else {
        return 0;
    };
    let components: Vec<&str> = s.split(':').collect();
    match components.len() {
        3 => ns_int_value(components[0])
            .saturating_mul(3600)
            .saturating_add(ns_int_value(components[1]).saturating_mul(60))
            .saturating_add(ns_int_value(components[2])),
        2 => ns_int_value(components[0])
            .saturating_mul(60)
            .saturating_add(ns_int_value(components[1])),
        _ => components.first().map_or(0, |c| ns_int_value(c)),
    }
}

/// Formats a `VlcTick` into `h:mm:ss` or `mm:ss` (matching `vlc_tick_to_str`).
pub fn vlc_tick_to_str(ticks: VlcTick) -> String {
    if ticks < 0 {
        let abs_ticks = ticks.unsigned_abs();
        let abs_secs = abs_ticks / (CLOCK_FREQ as u64);
        return format!("-{}", format_unsigned_seconds(abs_secs));
    }
    let secs = sec_from_vlc_tick(ticks) as u64;
    format_unsigned_seconds(secs)
}

fn format_unsigned_seconds(total_secs: u64) -> String {
    let seconds = total_secs % 60;
    let minutes = (total_secs / 60) % 60;
    let hours = total_secs / 3600;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

/// Formats a time in seconds as `h:mm:ss` / `mm:ss`, or `"--:--"` for non-positive values.
pub fn string_with_time(time_secs: i64) -> String {
    if time_secs > 0 {
        format_unsigned_seconds(time_secs as u64)
    } else {
        "--:--".to_string()
    }
}

/// Formats a `VlcTick` as a displayable time string (`stringWithTimeFromTicks`).
pub fn string_with_time_from_ticks(time: VlcTick) -> String {
    vlc_tick_to_str(time)
}

/// Formats milliseconds as a displayable time string, or `"--:--"` if `<= 0`.
pub fn string_with_time_from_milliseconds(ms: i64) -> String {
    if ms <= 0 {
        return "--:--".to_string();
    }
    string_with_time_from_ticks(vlc_tick_from_ms(ms))
}

/// Formats elapsed or remaining duration (`stringWithDuration:currentTime:negative:`).
pub fn string_with_duration(duration: VlcTick, current_time: VlcTick, negative: bool) -> String {
    if negative && duration > 0 {
        let remaining = if duration > current_time {
            duration - current_time
        } else {
            0
        };
        format!("-{}", vlc_tick_to_str(remaining))
    } else {
        vlc_tick_to_str(current_time)
    }
}

/// Returns a human-readable description for a known extension (`UTTypeCopyDescription` equivalent).
pub fn system_uti_description(ext_lowercase: &str) -> Option<&'static str> {
    match ext_lowercase {
        "txt" => Some("Plain Text Document"),
        "mp4" | "m4v" => Some("MPEG-4 movie"),
        "mkv" => Some("Matroska Video"),
        "mp3" => Some("MP3 audio"),
        "wav" => Some("Waveform audio"),
        "srt" => Some("SubRip Subtitle"),
        _ => None,
    }
}

/// Extracts the file extension using Cocoa `pathExtension` semantics.
fn cocoa_path_extension(path: &str) -> &str {
    let trimmed = path.strip_prefix("file://").unwrap_or(path);
    let trimmed = trimmed.trim_end_matches(['/', '\\']);
    let last_component = trimmed.rsplit(['/', '\\']).next().unwrap_or(trimmed);
    if last_component.is_empty() {
        return "";
    }
    match last_component.rfind('.') {
        Some(0) | None => "",
        Some(idx) => &last_component[idx + 1..],
    }
}

/// Capitalizes the first character of a string and lowercases the rest (for single-word extension).
fn capitalize_word(s: &str) -> String {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out = String::with_capacity(s.len());
    out.extend(first.to_uppercase());
    for c in chars {
        out.extend(c.to_lowercase());
    }
    out
}

/// Returns a file-type description for a path/URL, or `"File"` if it has no extension.
pub fn file_type_description(path: &str) -> String {
    let ext = cocoa_path_extension(path).to_ascii_lowercase();
    if ext.is_empty() {
        return "File".to_string();
    }
    if let Some(desc) = system_uti_description(&ext) {
        return desc.to_string();
    }
    format!("{} File", capitalize_word(&ext))
}

/// Parses a semicolon-separated VLC extension filter string (e.g. `"*.mp4;*.mkv"`).
/// Returns `Some(vec![])` for `None`, and `None` for invalid UTF-8.
pub fn extensions_array_from_vlc_style_string(bytes: Option<&[u8]>) -> Option<Vec<String>> {
    let Some(raw) = bytes else {
        return Some(Vec::new());
    };
    let s = std::str::from_utf8(raw).ok()?;
    let stripped = s.replace("*.", "");
    Some(stripped.split(';').map(str::to_string).collect())
}

/// Appends `" (2)"` or increments an existing trailing `"(<digits>)"`.
pub fn string_with_incremented_trailing_number(s: &str) -> String {
    if let Some(without_close) = s.strip_suffix(')') {
        if let Some(open_idx) = without_close.rfind('(') {
            let digits = &without_close[open_idx + 1..];
            if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
                let num: u64 = digits.parse::<u64>().unwrap_or(0).saturating_add(1);
                let prefix = &s[..open_idx + 1];
                return format!("{prefix}{num})");
            }
        }
    }
    format!("{s} (2)")
}

/// Converts an ISO 3166-1 alpha-2 country code into its flag emoji.
pub fn flag_emoji_string_for_country_code(country_code: Option<&str>) -> Option<String> {
    let code = country_code?;
    if code.chars().count() != 2 {
        return None;
    }
    let mut emoji = String::with_capacity(8);
    for ch in code.chars() {
        let upper = ch.to_ascii_uppercase();
        if !upper.is_ascii_uppercase() {
            return None;
        }
        let scalar = 0x1F1E6 + (u32::from(upper as u8) - u32::from(b'A'));
        emoji.push(char::from_u32(scalar)?);
    }
    Some(emoji)
}

// ============================================================================
// Base64 Encoding & Decoding (`src/text/strings.c` + `NSString+Helpers.m`)
// ============================================================================

const B64_ENCODE_TABLE: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

const fn build_b64_decode_table() -> [i8; 256] {
    let mut table = [-1i8; 256];
    let mut i = 0;
    while i < 64 {
        table[B64_ENCODE_TABLE[i] as usize] = i as i8;
        i += 1;
    }
    table
}

const B64_DECODE_TABLE: [i8; 256] = build_b64_decode_table();

/// Encodes binary bytes to Base64 (`vlc_b64_encode_binary`).
pub fn vlc_b64_encode_binary(input: &[u8]) -> String {
    let mut out = String::with_capacity(((input.len() + 2) / 3) * 4);
    let mut chunks = input.chunks_exact(3);
    for chunk in &mut chunks {
        let v = (u32::from(chunk[0]) << 16) | (u32::from(chunk[1]) << 8) | u32::from(chunk[2]);
        out.push(B64_ENCODE_TABLE[((v >> 18) & 0x3f) as usize] as char);
        out.push(B64_ENCODE_TABLE[((v >> 12) & 0x3f) as usize] as char);
        out.push(B64_ENCODE_TABLE[((v >> 6) & 0x3f) as usize] as char);
        out.push(B64_ENCODE_TABLE[(v & 0x3f) as usize] as char);
    }
    let rem = chunks.remainder();
    match rem.len() {
        2 => {
            let v = (u16::from(rem[0]) << 8) | u16::from(rem[1]);
            out.push(B64_ENCODE_TABLE[((v >> 10) & 0x3f) as usize] as char);
            out.push(B64_ENCODE_TABLE[((v >> 4) & 0x3f) as usize] as char);
            out.push(B64_ENCODE_TABLE[((v << 2) & 0x3f) as usize] as char);
            out.push('=');
        }
        1 => {
            let v = rem[0];
            out.push(B64_ENCODE_TABLE[(v >> 2) as usize] as char);
            out.push(B64_ENCODE_TABLE[((v << 4) & 0x3f) as usize] as char);
            out.push('=');
            out.push('=');
        }
        _ => {}
    }
    out
}

/// Decodes a Base64 string into raw bytes, stopping at the first non-Base64 character
/// (`vlc_b64_decode_binary_to_buffer`).
pub fn vlc_b64_decode_bytes(src: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(src.len());
    let mut prev: u8 = 0;
    let mut shift: u8 = 0;

    for &byte in src.as_bytes() {
        let cur = B64_DECODE_TABLE[byte as usize];
        if cur < 0 {
            break;
        }
        let cur_u8 = cur as u8;
        if shift != 0 {
            out.push((prev << shift) | (cur_u8 >> (6 - shift)));
        }
        prev = cur_u8;
        shift = (shift + 2) & 7;
    }
    out
}

pub fn base64_string_with_c_string(cstring: Option<&str>) -> Option<String> {
    cstring.map(|s| vlc_b64_encode_binary(s.as_bytes()))
}

pub fn base64_encoded_string(s: &str) -> String {
    vlc_b64_encode_binary(s.as_bytes())
}

pub fn base64_decoded_string(s: &str) -> Option<String> {
    String::from_utf8(vlc_b64_decode_bytes(s)).ok()
}

pub fn b64_dec_ns_str(s: Option<&str>) -> String {
    s.and_then(base64_decoded_string).unwrap_or_default()
}

pub fn b64_enc_and_free(s: Option<String>) -> String {
    base64_string_with_c_string(s.as_deref()).unwrap_or_default()
}

// ============================================================================
// String Wrapping (`stringWrappedToWidth:`)
// ============================================================================

/// Wraps text to a pixel width estimate without removing existing characters
/// (inserts `'\n'` at line boundaries so `wrapped.replace('\n', "")` preserves
/// non-newline source characters, matching `NSLayoutManager` line-insertion behavior).
pub fn string_wrapped_to_width(text: &str, width_px: i32) -> String {
    if text.is_empty() || width_px <= 0 {
        return text.to_string();
    }
    // Approximate label font glyph advance (~6 px per glyph).
    let max_chars = ((width_px as usize) / 6).max(1);
    let mut out = String::with_capacity(text.len() + 8);
    let mut line_len = 0usize;
    let mut last_break_out_idx: Option<usize> = None;
    let mut chars_since_break = 0usize;

    for ch in text.chars() {
        if ch == '\n' {
            out.push('\n');
            line_len = 0;
            last_break_out_idx = None;
            chars_since_break = 0;
            continue;
        }
        out.push(ch);
        line_len += 1;
        chars_since_break += 1;
        if ch == ' ' {
            last_break_out_idx = Some(out.len());
            chars_since_break = 0;
        }
        if line_len > max_chars {
            if let Some(break_idx) = last_break_out_idx {
                out.insert(break_idx, '\n');
                line_len = chars_since_break;
                last_break_out_idx = None;
            } else {
                out.push('\n');
                line_len = 0;
                chars_since_break = 0;
            }
        }
    }
    out
}

// ============================================================================
// Key & Modifier Helpers (`NSString+Helpers.m`)
// ============================================================================

/// Converts a Cocoa `unichar` key code to VLC's key code representation (`CocoaKeyToVLC`).
pub fn cocoa_key_to_vlc(key: u16) -> u32 {
    for &(ns_key, vlc_key) in NSKEYS_TO_VLCKEYS {
        if ns_key == key {
            return vlc_key;
        }
    }
    u32::from(key)
}

fn strip_cruft_plus_minus(input: &str) -> String {
    let mut s = input.to_string();
    if s.ends_with('+') {
        s = format!("{}+", s.replace('+', ""));
    } else {
        s = s.replace('+', "");
    }
    if s.ends_with('-') {
        s = format!("{}-", s.replace('-', ""));
    } else {
        s = s.replace('-', "");
    }
    s
}

/// Mimics Cocoa `-[NSString capitalizedString]` for ASCII/symbol shortcut strings.
fn cocoa_capitalized_string(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut new_word = true;
    for ch in input.chars() {
        if ch.is_alphanumeric() {
            if new_word {
                out.extend(ch.to_uppercase());
                new_word = false;
            } else {
                out.extend(ch.to_lowercase());
            }
        } else {
            out.push(ch);
            new_word = true;
        }
    }
    out
}

/// Converts a VLC key string into a prettified macOS menu/hotkey string (`OSXStringKeyToString`).
pub fn osx_string_key_to_string(input: Option<&str>) -> String {
    let Some(raw) = input else {
        return "Not Set".to_string();
    };
    if raw.is_empty() {
        return "Not Set".to_string();
    }

    let mut s = strip_cruft_plus_minus(raw);
    s = s
        .replace("Command", "\u{2318}")
        .replace("Alt", "\u{2325}")
        .replace("Shift", "\u{21E7}")
        .replace("Ctrl", "\u{2303}")
        .replace("Right", "\u{2192}")
        .replace("Left", "\u{2190}")
        .replace("Page Up", "\u{21DE}")
        .replace("Page Down", "\u{21DF}")
        .replace("Up", "\u{2191}")
        .replace("Down", "\u{2193}")
        .replace("Enter", "\u{21B5}")
        .replace("Tab", "\u{21E5}")
        .replace("Delete", "\u{232B}");

    cocoa_capitalized_string(&s)
}

fn format_unichar_string(code: u16) -> String {
    char::from_u32(u32::from(code))
        .map(|c| c.to_string())
        .unwrap_or_default()
}

/// Converts a VLC key string to Cocoa key-equivalent string (`VLCKeyToString`).
pub fn vlc_key_to_string(input: Option<&str>) -> String {
    let Some(raw) = input else {
        return String::new();
    };
    if raw.is_empty() {
        return String::new();
    }

    let mut s = strip_cruft_plus_minus(raw);
    s = s
        .replace("Command", "")
        .replace("Alt", "")
        .replace("Shift", "")
        .replace("Ctrl", "");

    if s.encode_utf16().count() > 1 {
        let mappings: &[(&str, u16)] = &[
            ("Page Up", NS_PAGE_UP_FUNCTION_KEY),
            ("Page Down", NS_PAGE_DOWN_FUNCTION_KEY),
            ("Up", NS_UP_ARROW_FUNCTION_KEY),
            ("Down", NS_DOWN_ARROW_FUNCTION_KEY),
            ("Right", NS_RIGHT_ARROW_FUNCTION_KEY),
            ("Left", NS_LEFT_ARROW_FUNCTION_KEY),
            ("Enter", NS_ENTER_CHARACTER),
            ("Insert", NS_INSERT_FUNCTION_KEY),
            ("Home", NS_HOME_FUNCTION_KEY),
            ("End", NS_END_FUNCTION_KEY),
            ("Menu", NS_MENU_FUNCTION_KEY),
            ("Tab", NS_TAB_CHARACTER),
            ("Backspace", NS_BACKSPACE_CHARACTER),
            ("Delete", NS_DELETE_CHARACTER),
            ("F12", NS_F12_FUNCTION_KEY),
            ("F11", NS_F11_FUNCTION_KEY),
            ("F10", NS_F10_FUNCTION_KEY),
            ("F9", NS_F9_FUNCTION_KEY),
            ("F8", NS_F8_FUNCTION_KEY),
            ("F7", NS_F7_FUNCTION_KEY),
            ("F6", NS_F6_FUNCTION_KEY),
            ("F5", NS_F5_FUNCTION_KEY),
            ("F4", NS_F4_FUNCTION_KEY),
            ("F3", NS_F3_FUNCTION_KEY),
            ("F2", NS_F2_FUNCTION_KEY),
            ("F1", NS_F1_FUNCTION_KEY),
        ];
        for &(token, code) in mappings {
            if s.contains(token) {
                return format_unichar_string(code);
            }
        }
        if s.contains("Space") {
            return " ".to_string();
        }
    }

    s
}

/// Converts VLC modifier names in a key string to Cocoa modifier flags (`VLCModifiersToCocoa`).
pub fn vlc_modifiers_to_cocoa(input: Option<&str>) -> u32 {
    let Some(s) = input else {
        return 0;
    };
    let mut flags = 0u32;
    if s.contains("Command") {
        flags |= NS_EVENT_MODIFIER_FLAG_COMMAND;
    }
    if s.contains("Alt") {
        flags |= NS_EVENT_MODIFIER_FLAG_OPTION;
    }
    if s.contains("Shift") {
        flags |= NS_EVENT_MODIFIER_FLAG_SHIFT;
    }
    if s.contains("Ctrl") {
        flags |= NS_EVENT_MODIFIER_FLAG_CONTROL;
    }
    flags
}

// ============================================================================
// Volume Helpers (`getVolumeTypeFromMountPath` / `getBSDNodeFromMountPath`)
// ============================================================================

/// Detects optical media / folder volume type from a mount path.
pub fn get_volume_type_from_mount_path(mount_path: Option<&str>) -> String {
    let Some(raw_path) = mount_path else {
        return String::new();
    };
    let path = Path::new(raw_path);
    if fs::metadata(path).is_err() {
        return String::new();
    }

    let upper = raw_path.to_ascii_uppercase();
    if upper.contains("VIDEO_TS") {
        return K_VLC_MEDIA_VIDEO_TS_FOLDER.to_string();
    }
    if upper.contains("BDMV") {
        return K_VLC_MEDIA_BDMV_FOLDER.to_string();
    }

    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            if let Ok(file_type) = entry.file_type() {
                if file_type.is_dir() {
                    if let Some(name) = entry.file_name().to_str() {
                        if name.eq_ignore_ascii_case("SVCD") {
                            return K_VLC_MEDIA_SVCD.to_string();
                        }
                        if name.eq_ignore_ascii_case("VCD") {
                            return K_VLC_MEDIA_VCD.to_string();
                        }
                        if name.eq_ignore_ascii_case("BDMV") {
                            return K_VLC_MEDIA_BDMV_FOLDER.to_string();
                        }
                        if name.eq_ignore_ascii_case("VIDEO_TS") {
                            return K_VLC_MEDIA_VIDEO_TS_FOLDER.to_string();
                        }
                    }
                }
            }
        }
    }

    K_VLC_MEDIA_VIDEO_TS_FOLDER.to_string()
}

/// Returns the BSD raw device node path for a mount path, or `""` when unavailable.
pub fn get_bsd_node_from_mount_path(mount_path: Option<&str>) -> String {
    let Some(raw_path) = mount_path else {
        return String::new();
    };
    if fs::metadata(Path::new(raw_path)).is_err() {
        return String::new();
    }
    String::new()
}

// ============================================================================
// Unit Tests (Port of `NSStringHelpersTest`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TempDirGuard(PathBuf);

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn test_comparison_time_and_duration_formatting() {
        // testNilSafeStringComparison
        assert!(equal_or_both_nil(None, None));
        assert!(!equal_or_both_nil(None, Some("value")));
        assert!(!equal_or_both_nil(Some("value"), None));
        assert!(equal_or_both_nil(Some("value"), Some("value")));
        assert!(!equal_or_both_nil(Some("value"), Some("other")));

        // testTimeInSecondsFromStringWithColons
        assert_eq!(time_in_seconds_from_string_with_colons(Some("1:02:03")), 3723);
        assert_eq!(time_in_seconds_from_string_with_colons(Some("02:03")), 123);
        assert_eq!(time_in_seconds_from_string_with_colons(Some("83")), 83);
        assert_eq!(time_in_seconds_from_string_with_colons(Some("00:00:00")), 0);
        assert_eq!(time_in_seconds_from_string_with_colons(Some("1:")), 60);
        assert_eq!(time_in_seconds_from_string_with_colons(Some(":1")), 1);
        assert_eq!(time_in_seconds_from_string_with_colons(Some(":")), 0);
        assert_eq!(time_in_seconds_from_string_with_colons(Some(" 2 : 03")), 123);
        assert_eq!(time_in_seconds_from_string_with_colons(Some("12seconds")), 12);
        assert_eq!(time_in_seconds_from_string_with_colons(Some("1:2:3:4")), 1);
        assert_eq!(time_in_seconds_from_string_with_colons(Some("")), 0);
        assert_eq!(time_in_seconds_from_string_with_colons(None), 0);

        // testTimeFormatting
        assert_eq!(string_with_time(0), "--:--");
        assert_eq!(string_with_time(-1), "--:--");
        assert_eq!(string_with_time(1), "00:01");
        assert_eq!(string_with_time(59), "00:59");
        assert_eq!(string_with_time(60), "01:00");
        assert_eq!(string_with_time(3599), "59:59");
        assert_eq!(string_with_time(3600), "1:00:00");
        assert_eq!(string_with_time(86400), "24:00:00");

        assert_eq!(string_with_time_from_ticks(VLC_TICK_0), "00:00");
        assert_eq!(string_with_time_from_ticks(vlc_tick_from_sec(1)), "00:01");
        assert_eq!(string_with_time_from_ticks(vlc_tick_from_sec(60)), "01:00");
        assert_eq!(string_with_time_from_ticks(vlc_tick_from_sec(3600)), "1:00:00");
        assert_eq!(string_with_time_from_ticks(-vlc_tick_from_sec(1)), "-00:01");

        assert_eq!(string_with_time_from_milliseconds(-1), "--:--");
        assert_eq!(string_with_time_from_milliseconds(0), "--:--");
        assert_eq!(string_with_time_from_milliseconds(1), "00:00");
        assert_eq!(string_with_time_from_milliseconds(999), "00:00");
        assert_eq!(string_with_time_from_milliseconds(1000), "00:01");
        assert_eq!(string_with_time_from_milliseconds(60000), "01:00");
        assert_eq!(string_with_time_from_milliseconds(3600000), "1:00:00");

        // testDurationFormatting
        assert_eq!(
            string_with_duration(vlc_tick_from_sec(3600), vlc_tick_from_sec(60), true),
            "-59:00"
        );
        assert_eq!(
            string_with_duration(vlc_tick_from_sec(3600), vlc_tick_from_sec(60), false),
            "01:00"
        );
        assert_eq!(
            string_with_duration(vlc_tick_from_sec(60), vlc_tick_from_sec(60), true),
            "-00:00"
        );
        assert_eq!(
            string_with_duration(vlc_tick_from_sec(60), vlc_tick_from_sec(90), true),
            "-00:00"
        );
        assert_eq!(
            string_with_duration(0, vlc_tick_from_sec(60), true),
            "01:00"
        );
    }

    #[test]
    fn test_file_types_extensions_and_trailing_numbers() {
        // testFileTypeDescriptionWithoutExtension
        assert_eq!(file_type_description(""), "File");
        assert_eq!(file_type_description("/media/README"), "File");
        assert_eq!(file_type_description("file:///media/README"), "File");
        assert_eq!(file_type_description("/media/.hidden"), "File");

        // testFileTypeDescriptionForUnknownExtension
        assert_eq!(
            file_type_description("/media/file.VLCUNKNOWNFILETYPE18436572"),
            "Vlcunknownfiletype18436572 File"
        );

        // testFileTypeDescriptionUsesSystemDescription
        let plain_desc = system_uti_description("txt").expect("txt description");
        assert_eq!(file_type_description("/media/file.txt"), plain_desc);
        assert_eq!(file_type_description("file:///media/file.TXT"), plain_desc);

        // testExtensionsArrayFromVLCStyleString
        assert_eq!(
            extensions_array_from_vlc_style_string(Some(b"*.mp4;*.mkv")),
            Some(vec!["mp4".to_string(), "mkv".to_string()])
        );
        assert_eq!(
            extensions_array_from_vlc_style_string(Some(b"srt;ass")),
            Some(vec!["srt".to_string(), "ass".to_string()])
        );
        assert_eq!(extensions_array_from_vlc_style_string(None), Some(vec![]));
        assert_eq!(
            extensions_array_from_vlc_style_string(Some(b"")),
            Some(vec![String::new()])
        );
        assert_eq!(
            extensions_array_from_vlc_style_string(Some(b"mp4;")),
            Some(vec!["mp4".to_string(), String::new()])
        );
        assert_eq!(
            extensions_array_from_vlc_style_string(Some(b";mp4")),
            Some(vec![String::new(), "mp4".to_string()])
        );
        assert_eq!(
            extensions_array_from_vlc_style_string(Some(b"mp4;;mkv")),
            Some(vec!["mp4".to_string(), String::new(), "mkv".to_string()])
        );
        assert_eq!(
            extensions_array_from_vlc_style_string(Some(b"*.tar.gz;*.M4V")),
            Some(vec!["tar.gz".to_string(), "M4V".to_string()])
        );
        assert_eq!(extensions_array_from_vlc_style_string(Some(&[0xff])), None);

        // testStringWithIncrementedTrailingNumber
        assert_eq!(string_with_incremented_trailing_number("Duplicate"), "Duplicate (2)");
        assert_eq!(string_with_incremented_trailing_number("Duplicate (2)"), "Duplicate (3)");
        assert_eq!(string_with_incremented_trailing_number("Duplicate (09)"), "Duplicate (10)");
        assert_eq!(string_with_incremented_trailing_number(""), " (2)");
        assert_eq!(string_with_incremented_trailing_number("Duplicate(2)"), "Duplicate(3)");
        assert_eq!(string_with_incremented_trailing_number("Duplicate (0)"), "Duplicate (1)");
        assert_eq!(string_with_incremented_trailing_number("Duplicate (00)"), "Duplicate (1)");
        assert_eq!(
            string_with_incremented_trailing_number("Duplicate (2) (3)"),
            "Duplicate (2) (4)"
        );
        assert_eq!(
            string_with_incremented_trailing_number("Duplicate (2) "),
            "Duplicate (2)  (2)"
        );
        assert_eq!(
            string_with_incremented_trailing_number("Duplicate (x)"),
            "Duplicate (x) (2)"
        );
    }

    #[test]
    fn test_flags_base64_wrapping_and_c_strings() {
        // testFlagEmojiStringForCountryCode
        assert_eq!(flag_emoji_string_for_country_code(Some("us")), Some("🇺🇸".to_string()));
        assert_eq!(flag_emoji_string_for_country_code(Some("HK")), Some("🇭🇰".to_string()));
        assert_eq!(flag_emoji_string_for_country_code(Some("aA")), Some("🇦🇦".to_string()));
        assert_eq!(flag_emoji_string_for_country_code(Some("ZZ")), Some("🇿🇿".to_string()));
        assert_eq!(flag_emoji_string_for_country_code(Some("U1")), None);
        assert_eq!(flag_emoji_string_for_country_code(Some("")), None);
        assert_eq!(flag_emoji_string_for_country_code(Some("U")), None);
        assert_eq!(flag_emoji_string_for_country_code(Some("USA")), None);
        assert_eq!(flag_emoji_string_for_country_code(Some("U-")), None);
        assert_eq!(flag_emoji_string_for_country_code(Some("éé")), None);
        assert_eq!(flag_emoji_string_for_country_code(None), None);

        for first in b'A'..=b'Z' {
            for second in b'A'..=b'Z' {
                let code = [first as char, second as char].into_iter().collect::<String>();
                let flag = flag_emoji_string_for_country_code(Some(&code)).expect("flag");
                assert_eq!(flag.encode_utf16().count(), 4);
            }
        }

        // testBase64EncodingAndDecoding
        assert_eq!(base64_string_with_c_string(None), None);
        assert_eq!(base64_string_with_c_string(Some("")), Some(String::new()));
        assert_eq!(base64_string_with_c_string(Some("VLC")), Some("VkxD".to_string()));
        assert_eq!(base64_encoded_string("VLC"), "VkxD");
        assert_eq!(base64_encoded_string(""), "");
        assert_eq!(base64_encoded_string("😀"), "8J+YgA==");

        assert_eq!(base64_decoded_string(""), Some(String::new()));
        assert_eq!(base64_decoded_string("VkxD"), Some("VLC".to_string()));
        assert_eq!(base64_decoded_string("8J+YgA=="), Some("😀".to_string()));
        assert_eq!(base64_decoded_string("!"), Some(String::new()));
        assert_eq!(base64_decoded_string("YQ$="), Some("a".to_string()));
        assert_eq!(base64_decoded_string("/w=="), None);
        assert_eq!(b64_dec_ns_str(Some("!")), "");
        assert_eq!(b64_enc_and_free(Some("VLC".to_string())), "VkxD");

        // testStringWrapping
        assert_eq!(string_wrapped_to_width("", 40), "");
        let short = "Short text";
        assert_eq!(string_wrapped_to_width(short, 1000), short);
        let long = "This is a long sentence that should wrap across multiple lines.";
        let wrapped = string_wrapped_to_width(long, 40);
        assert!(wrapped.contains('\n'));
        assert_eq!(wrapped.replace('\n', ""), long);
        assert!(string_wrapped_to_width("first\nsecond", 1000).contains('\n'));

        // testCStringConversion
        assert_eq!(to_ns_str(None), Some(String::new()));
        assert_eq!(to_ns_str(Some(b"VLC")), Some("VLC".to_string()));
        assert_eq!(to_ns_str(Some(b"caf\xc3\xa9")), Some("café".to_string()));
        assert_eq!(to_ns_str(Some(&[0xff])), None);
    }

    #[test]
    fn test_keys_and_modifiers() {
        // testCocoaKeyToVLC
        assert_eq!(cocoa_key_to_vlc(NS_UP_ARROW_FUNCTION_KEY), KEY_UP);
        assert_eq!(cocoa_key_to_vlc(NS_DOWN_ARROW_FUNCTION_KEY), KEY_DOWN);
        assert_eq!(cocoa_key_to_vlc(NS_LEFT_ARROW_FUNCTION_KEY), KEY_LEFT);
        assert_eq!(cocoa_key_to_vlc(NS_RIGHT_ARROW_FUNCTION_KEY), KEY_RIGHT);
        assert_eq!(cocoa_key_to_vlc(NS_INSERT_FUNCTION_KEY), KEY_INSERT);
        assert_eq!(cocoa_key_to_vlc(NS_HOME_FUNCTION_KEY), KEY_HOME);
        assert_eq!(cocoa_key_to_vlc(NS_END_FUNCTION_KEY), KEY_END);
        assert_eq!(cocoa_key_to_vlc(NS_PAGE_UP_FUNCTION_KEY), KEY_PAGEUP);
        assert_eq!(cocoa_key_to_vlc(NS_PAGE_DOWN_FUNCTION_KEY), KEY_PAGEDOWN);
        assert_eq!(cocoa_key_to_vlc(NS_MENU_FUNCTION_KEY), KEY_MENU);
        assert_eq!(cocoa_key_to_vlc(NS_TAB_CHARACTER), KEY_TAB);
        assert_eq!(cocoa_key_to_vlc(NS_CARRIAGE_RETURN_CHARACTER), KEY_ENTER);
        assert_eq!(cocoa_key_to_vlc(NS_ENTER_CHARACTER), KEY_ENTER);
        assert_eq!(cocoa_key_to_vlc(NS_BACKSPACE_CHARACTER), KEY_BACKSPACE);
        assert_eq!(cocoa_key_to_vlc(NS_DELETE_CHARACTER), KEY_DELETE);

        for idx in 0..12u32 {
            let fn_key = NS_F1_FUNCTION_KEY + (idx as u16);
            assert_eq!(cocoa_key_to_vlc(fn_key), KEY_F1 + (idx << 16));
        }
        assert_eq!(cocoa_key_to_vlc(u16::from(b'A')), u32::from(b'A'));
        assert_eq!(cocoa_key_to_vlc(0), 0);

        // testOSXStringKeyToString
        assert_eq!(osx_string_key_to_string(Some("a")), "A");
        assert_eq!(osx_string_key_to_string(Some("Command+Shift+P")), "⌘⇧P");
        assert_eq!(osx_string_key_to_string(Some("Command+")), "⌘+");
        assert_eq!(osx_string_key_to_string(Some("Ctrl-")), "⌃-");
        assert_eq!(osx_string_key_to_string(Some("Right")), "→");
        assert_eq!(osx_string_key_to_string(Some("Left")), "←");
        assert_eq!(osx_string_key_to_string(Some("Page Up")), "⇞");
        assert_eq!(osx_string_key_to_string(Some("Page Down")), "⇟");
        assert_eq!(osx_string_key_to_string(Some("Up")), "↑");
        assert_eq!(osx_string_key_to_string(Some("Down")), "↓");
        assert_eq!(osx_string_key_to_string(Some("Enter")), "↵");
        assert_eq!(osx_string_key_to_string(Some("Tab")), "⇥");
        assert_eq!(osx_string_key_to_string(Some("Delete")), "⌫");
        assert!(!osx_string_key_to_string(Some("")).is_empty());

        // testVLCKeyToString
        assert_eq!(vlc_key_to_string(None), "");
        assert_eq!(vlc_key_to_string(Some("")), "");
        assert_eq!(vlc_key_to_string(Some("a")), "a");
        assert_eq!(vlc_key_to_string(Some("Command+Shift+a")), "a");
        assert_eq!(vlc_key_to_string(Some("Command+")), "+");
        assert_eq!(vlc_key_to_string(Some("Page Up")), format_unichar_string(NS_PAGE_UP_FUNCTION_KEY));
        assert_eq!(vlc_key_to_string(Some("Page Down")), format_unichar_string(NS_PAGE_DOWN_FUNCTION_KEY));
        assert_eq!(vlc_key_to_string(Some("Up")), format_unichar_string(NS_UP_ARROW_FUNCTION_KEY));
        assert_eq!(vlc_key_to_string(Some("Down")), format_unichar_string(NS_DOWN_ARROW_FUNCTION_KEY));
        assert_eq!(vlc_key_to_string(Some("Right")), format_unichar_string(NS_RIGHT_ARROW_FUNCTION_KEY));
        assert_eq!(vlc_key_to_string(Some("Left")), format_unichar_string(NS_LEFT_ARROW_FUNCTION_KEY));
        assert_eq!(vlc_key_to_string(Some("Enter")), format_unichar_string(NS_ENTER_CHARACTER));
        assert_eq!(vlc_key_to_string(Some("Insert")), format_unichar_string(NS_INSERT_FUNCTION_KEY));
        assert_eq!(vlc_key_to_string(Some("Home")), format_unichar_string(NS_HOME_FUNCTION_KEY));
        assert_eq!(vlc_key_to_string(Some("End")), format_unichar_string(NS_END_FUNCTION_KEY));
        assert_eq!(vlc_key_to_string(Some("Menu")), format_unichar_string(NS_MENU_FUNCTION_KEY));
        assert_eq!(vlc_key_to_string(Some("Tab")), format_unichar_string(NS_TAB_CHARACTER));
        assert_eq!(vlc_key_to_string(Some("Backspace")), format_unichar_string(NS_BACKSPACE_CHARACTER));
        assert_eq!(vlc_key_to_string(Some("Delete")), format_unichar_string(NS_DELETE_CHARACTER));
        assert_eq!(vlc_key_to_string(Some("F12")), format_unichar_string(NS_F12_FUNCTION_KEY));
        assert_eq!(vlc_key_to_string(Some("F1")), format_unichar_string(NS_F1_FUNCTION_KEY));
        for fn_num in 2..=11u16 {
            let key = format!("F{fn_num}");
            assert_eq!(
                vlc_key_to_string(Some(&key)),
                format_unichar_string(NS_F1_FUNCTION_KEY + fn_num - 1)
            );
        }
        assert_eq!(vlc_key_to_string(Some("Space")), " ");
        assert_eq!(vlc_key_to_string(Some("Escape")), "Escape");

        // testVLCModifiersToCocoa
        assert_eq!(vlc_modifiers_to_cocoa(Some("")), 0);
        assert_eq!(vlc_modifiers_to_cocoa(Some("Command")), NS_EVENT_MODIFIER_FLAG_COMMAND);
        assert_eq!(vlc_modifiers_to_cocoa(Some("Alt")), NS_EVENT_MODIFIER_FLAG_OPTION);
        assert_eq!(vlc_modifiers_to_cocoa(Some("Shift")), NS_EVENT_MODIFIER_FLAG_SHIFT);
        assert_eq!(vlc_modifiers_to_cocoa(Some("Ctrl")), NS_EVENT_MODIFIER_FLAG_CONTROL);
        assert_eq!(
            vlc_modifiers_to_cocoa(Some("CommandAltShiftCtrl")),
            NS_EVENT_MODIFIER_FLAG_COMMAND
                | NS_EVENT_MODIFIER_FLAG_OPTION
                | NS_EVENT_MODIFIER_FLAG_SHIFT
                | NS_EVENT_MODIFIER_FLAG_CONTROL
        );
        assert_eq!(vlc_modifiers_to_cocoa(Some("Unknown")), 0);
    }

    #[test]
    fn test_volume_helpers_for_temporary_directories() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let root = std::env::temp_dir().join(format!(
            "vlc_nsstring_helpers_test_{}_{}",
            std::process::id(),
            nanos
        ));
        fs::create_dir(&root).expect("create temp root");
        let _guard = TempDirGuard(root.clone());

        let root_str = root.to_str().expect("utf-8 temp path");
        assert_eq!(get_volume_type_from_mount_path(Some(root_str)), K_VLC_MEDIA_VIDEO_TS_FOLDER);

        let vcd_path = root.join(K_VLC_MEDIA_VCD);
        fs::create_dir(&vcd_path).expect("create VCD dir");
        assert_eq!(get_volume_type_from_mount_path(Some(root_str)), K_VLC_MEDIA_VCD);

        fs::remove_dir(&vcd_path).expect("remove VCD dir");
        let bdmv_path = root.join(K_VLC_MEDIA_BDMV_FOLDER);
        fs::create_dir(&bdmv_path).expect("create BDMV dir");
        assert_eq!(get_volume_type_from_mount_path(Some(root_str)), K_VLC_MEDIA_BDMV_FOLDER);

        let missing = root.join("missing");
        let missing_str = missing.to_str().expect("utf-8 missing path");
        assert_eq!(get_volume_type_from_mount_path(None), "");
        assert_eq!(get_volume_type_from_mount_path(Some(missing_str)), "");
        assert_eq!(get_bsd_node_from_mount_path(None), "");
        assert_eq!(get_bsd_node_from_mount_path(Some(missing_str)), "");
    }
}
