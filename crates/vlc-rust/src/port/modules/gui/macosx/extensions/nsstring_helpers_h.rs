//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/extensions/NSString+Helpers.h`
//! (and its associated helper semantics from `NSString+Helpers.m`).
//!
//! Upstream provenance:
//! - Source path: `modules/gui/macosx/extensions/NSString+Helpers.h`
//! - Copyright (C) 2002-2025 VLC authors and VideoLAN
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module provides pure-Rust equivalents of the macOS GUI `NSString` helper
//! constants, translation wrappers, time/duration formatters and parsers,
//! Base64 codecs, trailing-number incrementers, VLC extension list parsing,
//! country-code flag emojis, mount-path volume classification, and Cocoa/VLC
//! key-shortcut and modifier conversions.

use std::fs;
use std::path::Path;

use crate::prelude::*;

/// Media volume type constant for Audio CDs (`kVLCMediaAudioCD`).
pub const K_VLC_MEDIA_AUDIO_CD: &str = "AudioCD";
/// Media volume type constant for Video DVDs (`kVLCMediaDVD`).
pub const K_VLC_MEDIA_DVD: &str = "DVD";
/// Media volume type constant for DVD-Audio discs (`kVLCMediaAudioDVD`).
pub const K_VLC_MEDIA_AUDIO_DVD: &str = "AudioDVD";
/// Media volume type constant for Video CDs (`kVLCMediaVCD`).
pub const K_VLC_MEDIA_VCD: &str = "VCD";
/// Media volume type constant for Super Video CDs (`kVLCMediaSVCD`).
pub const K_VLC_MEDIA_SVCD: &str = "SVCD";
/// Media volume type constant for Blu-ray discs (`kVLCMediaBD`).
pub const K_VLC_MEDIA_BD: &str = "Blu-ray";
/// Media volume type constant for `VIDEO_TS` folders (`kVLCMediaVideoTSFolder`).
pub const K_VLC_MEDIA_VIDEO_TS_FOLDER: &str = "VIDEO_TS";
/// Media volume type constant for `BDMV` folders (`kVLCMediaBDMVFolder`).
pub const K_VLC_MEDIA_BDMV_FOLDER: &str = "BDMV";
/// Media volume type constant for unknown media (`kVLCMediaUnknown`).
pub const K_VLC_MEDIA_UNKNOWN: &str = "Unknown";

// AppKit `NSEvent` / `NSText` function-key Unicode code points (`unichar`).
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

// AppKit `NSEventModifierFlags` bitmasks.
pub const NS_EVENT_MODIFIER_FLAG_SHIFT: u32 = 1 << 17;
pub const NS_EVENT_MODIFIER_FLAG_CONTROL: u32 = 1 << 18;
pub const NS_EVENT_MODIFIER_FLAG_OPTION: u32 = 1 << 19;
pub const NS_EVENT_MODIFIER_FLAG_COMMAND: u32 = 1 << 20;

// VLC key codes (`include/vlc_actions.h`).
pub const KEY_UNSET: u32 = 0x0000_0000;
pub const KEY_BACKSPACE: u32 = 0x08;
pub const KEY_TAB: u32 = 0x09;
pub const KEY_ENTER: u32 = 0x0D;
pub const KEY_ESC: u32 = 0x1B;
pub const KEY_LEFT: u32 = 0x0020_0000;
pub const KEY_RIGHT: u32 = 0x0021_0000;
pub const KEY_UP: u32 = 0x0022_0000;
pub const KEY_DOWN: u32 = 0x0023_0000;
pub const KEY_F1: u32 = 0x0023_0000 + (1 << 16);
pub const KEY_F2: u32 = 0x0023_0000 + (2 << 16);
pub const KEY_F3: u32 = 0x0023_0000 + (3 << 16);
pub const KEY_F4: u32 = 0x0023_0000 + (4 << 16);
pub const KEY_F5: u32 = 0x0023_0000 + (5 << 16);
pub const KEY_F6: u32 = 0x0023_0000 + (6 << 16);
pub const KEY_F7: u32 = 0x0023_0000 + (7 << 16);
pub const KEY_F8: u32 = 0x0023_0000 + (8 << 16);
pub const KEY_F9: u32 = 0x0023_0000 + (9 << 16);
pub const KEY_F10: u32 = 0x0023_0000 + (10 << 16);
pub const KEY_F11: u32 = 0x0023_0000 + (11 << 16);
pub const KEY_F12: u32 = 0x0023_0000 + (12 << 16);
pub const KEY_HOME: u32 = 0x0047_0000;
pub const KEY_END: u32 = 0x0048_0000;
pub const KEY_INSERT: u32 = 0x0049_0000;
pub const KEY_DELETE: u32 = 0x004A_0000;
pub const KEY_MENU: u32 = 0x004B_0000;
pub const KEY_PAGEUP: u32 = 0x004C_0000;
pub const KEY_PAGEDOWN: u32 = 0x004D_0000;

/// Mapping table from Cocoa `unichar` key values to VLC key codes (`nskeys_to_vlckeys`).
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

/// Port of `NSTR(s)`: returns `""` when `None`, or the string otherwise.
pub fn nstr(s: Option<&str>) -> String {
    match s {
        Some(text) => text.to_string(),
        None => String::new(),
    }
}

/// Port of `_NS(s)` for marking translatable static strings.
pub fn ns_str(s: &str) -> String {
    nstr(Some(s))
}

/// Port of `_NPS(s, p, n)` for pluralized translation formatting.
///
/// Replaces the first `%d`, `%i`, `%u`, `%ld`, `%lu`, or `{}` placeholder with `n`
/// if present, otherwise returns the selected singular/plural template.
pub fn nps_str(singular: &str, plural: &str, n: u64) -> String {
    let template = if n == 1 { singular } else { plural };
    for spec in ["%ld", "%lu", "%d", "%i", "%u", "{}"] {
        if let Some(pos) = template.find(spec) {
            let mut out = String::with_capacity(template.len() + 16);
            out.push_str(&template[..pos]);
            out.push_str(&n.to_string());
            out.push_str(&template[pos + spec.len()..]);
            return out;
        }
    }
    template.to_string()
}

/// Port of `_PNS(c, s)` for contextualized translation strings.
pub fn pns_str(_context: &str, s: &str) -> String {
    s.to_string()
}

/// Port of `toNSStr(const char * _Nullable str)`.
pub fn to_ns_str(s: Option<&str>) -> String {
    s.map(ToOwned::to_owned).unwrap_or_default()
}

/// Converts a raw nullable NUL-terminated UTF-8 byte slice to a `String`.
pub fn to_ns_str_bytes(bytes: Option<&[u8]>) -> String {
    let Some(raw) = bytes else {
        return String::new();
    };
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    String::from_utf8_lossy(&raw[..end]).into_owned()
}

/// Port of `CocoaKeyToVLC(unichar i_key)`: converts a Cocoa UTF-16 key code
/// into VLC's `u32` key representation.
pub fn cocoa_key_to_vlc(key: u16) -> u32 {
    for &(ns_key, vlc_key) in NSKEYS_TO_VLCKEYS {
        if ns_key == key {
            return vlc_key;
        }
    }
    u32::from(key)
}

/// Helper for `fixIntfSettings`: removes `"macosx"` interface entries from a single
/// colon-delimited preference string (`"control"` or `"extraintf"`).
///
/// Returns `Some(updated)` if a modification occurred, or `None` if unchanged.
pub fn fix_intf_settings_pref(pref_value: &str) -> Option<String> {
    if pref_value.is_empty() {
        return None;
    }
    let lower = pref_value.to_ascii_lowercase();
    if !lower.contains("macosx") {
        return None;
    }

    let mut work = if pref_value == "macosx" {
        String::new()
    } else {
        pref_value.to_string()
    };

    work = replace_ascii_case_insensitive(&work, ":macosx", "");
    work = replace_ascii_case_insensitive(&work, "macosx:", "");
    if work.eq_ignore_ascii_case("macosx") {
        work.clear();
    }

    Some(work)
}

/// Port of `fixIntfSettings(void)`: cleans `"macosx"` entries out of `"control"`
/// and `"extraintf"` preference strings and reports whether a restart is required.
pub fn fix_intf_settings(control: &mut String, extraintf: &mut String) -> bool {
    let mut needs_restart = false;
    if let Some(updated) = fix_intf_settings_pref(control) {
        *control = updated;
        needs_restart = true;
    }
    if let Some(updated) = fix_intf_settings_pref(extraintf) {
        *extraintf = updated;
        needs_restart = true;
    }
    needs_restart
}

/// Formats a `VlcTick` duration using VLC's `vlc_tick_to_str` convention
/// (`h:mm:ss` when `>= 1 hour`, `mm:ss` otherwise, prefixed by `'-'` if negative).
pub fn vlc_tick_to_str(ticks: VlcTick) -> String {
    if ticks < 0 {
        let abs_ticks = ticks.unsigned_abs();
        let abs_secs = abs_ticks / (CLOCK_FREQ as u64);
        return format!("-{}", format_unsigned_seconds(abs_secs));
    }
    let secs = (ticks as u64) / (CLOCK_FREQ as u64);
    format_unsigned_seconds(secs)
}

fn format_unsigned_seconds(total_secs: u64) -> String {
    let secs = total_secs % 60;
    let total_mins = total_secs / 60;
    let mins = total_mins % 60;
    let hours = total_mins / 60;
    if hours > 0 {
        format!("{hours}:{mins:02}:{secs:02}")
    } else {
        format!("{mins:02}:{secs:02}")
    }
}

/// Associated helpers matching the `@interface NSString (Helpers)` class and instance methods.
pub struct NsStringHelpers;

impl NsStringHelpers {
    /// Port of `+[NSString equalOrBothNil:to:]`.
    pub fn equal_or_both_nil(first: Option<&str>, second: Option<&str>) -> bool {
        first == second
    }

    /// Port of `+[NSString stringWithDuration:currentTime:negative:]`.
    pub fn string_with_duration(
        duration: VlcTick,
        current_time: VlcTick,
        negative: bool,
    ) -> String {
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

    /// Port of `+[NSString stringWithTime:]` (`time` in seconds).
    pub fn string_with_time(time: i64) -> String {
        if time > 0 {
            let total_secs = time as u64;
            format_unsigned_seconds(total_secs)
        } else {
            "--:--".to_string()
        }
    }

    /// Port of `+[NSString stringWithTimeFromTicks:]`.
    pub fn string_with_time_from_ticks(time: VlcTick) -> String {
        vlc_tick_to_str(time)
    }

    /// Port of `+[NSString stringWithTimeFromMilliseconds:]`.
    pub fn string_with_time_from_milliseconds(time_ms: i64) -> String {
        if time_ms <= 0 {
            return "--:--".to_string();
        }
        Self::string_with_time_from_ticks(vlc_tick_from_ms(time_ms))
    }

    /// Port of `+[NSString timeInSecondsFromStringWithColons:]`.
    ///
    /// Supports `SS`, `MM:SS`, and `HH:MM:SS` formats.
    pub fn time_in_seconds_from_string_with_colons(a_string: Option<&str>) -> isize {
        let Some(s) = a_string else {
            return 0;
        };
        let components: Vec<&str> = s.split(':').collect();
        match components.len() {
            3 => {
                let h = parse_nsstring_int_value(components[0]);
                let m = parse_nsstring_int_value(components[1]);
                let sec = parse_nsstring_int_value(components[2]);
                h.saturating_mul(3600)
                    .saturating_add(m.saturating_mul(60))
                    .saturating_add(sec)
            }
            2 => {
                let m = parse_nsstring_int_value(components[0]);
                let sec = parse_nsstring_int_value(components[1]);
                m.saturating_mul(60).saturating_add(sec)
            }
            _ => parse_nsstring_int_value(components[0]),
        }
    }

    /// Port of `+[NSString base64StringWithCString:]`.
    pub fn base64_string_with_c_string(cstring: Option<&str>) -> Option<String> {
        cstring.map(|s| base64_encode(s.as_bytes()))
    }

    /// Port of `-[NSString base64EncodedString]`.
    pub fn base64_encoded_string(s: &str) -> Option<String> {
        Some(base64_encode(s.as_bytes()))
    }

    /// Port of `-[NSString base64DecodedString]`.
    pub fn base64_decoded_string(s: &str) -> Option<String> {
        let bytes = base64_decode(s)?;
        String::from_utf8(bytes).ok()
    }

    /// Port of `-[NSString stringWrappedToWidth:]`.
    ///
    /// In pure Rust without AppKit font metrics, approximates pixel width using
    /// an average glyph advance of 7px per column (`max_cols = (width / 7).max(1)`)
    /// and wraps lines at word boundaries while preserving explicit newlines.
    pub fn string_wrapped_to_width(s: &str, width: i32) -> Option<String> {
        if width <= 0 {
            return Some(s.to_string());
        }
        let max_cols = ((width / 7).max(1)) as usize;
        let mut out_lines = Vec::new();
        for raw_line in s.split('\n') {
            if raw_line.is_empty() {
                out_lines.push(String::new());
                continue;
            }
            let mut current = String::new();
            let mut current_len = 0usize;
            for word in raw_line.split_whitespace() {
                let word_len = word.chars().count();
                if current.is_empty() {
                    current.push_str(word);
                    current_len = word_len;
                } else if current_len + 1 + word_len <= max_cols {
                    current.push(' ');
                    current.push_str(word);
                    current_len += 1 + word_len;
                } else {
                    out_lines.push(current);
                    current = word.to_string();
                    current_len = word_len;
                }
            }
            if !current.is_empty() {
                out_lines.push(current);
            }
        }
        Some(out_lines.join("\n"))
    }

    /// Port of `-[NSString stringWithIncrementedTrailingNumber]`.
    ///
    /// If the string ends with `(<digits>)`, increments that number; otherwise
    /// appends `" (2)"`.
    pub fn string_with_incremented_trailing_number(s: &str) -> Option<String> {
        if let Some(without_close) = s.strip_suffix(')') {
            if let Some(open_idx) = without_close.rfind('(') {
                let digits = &without_close[open_idx + 1..];
                if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
                    let value = digits.parse::<u64>().ok()?;
                    let next = value.saturating_add(1);
                    return Some(format!("{}{})", &s[..=open_idx], next));
                }
            }
        }
        Some(format!("{s} (2)"))
    }

    /// Port of `-[NSString fileTypeDescription]`.
    pub fn file_type_description(s: &str) -> String {
        let ext = Path::new(s)
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        if ext.is_empty() {
            return nstr(Some("File"));
        }
        let capitalized = capitalize_ascii_word(&ext);
        format!("{capitalized} File")
    }

    /// Port of `+[NSString extensionsArrayFromVLCStyleString:]`.
    pub fn extensions_array_from_vlc_style_string(
        extensions_string: Option<&str>,
    ) -> Option<Vec<String>> {
        let raw = extensions_string?;
        let cleaned = raw.replace("*.", "");
        Some(cleaned.split(';').map(ToOwned::to_owned).collect())
    }
}

/// Extension trait exposing `NSString (Helpers)` instance methods directly on `str`.
pub trait NsStringExt {
    fn base64_encoded_string(&self) -> Option<String>;
    fn base64_decoded_string(&self) -> Option<String>;
    fn string_wrapped_to_width(&self, width: i32) -> Option<String>;
    fn string_with_incremented_trailing_number(&self) -> Option<String>;
    fn file_type_description(&self) -> String;
}

impl NsStringExt for str {
    fn base64_encoded_string(&self) -> Option<String> {
        NsStringHelpers::base64_encoded_string(self)
    }

    fn base64_decoded_string(&self) -> Option<String> {
        NsStringHelpers::base64_decoded_string(self)
    }

    fn string_wrapped_to_width(&self, width: i32) -> Option<String> {
        NsStringHelpers::string_wrapped_to_width(self, width)
    }

    fn string_with_incremented_trailing_number(&self) -> Option<String> {
        NsStringHelpers::string_with_incremented_trailing_number(self)
    }

    fn file_type_description(&self) -> String {
        NsStringHelpers::file_type_description(self)
    }
}

/// Compatibility port of `B64DecNSStr(NSString * _Nullable s)`.
pub fn b64_dec_ns_str(s: Option<&str>) -> String {
    s.and_then(NsStringHelpers::base64_decoded_string)
        .unwrap_or_default()
}

/// Compatibility port of `B64EncAndFree(char * _Nullable cs)`.
pub fn b64_enc_and_free(cs: Option<String>) -> String {
    cs.and_then(|s| NsStringHelpers::base64_string_with_c_string(Some(&s)))
        .unwrap_or_default()
}

/// Port of `getVolumeTypeFromMountPath(NSString * _Nullable mountPath)`.
///
/// Inspects the mount directory structure for `VIDEO_TS`, `BDMV`, `AUDIO_TS`
/// (with `.aob`/`.ifo` for DVD-Audio), `SVCD`, and `VCD`. Returns `None` when
/// `mount_path` is `None` or cannot be inspected.
pub fn get_volume_type_from_mount_path(mount_path: Option<&str>) -> Option<String> {
    let mount = mount_path?;
    if mount.is_empty() {
        return Some(String::new());
    }

    let path = Path::new(mount);
    if !path.exists() {
        return Some(String::new());
    }

    let upper = mount.to_ascii_uppercase();
    if upper.contains("VIDEO_TS") {
        return Some(K_VLC_MEDIA_VIDEO_TS_FOLDER.to_string());
    }
    if upper.contains("BDMV") {
        return Some(K_VLC_MEDIA_BDMV_FOLDER.to_string());
    }

    // Check AUDIO_TS for Audio-DVD markers (.aob / .ifo).
    let audio_ts = path.join("AUDIO_TS");
    if audio_ts.is_dir() {
        if let Ok(entries) = fs::read_dir(&audio_ts) {
            for entry in entries.flatten() {
                if let Some(ext) = entry.path().extension().and_then(|e| e.to_str()) {
                    let lower_ext = ext.to_ascii_lowercase();
                    if lower_ext == "aob" || lower_ext == "ifo" {
                        return Some(K_VLC_MEDIA_AUDIO_DVD.to_string());
                    }
                }
            }
        }
    }

    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            let entry_path = entry.path();
            if !entry_path.is_dir() {
                continue;
            }
            let Some(name) = entry_path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name.eq_ignore_ascii_case("SVCD") {
                return Some(K_VLC_MEDIA_SVCD.to_string());
            }
            if name.eq_ignore_ascii_case("VCD") {
                return Some(K_VLC_MEDIA_VCD.to_string());
            }
            if name.eq_ignore_ascii_case("BDMV") {
                return Some(K_VLC_MEDIA_BDMV_FOLDER.to_string());
            }
            if name.eq_ignore_ascii_case("VIDEO_TS") {
                return Some(K_VLC_MEDIA_VIDEO_TS_FOLDER.to_string());
            }
        }
    }

    Some(K_VLC_MEDIA_VIDEO_TS_FOLDER.to_string())
}

/// Port of `getBSDNodeFromMountPath(NSString * _Nullable mountPath)`.
///
/// Formats a BSD raw device node path (`/dev/r<name>`) from a device or mount
/// path component when present; returns `Some("")` if `mount_path` is empty or
/// non-existent on the current host, or `None` when `mount_path` is `None`.
pub fn get_bsd_node_from_mount_path(mount_path: Option<&str>) -> Option<String> {
    let mount = mount_path?;
    if mount.is_empty() {
        return Some(String::new());
    }
    if let Some(stripped) = mount.strip_prefix("/dev/") {
        let bsd_name = Path::new(stripped)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(stripped);
        let raw_name = bsd_name.strip_prefix('r').unwrap_or(bsd_name);
        return Some(format!("/dev/r{raw_name}"));
    }
    Some(String::new())
}

/// Port of `flagEmojiStringForCountryCode(NSString * _Nullable countryCode)`.
///
/// Converts a 2-letter ISO 3166-1 alpha-2 country code to its regional indicator
/// flag emoji, returning `None` if invalid.
pub fn flag_emoji_string_for_country_code(country_code: Option<&str>) -> Option<String> {
    let code = country_code?;
    let upper = code.to_ascii_uppercase();
    let bytes = upper.as_bytes();
    if bytes.len() != 2 {
        return None;
    }

    let mut emoji = String::with_capacity(8);
    for &b in bytes {
        if !b.is_ascii_uppercase() {
            return None;
        }
        let scalar = 0x1F1E6u32 + u32::from(b - b'A');
        let ch = char::from_u32(scalar)?;
        emoji.push(ch);
    }
    Some(emoji)
}

/// Port of `OSXStringKeyToString(NSString * _Nullable theString)`.
///
/// Prettifies a VLC hotkey string using macOS glyph symbols (`⌘`, `⌥`, `⇧`, `⌃`,
/// arrow/navigation glyphs) and capitalizes remaining plain keys.
pub fn osx_string_key_to_string(the_string: Option<&str>) -> Option<String> {
    let raw = the_string?;
    if raw.is_empty() {
        return Some(ns_str("Not Set"));
    }

    let mut s = strip_key_separators(raw);
    for (token, replacement) in [
        ("Command", "\u{2318}"),
        ("Alt", "\u{2325}"),
        ("Shift", "\u{21E7}"),
        ("Ctrl", "\u{2303}"),
        ("Right", "\u{2192}"),
        ("Left", "\u{2190}"),
        ("Page Up", "\u{21DE}"),
        ("Page Down", "\u{21DF}"),
        ("Up", "\u{2191}"),
        ("Down", "\u{2193}"),
        ("Enter", "\u{21B5}"),
        ("Tab", "\u{21E5}"),
        ("Delete", "\u{232B}"),
    ] {
        s = s.replace(token, replacement);
    }
    Some(capitalize_string_ns_style(&s))
}

/// Port of `VLCKeyToString(char * _Nullable theChar)`.
///
/// Strips modifier names and returns the Cocoa `setKeyEquivalent` string
/// (using Cocoa Unicode function-key scalars for special keys).
pub fn vlc_key_to_string(the_char: Option<&str>) -> Option<String> {
    let Some(raw) = the_char else {
        return Some(String::new());
    };
    if raw.is_empty() {
        return Some(String::new());
    }

    let mut s = strip_key_separators(raw);
    for modifier in ["Command", "Alt", "Shift", "Ctrl"] {
        s = s.replace(modifier, "");
    }

    if s.chars().count() > 1 {
        let special_keys: &[(&str, Option<u16>, &str)] = &[
            ("Page Up", Some(NS_PAGE_UP_FUNCTION_KEY), ""),
            ("Page Down", Some(NS_PAGE_DOWN_FUNCTION_KEY), ""),
            ("Up", Some(NS_UP_ARROW_FUNCTION_KEY), ""),
            ("Down", Some(NS_DOWN_ARROW_FUNCTION_KEY), ""),
            ("Right", Some(NS_RIGHT_ARROW_FUNCTION_KEY), ""),
            ("Left", Some(NS_LEFT_ARROW_FUNCTION_KEY), ""),
            ("Enter", Some(NS_ENTER_CHARACTER), ""),
            ("Insert", Some(NS_INSERT_FUNCTION_KEY), ""),
            ("Home", Some(NS_HOME_FUNCTION_KEY), ""),
            ("End", Some(NS_END_FUNCTION_KEY), ""),
            ("Menu", Some(NS_MENU_FUNCTION_KEY), ""),
            ("Tab", Some(NS_TAB_CHARACTER), ""),
            ("Backspace", Some(NS_BACKSPACE_CHARACTER), ""),
            ("Delete", Some(NS_DELETE_CHARACTER), ""),
            ("F12", Some(NS_F12_FUNCTION_KEY), ""),
            ("F11", Some(NS_F11_FUNCTION_KEY), ""),
            ("F10", Some(NS_F10_FUNCTION_KEY), ""),
            ("F9", Some(NS_F9_FUNCTION_KEY), ""),
            ("F8", Some(NS_F8_FUNCTION_KEY), ""),
            ("F7", Some(NS_F7_FUNCTION_KEY), ""),
            ("F6", Some(NS_F6_FUNCTION_KEY), ""),
            ("F5", Some(NS_F5_FUNCTION_KEY), ""),
            ("F4", Some(NS_F4_FUNCTION_KEY), ""),
            ("F3", Some(NS_F3_FUNCTION_KEY), ""),
            ("F2", Some(NS_F2_FUNCTION_KEY), ""),
            ("F1", Some(NS_F1_FUNCTION_KEY), ""),
            ("Space", None, " "),
        ];

        for &(name, code, literal) in special_keys {
            if s.contains(name) {
                if let Some(unichar) = code {
                    if let Some(ch) = char::from_u32(u32::from(unichar)) {
                        return Some(ch.to_string());
                    }
                }
                return Some(literal.to_string());
            }
        }
    }

    Some(s)
}

/// Port of `VLCModifiersToCocoa(char * _Nullable theChar)`.
///
/// Extracts Cocoa `NSEventModifierFlags` bitmask from a VLC shortcut string.
pub fn vlc_modifiers_to_cocoa(the_char: Option<&str>) -> u32 {
    let Some(s) = the_char else {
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

// ---------------------------------------------------------------------------
// Internal pure-Rust helpers
// ---------------------------------------------------------------------------

fn strip_key_separators(input: &str) -> String {
    let mut s = input.to_string();
    if s.ends_with('+') {
        s = s.replace('+', "");
        s.push('+');
    } else {
        s = s.replace('+', "");
    }
    if s.ends_with('-') {
        s = s.replace('-', "");
        s.push('-');
    } else {
        s = s.replace('-', "");
    }
    s
}

fn capitalize_ascii_word(word: &str) -> String {
    let mut chars = word.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out = String::with_capacity(word.len());
    out.extend(first.to_uppercase());
    for c in chars {
        out.extend(c.to_lowercase());
    }
    out
}

/// Approximates Cocoa's `-[NSString capitalizedString]` for key display strings.
fn capitalize_string_ns_style(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut at_word_start = true;
    for ch in input.chars() {
        if ch.is_alphanumeric() {
            if at_word_start {
                out.extend(ch.to_uppercase());
                at_word_start = false;
            } else {
                out.extend(ch.to_lowercase());
            }
        } else {
            out.push(ch);
            at_word_start = true;
        }
    }
    out
}

fn parse_nsstring_int_value(s: &str) -> isize {
    let trimmed = s.trim_start();
    let mut chars = trimmed.char_indices().peekable();
    let mut end = 0usize;
    if let Some(&(_, sign)) = chars.peek() {
        if sign == '+' || sign == '-' {
            end += sign.len_utf8();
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

fn replace_ascii_case_insensitive(haystack: &str, needle: &str, replacement: &str) -> String {
    if needle.is_empty() {
        return haystack.to_string();
    }
    let hay_lower = haystack.to_ascii_lowercase();
    let needle_lower = needle.to_ascii_lowercase();
    if hay_lower.len() != haystack.len() || needle_lower.len() != needle.len() {
        return haystack.replace(needle, replacement);
    }

    let mut out = String::with_capacity(haystack.len());
    let mut cursor = 0usize;
    while let Some(rel) = hay_lower[cursor..].find(&needle_lower) {
        let match_start = cursor + rel;
        out.push_str(&haystack[cursor..match_start]);
        out.push_str(replacement);
        cursor = match_start + needle.len();
    }
    out.push_str(&haystack[cursor..]);
    out
}

const B64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0];
        let b1 = if chunk.len() > 1 { chunk[1] } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] } else { 0 };

        let n = (u32::from(b0) << 16) | (u32::from(b1) << 8) | u32::from(b2);
        out.push(B64_ALPHABET[((n >> 18) & 0x3F) as usize] as char);
        out.push(B64_ALPHABET[((n >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64_ALPHABET[((n >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(B64_ALPHABET[(n & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn base64_decode(input: &str) -> Option<Vec<u8>> {
    let filtered: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if filtered.len() % 4 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity((filtered.len() / 4) * 3);
    for (idx, chunk) in filtered.chunks_exact(4).enumerate() {
        let is_last = (idx + 1) * 4 == filtered.len();
        let v0 = b64_val(chunk[0])?;
        let v1 = b64_val(chunk[1])?;
        let p2 = chunk[2] == b'=';
        let p3 = chunk[3] == b'=';
        if (p2 || p3) && !is_last {
            return None;
        }
        if p2 && !p3 {
            return None;
        }

        let v2 = if p2 { 0 } else { b64_val(chunk[2])? };
        let v3 = if p3 { 0 } else { b64_val(chunk[3])? };

        let n = (u32::from(v0) << 18)
            | (u32::from(v1) << 12)
            | (u32::from(v2) << 6)
            | u32::from(v3);

        out.push(((n >> 16) & 0xFF) as u8);
        if !p2 {
            out.push(((n >> 8) & 0xFF) as u8);
        }
        if !p3 {
            out.push((n & 0xFF) as u8);
        }
    }
    Some(out)
}

fn b64_val(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_time_formatting_and_colon_parsing() {
        assert_eq!(NsStringHelpers::string_with_time(0), "--:--");
        assert_eq!(NsStringHelpers::string_with_time(-5), "--:--");
        assert_eq!(NsStringHelpers::string_with_time(65), "01:05");
        assert_eq!(NsStringHelpers::string_with_time(3661), "1:01:01");

        assert_eq!(
            NsStringHelpers::string_with_duration(
                vlc_tick_from_sec(120),
                vlc_tick_from_sec(45),
                false,
            ),
            "00:45"
        );
        assert_eq!(
            NsStringHelpers::string_with_duration(
                vlc_tick_from_sec(120),
                vlc_tick_from_sec(45),
                true,
            ),
            "-01:15"
        );
        assert_eq!(
            NsStringHelpers::string_with_time_from_milliseconds(0),
            "--:--"
        );
        assert_eq!(
            NsStringHelpers::string_with_time_from_milliseconds(90_000),
            "01:30"
        );

        assert_eq!(
            NsStringHelpers::time_in_seconds_from_string_with_colons(Some("1:02:03")),
            3723
        );
        assert_eq!(
            NsStringHelpers::time_in_seconds_from_string_with_colons(Some("05:10")),
            310
        );
        assert_eq!(
            NsStringHelpers::time_in_seconds_from_string_with_colons(Some("42")),
            42
        );
        assert_eq!(
            NsStringHelpers::time_in_seconds_from_string_with_colons(None),
            0
        );
    }

    #[test]
    fn test_base64_and_compat_helpers() {
        let encoded = "MediaStrike VLC".base64_encoded_string().unwrap();
        assert_eq!(encoded, "TWVkaWFTdHJpa2UgVkxD");
        assert_eq!(
            encoded.base64_decoded_string().as_deref(),
            Some("MediaStrike VLC")
        );
        assert_eq!(b64_dec_ns_str(Some(&encoded)), "MediaStrike VLC");
        assert_eq!(b64_dec_ns_str(Some("!!!invalid!!!")), "");
        assert_eq!(
            b64_enc_and_free(Some("hi".to_string())),
            "aGk="
        );
    }

    #[test]
    fn test_trailing_number_extensions_and_equality() {
        assert!(NsStringHelpers::equal_or_both_nil(None, None));
        assert!(!NsStringHelpers::equal_or_both_nil(Some("a"), None));
        assert!(NsStringHelpers::equal_or_both_nil(Some("vlc"), Some("vlc")));

        assert_eq!(
            "Playlist".string_with_incremented_trailing_number().as_deref(),
            Some("Playlist (2)")
        );
        assert_eq!(
            "Playlist (2)".string_with_incremented_trailing_number().as_deref(),
            Some("Playlist (3)")
        );

        assert_eq!(
            NsStringHelpers::extensions_array_from_vlc_style_string(Some("*.mp4;*.mkv;*.avi")),
            Some(vec!["mp4".into(), "mkv".into(), "avi".into()])
        );
        assert_eq!("movie.mkv".file_type_description(), "Mkv File");
        assert_eq!("README".file_type_description(), "File");
    }

    #[test]
    fn test_key_conversions_flags_and_intf_settings() {
        assert_eq!(cocoa_key_to_vlc(NS_UP_ARROW_FUNCTION_KEY), KEY_UP);
        assert_eq!(cocoa_key_to_vlc(NS_F12_FUNCTION_KEY), KEY_F12);
        assert_eq!(cocoa_key_to_vlc(b'a' as u16), u32::from(b'a'));

        let mods = vlc_modifiers_to_cocoa(Some("Command+Shift+Alt+Ctrl+k"));
        assert_eq!(
            mods,
            NS_EVENT_MODIFIER_FLAG_COMMAND
                | NS_EVENT_MODIFIER_FLAG_SHIFT
                | NS_EVENT_MODIFIER_FLAG_OPTION
                | NS_EVENT_MODIFIER_FLAG_CONTROL
        );
        assert_eq!(vlc_key_to_string(Some("Command+Space")).as_deref(), Some(" "));
        assert_eq!(
            osx_string_key_to_string(Some("Command+Shift+a")).as_deref(),
            Some("\u{2318}\u{21E7}A")
        );
        assert_eq!(
            osx_string_key_to_string(Some("")).as_deref(),
            Some("Not Set")
        );

        assert_eq!(
            flag_emoji_string_for_country_code(Some("us")).as_deref(),
            Some("\u{1F1FA}\u{1F1F8}")
        );
        assert_eq!(flag_emoji_string_for_country_code(Some("USA")), None);
        assert_eq!(flag_emoji_string_for_country_code(Some("1A")), None);

        let mut control = "macosx:http".to_string();
        let mut extraintf = "rc:macosx".to_string();
        assert!(fix_intf_settings(&mut control, &mut extraintf));
        assert_eq!(control, "http");
        assert_eq!(extraintf, "rc");
        assert!(!fix_intf_settings(&mut control, &mut extraintf));
    }
}
