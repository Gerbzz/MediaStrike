//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/extensions/NSString+Helpers.m`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/macosx/extensions/NSString+Helpers.m`
//! - Copyright (C) 2002-2025 VLC authors and VideoLAN
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   compatible with VideoLAN LGPL-2.1-or-later core primitives.
//!
//! Provides macOS Cocoa string, time formatting/parsing, Base64, key-shortcut,
//! volume-type, and trailing-number helpers in safe, self-contained pure Rust.

use std::fs;
use std::path::Path;

use crate::prelude::*;

/// Media type identifier for Audio CDs (`kVLCMediaAudioCD`).
pub const VLC_MEDIA_AUDIO_CD: &str = "AudioCD";
/// Media type identifier for Video DVDs (`kVLCMediaDVD`).
pub const VLC_MEDIA_DVD: &str = "DVD";
/// Media type identifier for Audio DVDs (`kVLCMediaAudioDVD`).
pub const VLC_MEDIA_AUDIO_DVD: &str = "AudioDVD";
/// Media type identifier for VCDs (`kVLCMediaVCD`).
pub const VLC_MEDIA_VCD: &str = "VCD";
/// Media type identifier for SVCDs (`kVLCMediaSVCD`).
pub const VLC_MEDIA_SVCD: &str = "SVCD";
/// Media type identifier for Blu-ray discs (`kVLCMediaBD`).
pub const VLC_MEDIA_BD: &str = "Blu-ray";
/// Media type identifier for `VIDEO_TS` folders (`kVLCMediaVideoTSFolder`).
pub const VLC_MEDIA_VIDEO_TS_FOLDER: &str = "VIDEO_TS";
/// Media type identifier for `BDMV` folders (`kVLCMediaBDMVFolder`).
pub const VLC_MEDIA_BDMV_FOLDER: &str = "BDMV";
/// Fallback media type identifier (`kVLCMediaUnknown`).
pub const VLC_MEDIA_UNKNOWN: &str = "Unknown";

// Cocoa `unichar` (`u16`) key constants from AppKit (`NSEvent.h` / `NSText.h`).
pub const NS_BACKSPACE_CHARACTER: u16 = 0x0008;
pub const NS_TAB_CHARACTER: u16 = 0x0009;
pub const NS_ENTER_CHARACTER: u16 = 0x0003;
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

// Cocoa `NSEventModifierFlags` bitmasks.
pub const NS_EVENT_MODIFIER_FLAG_SHIFT: u32 = 1 << 17;
pub const NS_EVENT_MODIFIER_FLAG_CONTROL: u32 = 1 << 18;
pub const NS_EVENT_MODIFIER_FLAG_OPTION: u32 = 1 << 19;
pub const NS_EVENT_MODIFIER_FLAG_COMMAND: u32 = 1 << 20;

// VLC key constants from `include/vlc_actions.h`.
pub const KEY_BACKSPACE: u32 = 0x08;
pub const KEY_TAB: u32 = 0x09;
pub const KEY_ENTER: u32 = 0x0D;
pub const KEY_LEFT: u32 = 0x0020_0000;
pub const KEY_RIGHT: u32 = 0x0021_0000;
pub const KEY_UP: u32 = 0x0022_0000;
pub const KEY_DOWN: u32 = 0x0023_0000;
pub const KEY_F1: u32 = 0x0024_0000;
pub const KEY_F2: u32 = 0x0025_0000;
pub const KEY_F3: u32 = 0x0026_0000;
pub const KEY_F4: u32 = 0x0027_0000;
pub const KEY_F5: u32 = 0x0028_0000;
pub const KEY_F6: u32 = 0x0029_0000;
pub const KEY_F7: u32 = 0x002A_0000;
pub const KEY_F8: u32 = 0x002B_0000;
pub const KEY_F9: u32 = 0x002C_0000;
pub const KEY_F10: u32 = 0x002D_0000;
pub const KEY_F11: u32 = 0x002E_0000;
pub const KEY_F12: u32 = 0x002F_0000;
pub const KEY_HOME: u32 = 0x0047_0000;
pub const KEY_END: u32 = 0x0048_0000;
pub const KEY_INSERT: u32 = 0x0049_0000;
pub const KEY_DELETE: u32 = 0x004A_0000;
pub const KEY_MENU: u32 = 0x004B_0000;
pub const KEY_PAGEUP: u32 = 0x004C_0000;
pub const KEY_PAGEDOWN: u32 = 0x004D_0000;

/// Mapping table mirroring `nskeys_to_vlckeys` in `NSString+Helpers.m`.
pub const NSKEYS_TO_VLCKEYS: &[(u16, u32)] = &[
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

/// Optical disc hardware media class detected by IOKit (`kIOCDMediaClass`, etc.).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VolumeMediaClass {
    AudioCd,
    Dvd,
    BluRay,
}

/// Converts an ISO 3166-1 alpha-2 country code to its regional-indicator flag emoji.
///
/// Mirrors `flagEmojiStringForCountryCode`.
pub fn flag_emoji_string_for_country_code(country_code: Option<&str>) -> Option<String> {
    let code = country_code?.to_ascii_uppercase();
    if code.len() != 2 {
        return None;
    }

    let mut emoji = String::with_capacity(8);
    for ch in code.chars() {
        if !ch.is_ascii_uppercase() {
            return None;
        }
        let scalar = 0x1F1E6_u32 + (ch as u32 - 'A' as u32);
        emoji.push(char::from_u32(scalar)?);
    }

    Some(emoji)
}

/// Compares two optional strings by value, treating two `None` values as equal.
///
/// Mirrors `+[NSString equalOrBothNil:to:]`.
pub fn equal_or_both_nil(first_string: Option<&str>, second_string: Option<&str>) -> bool {
    first_string == second_string
}

/// Formats `VlcTick` into `h:mm:ss` or `mm:ss` (with leading `-` when negative),
/// matching `vlc_tick_to_str` from `src/misc/mtime.c`.
pub fn vlc_tick_to_str(ticks: VlcTick) -> String {
    let sign = if ticks < 0 { "-" } else { "" };
    let total_seconds = ticks.unsigned_abs() / (CLOCK_FREQ as u64);
    let seconds = total_seconds % 60;
    let minutes = (total_seconds / 60) % 60;
    let hours = total_seconds / 3600;

    if hours > 0 {
        format!("{sign}{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{sign}{minutes:02}:{seconds:02}")
    }
}

/// Formats either elapsed or remaining playback time from `duration` and `current_time`.
///
/// Mirrors `+[NSString stringWithDuration:currentTime:negative:]`.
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

/// Formats a `VlcTick` duration as a displayable time string.
///
/// Mirrors `+[NSString stringWithTimeFromTicks:]`.
pub fn string_with_time_from_ticks(time: VlcTick) -> String {
    vlc_tick_to_str(time)
}

/// Formats a millisecond timestamp as a displayable time string, or `"--:--"` if non-positive.
///
/// Mirrors `+[NSString stringWithTimeFromMilliseconds:]`.
pub fn string_with_time_from_milliseconds(time_ms: i64) -> String {
    if time_ms <= 0 {
        return "--:--".to_string();
    }
    string_with_time_from_ticks(vlc_tick_from_ms(time_ms))
}

/// Formats seconds as playback time (`h:mm:ss` or `mm:ss`), or `"--:--"` if non-positive.
///
/// Mirrors `+[NSString stringWithTime:]`.
pub fn string_with_time(time: i64) -> String {
    if time > 0 {
        if time >= 3600 {
            format!("{}:{:02}:{:02}", time / 3600, (time / 60) % 60, time % 60)
        } else {
            format!("{:02}:{:02}", (time / 60) % 60, time % 60)
        }
    } else {
        "--:--".to_string()
    }
}

/// Parses a leading integer the way Cocoa's `NSString.intValue` does (skipping
/// leading whitespace, parsing an optional sign and decimal digits, returning 0 on failure).
fn cocoa_int_value(s: &str) -> isize {
    let trimmed = s.trim_start();
    let mut chars = trimmed.char_indices().peekable();
    let mut end = 0usize;

    if let Some(&(idx, ch)) = chars.peek() {
        if ch == '+' || ch == '-' {
            end = idx + ch.len_utf8();
            chars.next();
        }
    }

    let digit_start = end;
    for (idx, ch) in chars {
        if ch.is_ascii_digit() {
            end = idx + ch.len_utf8();
        } else {
            break;
        }
    }

    if end == digit_start {
        return 0;
    }
    trimmed[..end].parse::<isize>().unwrap_or(0)
}

/// Parses colon-delimited time strings (`ss`, `mm:ss`, `hh:mm:ss`) into seconds.
///
/// Mirrors `+[NSString timeInSecondsFromStringWithColons:]`.
pub fn time_in_seconds_from_string_with_colons(input: Option<&str>) -> isize {
    let Some(s) = input else {
        return 0;
    };
    let components: Vec<&str> = s.split(':').collect();
    match components.len() {
        3 => {
            cocoa_int_value(components[0]) * 3600
                + cocoa_int_value(components[1]) * 60
                + cocoa_int_value(components[2])
        }
        2 => cocoa_int_value(components[0]) * 60 + cocoa_int_value(components[1]),
        _ => components.first().map(|c| cocoa_int_value(c)).unwrap_or(0),
    }
}

/// Encodes raw bytes as standard Base64 matching `vlc_b64_encode_binary`.
pub fn vlc_b64_encode_bytes(input: &[u8]) -> String {
    const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    let mut chunks = input.chunks_exact(3);

    for chunk in &mut chunks {
        let v = ((chunk[0] as usize) << 16) | ((chunk[1] as usize) << 8) | (chunk[2] as usize);
        out.push(B64[v >> 18] as char);
        out.push(B64[(v >> 12) & 0x3F] as char);
        out.push(B64[(v >> 6) & 0x3F] as char);
        out.push(B64[v & 0x3F] as char);
    }

    let rem = chunks.remainder();
    match rem.len() {
        2 => {
            let v = ((rem[0] as usize) << 8) | (rem[1] as usize);
            out.push(B64[v >> 10] as char);
            out.push(B64[(v >> 4) & 0x3F] as char);
            out.push(B64[(v << 2) & 0x3F] as char);
            out.push('=');
        }
        1 => {
            let v = rem[0] as usize;
            out.push(B64[v >> 2] as char);
            out.push(B64[(v << 4) & 0x3F] as char);
            out.push('=');
            out.push('=');
        }
        _ => {}
    }

    out
}

/// Decodes a Base64 string into raw bytes matching `vlc_b64_decode_binary_to_buffer`.
pub fn vlc_b64_decode_bytes(src: &str) -> Vec<u8> {
    const B64_INV: [i8; 256] = {
        let mut table = [-1i8; 256];
        let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut i = 0usize;
        while i < alphabet.len() {
            table[alphabet[i] as usize] = i as i8;
            i += 1;
        }
        table
    };

    let bytes = src.as_bytes();
    let mut out = Vec::with_capacity((bytes.len() * 3) / 4 + 1);
    let mut prev: u8 = 0;
    let mut shift: u8 = 0;

    for &b in bytes {
        let cur = B64_INV[b as usize];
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

/// Encodes an optional UTF-8 string into Base64, mirroring `+[NSString base64StringWithCString:]`.
pub fn base64_string_with_cstr(cstring: Option<&str>) -> Option<String> {
    cstring.map(|s| vlc_b64_encode_bytes(s.as_bytes()))
}

/// Encodes a string slice as Base64, mirroring `-[NSString base64EncodedString]`.
pub fn base64_encoded_string(input: &str) -> String {
    vlc_b64_encode_bytes(input.as_bytes())
}

/// Decodes a Base64 string as UTF-8, returning `None` if the decoded bytes are invalid UTF-8.
///
/// Mirrors `-[NSString base64DecodedString]`.
pub fn base64_decoded_string(input: &str) -> Option<String> {
    let decoded = vlc_b64_decode_bytes(input);
    String::from_utf8(decoded).ok()
}

/// Compatibility helper mirroring `B64DecNSStr`.
pub fn b64_dec_ns_str(s: Option<&str>) -> String {
    s.and_then(base64_decoded_string).unwrap_or_default()
}

/// Compatibility helper mirroring `B64EncAndFree`.
pub fn b64_enc_and_free(s: Option<&str>) -> String {
    base64_string_with_cstr(s).unwrap_or_default()
}

/// Wraps a string by inserting `\n` breaks to fit within `width` pixels
/// (approximating Cocoa's default label font advance of ~7 px per character).
///
/// Mirrors `-[NSString stringWrappedToWidth:]`.
pub fn string_wrapped_to_width(input: &str, width: i32) -> String {
    if width <= 0 || input.is_empty() {
        return input.to_string();
    }

    // Standard macOS `[NSFont labelFontOfSize:0.0]` (~10-11pt) averages ~6-7px per glyph.
    let max_cols = ((width as usize) / 7).max(1);
    let mut wrapped = String::with_capacity(input.len() + 8);

    for (line_idx, raw_line) in input.split('\n').enumerate() {
        if line_idx > 0 {
            wrapped.push('\n');
        }
        if raw_line.chars().count() <= max_cols {
            wrapped.push_str(raw_line);
            continue;
        }

        let mut current_len = 0usize;

        for word in raw_line.split(' ') {
            let word_len = word.chars().count();
            if current_len > 0 {
                if current_len + 1 + word_len > max_cols {
                    wrapped.push('\n');
                    current_len = 0;
                } else {
                    wrapped.push(' ');
                    current_len += 1;
                }
            }

            if word_len > max_cols {
                for ch in word.chars() {
                    if current_len >= max_cols {
                        wrapped.push('\n');
                        current_len = 0;
                    }
                    wrapped.push(ch);
                    current_len += 1;
                }
            } else {
                wrapped.push_str(word);
                current_len += word_len;
            }
        }
    }

    wrapped
}

/// Increments a trailing parenthesized number ` (N)` or appends `" (2)"` if absent.
///
/// Mirrors `-[NSString stringWithIncrementedTrailingNumber]`.
pub fn string_with_incremented_trailing_number(input: &str) -> String {
    if let Some(without_close) = input.strip_suffix(')') {
        if let Some(open_pos) = without_close.rfind('(') {
            let digits = &without_close[open_pos + 1..];
            if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
                if let Ok(number) = digits.parse::<u128>() {
                    let next = number.saturating_add(1);
                    return format!("{}{next})", &without_close[..=open_pos]);
                }
            }
        }
    }
    format!("{input} (2)")
}

/// Capitalizes each ASCII/Unicode whitespace-delimited word similarly to `NSString.capitalizedString`.
fn capitalized_string(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut new_word = true;

    for ch in input.chars() {
        if ch.is_alphanumeric() {
            if new_word {
                for upper in ch.to_uppercase() {
                    out.push(upper);
                }
                new_word = false;
            } else {
                for lower in ch.to_lowercase() {
                    out.push(lower);
                }
            }
        } else {
            out.push(ch);
            new_word = !ch.is_alphanumeric();
        }
    }

    out
}

/// Returns a human-readable description for a path's extension, or `"File"` if none.
///
/// Mirrors `-[NSString fileTypeDescription]`.
pub fn file_type_description(path: &str) -> String {
    let ext = Path::new(path)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();

    if ext.is_empty() {
        return "File".to_string();
    }

    let known = match ext.as_str() {
        "mp4" | "m4v" => Some("MPEG-4 Movie"),
        "mov" => Some("QuickTime Movie"),
        "mkv" => Some("Matroska Video"),
        "avi" => Some("Audio Video Interleave"),
        "webm" => Some("WebM Video"),
        "ts" | "m2ts" => Some("MPEG-2 Transport Stream"),
        "mp3" => Some("MP3 Audio"),
        "flac" => Some("FLAC Audio"),
        "wav" => Some("Waveform Audio"),
        "ogg" | "oga" => Some("Ogg Audio"),
        "aac" | "m4a" => Some("MPEG-4 Audio"),
        "srt" => Some("SubRip Subtitle"),
        "ass" | "ssa" => Some("SubStation Alpha Subtitle"),
        "m3u" | "m3u8" => Some("M3U Playlist"),
        "pls" => Some("PLS Playlist"),
        _ => None,
    };

    if let Some(desc) = known {
        return desc.to_string();
    }

    format!("{} File", capitalized_string(&ext))
}

/// Splits a semicolon-separated VLC extension filter string, stripping `"*."` prefixes.
///
/// Mirrors `+[NSString extensionsArrayFromVLCStyleString:]`.
pub fn extensions_array_from_vlc_style_string(extensions_string: Option<&str>) -> Vec<String> {
    let Some(raw) = extensions_string else {
        return Vec::new();
    };

    raw.replace("*.", "")
        .split(';')
        .map(str::to_string)
        .collect()
}

/// Converts a Cocoa `unichar` (`u16`) key code into VLC's key code representation.
///
/// Mirrors `CocoaKeyToVLC`.
pub fn cocoa_key_to_vlc(key: u16) -> u32 {
    for &(ns_key, vlc_key) in NSKEYS_TO_VLCKEYS {
        if ns_key == key {
            return vlc_key;
        }
    }
    u32::from(key)
}

/// Converts an optional UTF-8 string into an owned `String` (empty on `None`).
///
/// Mirrors `toNSStr`.
pub fn to_ns_str(s: Option<&str>) -> String {
    s.unwrap_or("").to_string()
}

/// Replaces occurrences of `needle` with `replacement` using ASCII case-insensitive matching.
fn replace_ascii_case_insensitive(haystack: &str, needle: &str, replacement: &str) -> String {
    if needle.is_empty() {
        return haystack.to_string();
    }
    let haystack_lower = haystack.to_ascii_lowercase();
    let needle_lower = needle.to_ascii_lowercase();
    let mut result = String::with_capacity(haystack.len());
    let mut last_end = 0usize;

    for (start, _) in haystack_lower.match_indices(&needle_lower) {
        result.push_str(&haystack[last_end..start]);
        result.push_str(replacement);
        last_end = start + needle.len();
    }
    result.push_str(&haystack[last_end..]);
    result
}

/// Case-insensitive substring check matching `NSCaseInsensitiveSearch`.
fn contains_ascii_case_insensitive(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    haystack
        .to_ascii_lowercase()
        .contains(&needle.to_ascii_lowercase())
}

/// Normalizes a single VLC interface preference string (`"control"` or `"extraintf"`),
/// stripping `"macosx"` entries and returning `true` if modified.
///
/// Mirrors the `fixpref` macro inside `fixIntfSettings`.
pub fn fix_intf_pref(pref: &mut String) -> bool {
    if pref.is_empty() || !contains_ascii_case_insensitive(pref, "macosx") {
        return false;
    }

    if pref == "macosx" {
        pref.clear();
    }
    let without_leading_colon = replace_ascii_case_insensitive(pref, ":macosx", "");
    let without_trailing_colon =
        replace_ascii_case_insensitive(&without_leading_colon, "macosx:", "");
    *pref = without_trailing_colon;
    true
}

/// Fixes `"control"` and `"extraintf"` settings strings before saving, returning whether a restart
/// is required.
///
/// Mirrors `fixIntfSettings`.
pub fn fix_intf_settings(control: &mut String, extraintf: &mut String) -> bool {
    let changed_control = fix_intf_pref(control);
    let changed_extra = fix_intf_pref(extraintf);
    changed_control || changed_extra
}

/// Detects the VLC volume type for a mount path, optionally given an IOKit disc media class.
///
/// Mirrors `getVolumeTypeFromMountPath`.
pub fn get_volume_type_from_mount_path_with_media(
    mount_path: &str,
    media_class: Option<VolumeMediaClass>,
) -> String {
    let mount = Path::new(mount_path);
    if !mount.exists() {
        return String::new();
    }

    match media_class {
        Some(VolumeMediaClass::AudioCd) => return VLC_MEDIA_AUDIO_CD.to_string(),
        Some(VolumeMediaClass::BluRay) => return VLC_MEDIA_BD.to_string(),
        Some(VolumeMediaClass::Dvd) => {
            let audio_ts = mount.join("AUDIO_TS");
            if audio_ts.is_dir() {
                if let Ok(entries) = fs::read_dir(&audio_ts) {
                    for entry in entries.flatten() {
                        if let Some(ext) = entry.path().extension().and_then(|e| e.to_str()) {
                            let ext_lower = ext.to_ascii_lowercase();
                            if ext_lower == "aob" || ext_lower == "ifo" {
                                return VLC_MEDIA_AUDIO_DVD.to_string();
                            }
                        }
                    }
                }
            }
            return VLC_MEDIA_DVD.to_string();
        }
        None => {}
    }

    if contains_ascii_case_insensitive(mount_path, "VIDEO_TS") {
        return VLC_MEDIA_VIDEO_TS_FOLDER.to_string();
    }
    if contains_ascii_case_insensitive(mount_path, "BDMV") {
        return VLC_MEDIA_BDMV_FOLDER.to_string();
    }

    if let Ok(entries) = fs::read_dir(mount) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if let Some(name) = entry.file_name().to_str() {
                    if name.eq_ignore_ascii_case("SVCD") {
                        return VLC_MEDIA_SVCD.to_string();
                    }
                    if name.eq_ignore_ascii_case("VCD") {
                        return VLC_MEDIA_VCD.to_string();
                    }
                    if name.eq_ignore_ascii_case("BDMV") {
                        return VLC_MEDIA_BDMV_FOLDER.to_string();
                    }
                    if name.eq_ignore_ascii_case("VIDEO_TS") {
                        return VLC_MEDIA_VIDEO_TS_FOLDER.to_string();
                    }
                }
            }
        }
    }

    VLC_MEDIA_VIDEO_TS_FOLDER.to_string()
}

/// Filesystem-only volume type detection for a mount path.
///
/// Mirrors `getVolumeTypeFromMountPath` without IOKit hardware queries.
pub fn get_volume_type_from_mount_path(mount_path: &str) -> String {
    get_volume_type_from_mount_path_with_media(mount_path, None)
}

/// Constructs a raw BSD device node path (`/dev/r<name>`) from a mount source path.
///
/// Mirrors `getBSDNodeFromMountPath`.
pub fn get_bsd_node_from_mount_path(bsd_mount: Option<&str>) -> String {
    let Some(mount) = bsd_mount.filter(|s| !s.is_empty()) else {
        return String::new();
    };
    let Some(bsd_name) = Path::new(mount).file_name().and_then(|s| s.to_str()) else {
        return String::new();
    };
    format!("/dev/r{bsd_name}")
}

/// Strips `+` and `-` separator characters while preserving a trailing `+` or `-` key.
fn strip_key_separators(input: &str) -> String {
    let mut s = input.to_string();
    if s.is_empty() {
        return s;
    }

    if !s.ends_with('+') {
        s = s.replace('+', "");
    } else {
        s = s.replace('+', "");
        s.push('+');
    }

    if s.is_empty() {
        return s;
    }

    if !s.ends_with('-') {
        s = s.replace('-', "");
    } else {
        s = s.replace('-', "");
        s.push('-');
    }

    s
}

/// Converts a VLC hotkey string into a prettified macOS menu representation.
///
/// Mirrors `OSXStringKeyToString`.
pub fn osx_string_key_to_string(input: &str) -> String {
    if input.is_empty() {
        return "Not Set".to_string();
    }

    let mut s = strip_key_separators(input);

    // Modifiers
    s = s.replace("Command", "\u{2318}");
    s = s.replace("Alt", "\u{2325}");
    s = s.replace("Shift", "\u{21E7}");
    s = s.replace("Ctrl", "\u{2303}");

    // Non-character keys
    s = s.replace("Right", "\u{2192}");
    s = s.replace("Left", "\u{2190}");
    s = s.replace("Page Up", "\u{21DE}");
    s = s.replace("Page Down", "\u{21DF}");
    s = s.replace("Up", "\u{2191}");
    s = s.replace("Down", "\u{2193}");
    s = s.replace("Enter", "\u{21B5}");
    s = s.replace("Tab", "\u{21E5}");
    s = s.replace("Delete", "\u{232B}");

    capitalized_string(&s)
}

/// Converts a VLC key string into a Cocoa `keyEquivalent` string for menu items.
///
/// Mirrors `VLCKeyToString`.
pub fn vlc_key_to_string(key_str: Option<&str>) -> String {
    let Some(raw) = key_str else {
        return String::new();
    };

    let mut s = if !raw.is_empty() {
        let stripped = strip_key_separators(raw);
        stripped
            .replace("Command", "")
            .replace("Alt", "")
            .replace("Shift", "")
            .replace("Ctrl", "")
    } else {
        String::new()
    };

    if s.chars().count() > 1 {
        let mapped: Option<u16> = if s.contains("Page Up") {
            Some(NS_PAGE_UP_FUNCTION_KEY)
        } else if s.contains("Page Down") {
            Some(NS_PAGE_DOWN_FUNCTION_KEY)
        } else if s.contains("Up") {
            Some(NS_UP_ARROW_FUNCTION_KEY)
        } else if s.contains("Down") {
            Some(NS_DOWN_ARROW_FUNCTION_KEY)
        } else if s.contains("Right") {
            Some(NS_RIGHT_ARROW_FUNCTION_KEY)
        } else if s.contains("Left") {
            Some(NS_LEFT_ARROW_FUNCTION_KEY)
        } else if s.contains("Enter") {
            Some(NS_ENTER_CHARACTER)
        } else if s.contains("Insert") {
            Some(NS_INSERT_FUNCTION_KEY)
        } else if s.contains("Home") {
            Some(NS_HOME_FUNCTION_KEY)
        } else if s.contains("End") {
            Some(NS_END_FUNCTION_KEY)
        } else if s.contains("Menu") {
            Some(NS_MENU_FUNCTION_KEY)
        } else if s.contains("Tab") {
            Some(NS_TAB_CHARACTER)
        } else if s.contains("Backspace") {
            Some(NS_BACKSPACE_CHARACTER)
        } else if s.contains("Delete") {
            Some(NS_DELETE_CHARACTER)
        } else if s.contains("F12") {
            Some(NS_F12_FUNCTION_KEY)
        } else if s.contains("F11") {
            Some(NS_F11_FUNCTION_KEY)
        } else if s.contains("F10") {
            Some(NS_F10_FUNCTION_KEY)
        } else if s.contains("F9") {
            Some(NS_F9_FUNCTION_KEY)
        } else if s.contains("F8") {
            Some(NS_F8_FUNCTION_KEY)
        } else if s.contains("F7") {
            Some(NS_F7_FUNCTION_KEY)
        } else if s.contains("F6") {
            Some(NS_F6_FUNCTION_KEY)
        } else if s.contains("F5") {
            Some(NS_F5_FUNCTION_KEY)
        } else if s.contains("F4") {
            Some(NS_F4_FUNCTION_KEY)
        } else if s.contains("F3") {
            Some(NS_F3_FUNCTION_KEY)
        } else if s.contains("F2") {
            Some(NS_F2_FUNCTION_KEY)
        } else if s.contains("F1") {
            Some(NS_F1_FUNCTION_KEY)
        } else if s.contains("Space") {
            return " ".to_string();
        } else {
            None
        };

        if let Some(code) = mapped {
            if let Some(ch) = char::from_u32(u32::from(code)) {
                s = ch.to_string();
            }
        }
    }

    s
}

/// Converts VLC modifier names in a shortcut string into Cocoa `NSEventModifierFlags`.
///
/// Mirrors `VLCModifiersToCocoa`.
pub fn vlc_modifiers_to_cocoa(shortcut: &str) -> u32 {
    let mut modifiers = 0u32;
    if shortcut.contains("Command") {
        modifiers |= NS_EVENT_MODIFIER_FLAG_COMMAND;
    }
    if shortcut.contains("Alt") {
        modifiers |= NS_EVENT_MODIFIER_FLAG_OPTION;
    }
    if shortcut.contains("Shift") {
        modifiers |= NS_EVENT_MODIFIER_FLAG_SHIFT;
    }
    if shortcut.contains("Ctrl") {
        modifiers |= NS_EVENT_MODIFIER_FLAG_CONTROL;
    }
    modifiers
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_time_formatting_and_parsing() {
        assert_eq!(string_with_time(0), "--:--");
        assert_eq!(string_with_time(-5), "--:--");
        assert_eq!(string_with_time(65), "01:05");
        assert_eq!(string_with_time(3661), "1:01:01");

        assert_eq!(string_with_time_from_milliseconds(0), "--:--");
        assert_eq!(string_with_time_from_milliseconds(125_000), "02:05");
        assert_eq!(
            string_with_duration(vlc_tick_from_sec(100), vlc_tick_from_sec(25), true),
            "-01:15"
        );
        assert_eq!(
            string_with_duration(vlc_tick_from_sec(100), vlc_tick_from_sec(25), false),
            "00:25"
        );

        assert_eq!(time_in_seconds_from_string_with_colons(Some("1:02:03")), 3723);
        assert_eq!(time_in_seconds_from_string_with_colons(Some("04:05")), 245);
        assert_eq!(time_in_seconds_from_string_with_colons(Some("42")), 42);
    }

    #[test]
    fn test_base64_and_trailing_number_and_extensions() {
        let encoded = base64_encoded_string("VLC media player");
        assert_eq!(encoded, "VkxDIG1lZGlhIHBsYXllcg==");
        assert_eq!(
            base64_decoded_string(&encoded).as_deref(),
            Some("VLC media player")
        );
        assert_eq!(b64_dec_ns_str(None), "");

        assert_eq!(string_with_incremented_trailing_number("Clip"), "Clip (2)");
        assert_eq!(
            string_with_incremented_trailing_number("Clip (2)"),
            "Clip (3)"
        );
        assert_eq!(
            string_with_incremented_trailing_number("Clip (99)"),
            "Clip (100)"
        );

        assert_eq!(
            extensions_array_from_vlc_style_string(Some("*.mp4;*.mkv;*.avi")),
            vec!["mp4", "mkv", "avi"]
        );
        assert_eq!(
            flag_emoji_string_for_country_code(Some("us")),
            Some("\u{1F1FA}\u{1F1F8}".to_string())
        );
        assert_eq!(flag_emoji_string_for_country_code(Some("USA")), None);
    }

    #[test]
    fn test_cocoa_key_and_modifier_mapping() {
        assert_eq!(cocoa_key_to_vlc(NS_UP_ARROW_FUNCTION_KEY), KEY_UP);
        assert_eq!(cocoa_key_to_vlc(NS_F12_FUNCTION_KEY), KEY_F12);
        assert_eq!(cocoa_key_to_vlc(NS_DELETE_CHARACTER), KEY_DELETE);
        assert_eq!(cocoa_key_to_vlc(b'a' as u16), b'a' as u32);

        assert_eq!(osx_string_key_to_string(""), "Not Set");
        assert_eq!(
            osx_string_key_to_string("Command-Shift-Right"),
            "\u{2318}\u{21E7}\u{2192}"
        );
        assert_eq!(osx_string_key_to_string("Ctrl-+"), "\u{2303}+");

        assert_eq!(vlc_key_to_string(Some("Command-Alt-Space")), " ");
        assert_eq!(
            vlc_key_to_string(Some("Command-F5")),
            char::from_u32(u32::from(NS_F5_FUNCTION_KEY))
                .unwrap()
                .to_string()
        );
        assert_eq!(
            vlc_modifiers_to_cocoa("Command-Shift-x"),
            NS_EVENT_MODIFIER_FLAG_COMMAND | NS_EVENT_MODIFIER_FLAG_SHIFT
        );
    }

    #[test]
    fn test_intf_settings_and_bsd_node() {
        let mut control = "http:MacOSX:telnet".to_string();
        let mut extra = "macosx".to_string();
        assert!(fix_intf_settings(&mut control, &mut extra));
        assert_eq!(control, "http:telnet");
        assert_eq!(extra, "");
        assert!(!fix_intf_settings(&mut control, &mut extra));

        assert_eq!(
            get_bsd_node_from_mount_path(Some("/dev/disk2s1")),
            "/dev/rdisk2s1"
        );
        assert_eq!(get_bsd_node_from_mount_path(None), "");
        assert!(equal_or_both_nil(None, None));
        assert!(!equal_or_both_nil(Some("a"), None));
    }
}
