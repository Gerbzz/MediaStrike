//! Pure-Rust port of `videolan/vlc` `src/linux/dirs.c` (Linux-specific directories).
//!
//! Copyright © 2008-2012 Rémi Denis-Courmont
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later, matching upstream `videolan/vlc`.

use std::fs::File;
use std::io::{BufRead, BufReader};
use std::sync::OnceLock;

use crate::prelude::*;

/// Maximum path length (`PATH_MAX` from `<linux/limits.h>`).
pub const PATH_MAX: usize = 4096;

/// Default compile-time fallback library directory (`LIBDIR`).
pub const LIBDIR: &str = "/usr/local/lib";

/// Path to the Linux process memory mappings pseudo-file.
pub const PROC_SELF_MAPS_PATH: &str = "/proc/self/maps";

static CACHED_LIB_DIR: OnceLock<String> = OnceLock::new();

fn parse_hex_addr(s: &str) -> Option<(usize, &str)> {
    let s = s.trim_start();
    let s = s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .unwrap_or(s);
    let hex_len = s.bytes().take_while(|b| b.is_ascii_hexdigit()).count();
    if hex_len == 0 {
        return None;
    }
    let (hex_part, rest) = s.split_at(hex_len);
    let val = usize::from_str_radix(hex_part, 16).ok()?;
    Some((val, rest))
}

/// Parses the `<start>-<end>` virtual address range prefix from a `/proc/self/maps` line,
/// matching `sscanf(line, "%p-%p", &start, &end) == 2`.
pub fn parse_maps_range(line: &str) -> Option<(usize, usize)> {
    let (start, rest) = parse_hex_addr(line)?;
    let rest = rest.strip_prefix('-')?;
    let (end, _) = parse_hex_addr(rest)?;
    Some((start, end))
}

/// Scans `/proc/self/maps` content for the mapping containing `needle` and extracts
/// the directory component of its mapped file path.
pub fn parse_lib_dir_from_maps<R: BufRead>(mut reader: R, needle: usize) -> Option<String> {
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match reader.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let line = String::from_utf8_lossy(&buf);
        let Some((start, end)) = parse_maps_range(&line) else {
            continue;
        };
        // This mapping contains the address of the target function.
        if needle < start || end <= needle {
            continue;
        }
        let Some(first_slash) = line.find('/') else {
            continue;
        };
        let Some(last_slash) = line.rfind('/') else {
            continue;
        };
        if last_slash < first_slash {
            continue;
        }
        return Some(line[first_slash..last_slash].to_owned());
    }
    None
}

/// Applies the `PATH_MAX` buffer limit check and fallback used by `config_GetLibDirOnce`.
pub fn resolve_lib_dir_with_limit(
    candidate: Option<String>,
    fallback: &str,
    max_len: usize,
) -> String {
    match candidate {
        Some(path) if path.len() < max_len => path,
        _ => fallback.to_owned(),
    }
}

/// Resolves the library directory for a given function address by inspecting `/proc/self/maps`,
/// falling back to `LIBDIR` if unavailable or unmatched.
pub fn config_get_lib_dir_raw_for_addr(needle: usize) -> String {
    let found = File::open(PROC_SELF_MAPS_PATH)
        .ok()
        .and_then(|file| parse_lib_dir_from_maps(BufReader::new(file), needle));
    found.unwrap_or_else(|| LIBDIR.to_owned())
}

/// Uncached Linux library directory lookup (`config_GetLibDirRaw`).
pub fn config_get_lib_dir_raw() -> String {
    let needle = (config_GetLibDir as fn() -> String) as *const () as usize;
    config_get_lib_dir_raw_for_addr(needle)
}

fn config_get_lib_dir_once() -> String {
    let path = config_get_lib_dir_raw();
    resolve_lib_dir_with_limit(Some(path), LIBDIR, PATH_MAX)
}

/// Returns the cached VLC library directory (`config_GetLibDir`).
///
/// Reading and parsing `/proc/self/maps` is slow, so the resolved path is cached once
/// for the lifetime of the process via `OnceLock`.
#[allow(non_snake_case)]
pub fn config_GetLibDir() -> String {
    CACHED_LIB_DIR.get_or_init(config_get_lib_dir_once).clone()
}

/// Idiomatic Rust alias for [`config_GetLibDir`].
pub fn config_get_lib_dir() -> String {
    config_GetLibDir()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn parses_proc_maps_address_ranges() {
        assert_eq!(
            parse_maps_range("7f123400-7f123500 r-xp 00000000 08:01 123 /usr/lib/libvlc.so"),
            Some((0x7f12_3400, 0x7f12_3500))
        );
        assert_eq!(
            parse_maps_range("  0x1000-0X2a00 r--p 00000000 00:00 0"),
            Some((0x1000, 0x2a00))
        );
        assert_eq!(parse_maps_range("not-a-range"), None);
        assert_eq!(parse_maps_range("1000- r-xp"), None);
        assert_eq!(parse_maps_range("ffffffffffffffffffffffffffff-1"), None);
    }

    #[test]
    fn finds_lib_dir_for_matching_mapping() {
        let sample_maps = "\
00400000-00450000 r-xp 00000000 08:01 100 /usr/bin/vlc\n\
7f000000-7f002000 rw-p 00000000 00:00 0 \n\
7f010000-7f020000 r-xp 00000000 00:00 0 [vdso]\n\
7f100000-7f150000 r-xp 00001000 08:01 200 /usr/lib/x86_64-linux-gnu/libvlccore.so.9\n\
7f200000-7f210000 r-xp 00000000 08:01 201 /opt/vlc/libvlc.so (deleted)\n";

        // Address in anonymous/vdso mappings should not match.
        assert_eq!(
            parse_lib_dir_from_maps(Cursor::new(sample_maps), 0x7f01_0000),
            None
        );

        // Inclusive start boundary matches libvlccore.
        assert_eq!(
            parse_lib_dir_from_maps(Cursor::new(sample_maps), 0x7f10_0000),
            Some("/usr/lib/x86_64-linux-gnu".to_owned())
        );

        // Exclusive end boundary does not match libvlccore.
        assert_eq!(
            parse_lib_dir_from_maps(Cursor::new(sample_maps), 0x7f15_0000),
            None
        );

        // Deleted suffix still resolves parent directory cleanly.
        assert_eq!(
            parse_lib_dir_from_maps(Cursor::new(sample_maps), 0x7f20_0004),
            Some("/opt/vlc".to_owned())
        );
    }

    #[test]
    fn respects_path_max_and_fallback() {
        assert_eq!(
            resolve_lib_dir_with_limit(None, LIBDIR, PATH_MAX),
            LIBDIR
        );
        assert_eq!(
            resolve_lib_dir_with_limit(Some("/opt/custom/lib".to_owned()), LIBDIR, PATH_MAX),
            "/opt/custom/lib"
        );
        let too_long = "/".to_owned() + &"a".repeat(PATH_MAX - 1);
        assert_eq!(too_long.len(), PATH_MAX);
        assert_eq!(
            resolve_lib_dir_with_limit(Some(too_long), LIBDIR, PATH_MAX),
            LIBDIR
        );
    }

    #[test]
    fn config_get_lib_dir_is_cached_and_bounded() {
        let first = config_GetLibDir();
        let second = config_get_lib_dir();
        assert!(!first.is_empty());
        assert!(first.len() < PATH_MAX);
        assert_eq!(first, second);
    }
}
