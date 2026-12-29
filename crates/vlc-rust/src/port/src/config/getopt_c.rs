//! Pure-Rust port of `videolan/vlc` `src/config/getopt.c` (and its associated
//! structures from `src/config/vlc_getopt.h`).
//!
//! Copyright (C) 1987-1997 Free Software Foundation, Inc.
//! Copyright (C) 2005-2010 VLC authors and VideoLAN
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), preserving upstream `videolan/vlc` provenance.

#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::atomic::{AtomicI32, Ordering};

/// Sentinel return value from [`vlc_getopt_long`] when all options have been parsed.
pub const VLC_GETOPT_END: i32 = -1;

/// Reentrant scanner state for [`vlc_getopt_long`] (`vlc_getopt_t` / `struct vlc_getopt_s`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcGetopt {
    /// Argument value returned when an option takes an argument (or a non-option
    /// element when returned directly).
    pub arg: Option<String>,
    /// Index in `argv` of the next element to be scanned.
    ///
    /// On entry to [`vlc_getopt_long`], `0` means this is the first call and
    /// initializes internal state. When [`vlc_getopt_long`] returns `-1`, this is
    /// the index of the first non-option element that the caller should scan.
    pub ind: usize,
    /// Set to an unrecognized option character (or option `val` on long-option
    /// argument errors).
    pub opt: i32,
    /// Remaining characters to be scanned in the current option `argv` element.
    /// When empty, the next call advances to the next `argv` element.
    pub nextchar: String,
    /// Index in `argv` of the first skipped non-option element.
    pub first_nonopt: usize,
    /// Index in `argv` one past the last skipped non-option element.
    pub last_nonopt: usize,
}

impl VlcGetopt {
    /// Creates a fresh [`VlcGetopt`] state initialized with `ind = 0`.
    pub const fn new() -> Self {
        Self {
            arg: None,
            ind: 0,
            opt: 0,
            nextchar: String::new(),
            first_nonopt: 0,
            last_nonopt: 0,
        }
    }

    /// Resets the scanner state back to its initial unstarted values.
    pub fn reset(&mut self) {
        self.arg = None;
        self.ind = 0;
        self.opt = 0;
        self.nextchar.clear();
        self.first_nonopt = 0;
        self.last_nonopt = 0;
    }

    /// Returns the last parsed option argument as a string slice, if any.
    pub fn arg_str(&self) -> Option<&str> {
        self.arg.as_deref()
    }
}

/// Long-named option descriptor (`struct vlc_option`).
#[derive(Debug, Clone, Copy)]
pub struct VlcOption<'a> {
    /// Option name without leading `--`. An empty name terminates scanning
    /// (matching a `NULL` sentinel in C).
    pub name: &'a str,
    /// `true` if the option requires an argument (`--opt=val` or `--opt val`),
    /// `false` if it takes no argument.
    pub has_arg: bool,
    /// Custom VLC flag tracking whether the option is obsolete (used by
    /// suggestion matching to ignore deprecated options).
    pub is_obsolete: bool,
    /// When `Some`, [`vlc_getopt_long`] stores `val` into this atomic and
    /// returns `0`. When `None`, [`vlc_getopt_long`] returns `val`.
    pub flag: Option<&'a AtomicI32>,
    /// Value stored into `flag` or returned by [`vlc_getopt_long`].
    pub val: i32,
}

impl<'a> VlcOption<'a> {
    /// Terminating sentinel entry equivalent to `{ NULL, 0, false, NULL, 0 }`.
    pub const SENTINEL: Self = Self {
        name: "",
        has_arg: false,
        is_obsolete: false,
        flag: None,
        val: 0,
    };

    /// Creates a standard long option without a `flag` pointer.
    pub const fn new(name: &'a str, has_arg: bool, val: i32) -> Self {
        Self {
            name,
            has_arg,
            is_obsolete: false,
            flag: None,
            val,
        }
    }

    /// Creates a long option that writes `val` into `flag` and returns `0`.
    pub const fn with_flag(
        name: &'a str,
        has_arg: bool,
        flag: &'a AtomicI32,
        val: i32,
    ) -> Self {
        Self {
            name,
            has_arg,
            is_obsolete: false,
            flag: Some(flag),
            val,
        }
    }

    /// Creates an obsolete long option.
    pub const fn obsolete(name: &'a str, has_arg: bool, val: i32) -> Self {
        Self {
            name,
            has_arg,
            is_obsolete: true,
            flag: None,
            val,
        }
    }
}

/// Returns `true` if `arg` is a non-option element (`NONOPTION_P` in C:
/// does not start with `'-'` or is exactly `"-"`).
#[inline]
fn is_nonoption(arg: &str) -> bool {
    let bytes = arg.as_bytes();
    bytes.first() != Some(&b'-') || bytes.len() <= 1
}

/// Exchanges two adjacent subsequences of `argv`:
/// `[first_nonopt, last_nonopt)` (skipped non-options) and
/// `[last_nonopt, ind)` (processed options), updating `first_nonopt` and
/// `last_nonopt` to track the moved non-options.
fn exchange<S>(argv: &mut [S], state: &mut VlcGetopt) {
    let mut bottom = state.first_nonopt;
    let middle = state.last_nonopt;
    let mut top = state.ind.min(argv.len());

    while top > middle && middle > bottom {
        if top - middle > middle - bottom {
            // Bottom segment is the short one; swap with top part of top segment.
            let len = middle - bottom;
            let top_start = top - len;
            for i in 0..len {
                argv.swap(bottom + i, top_start + i);
            }
            top -= len;
        } else {
            // Top segment is the short one; swap with bottom part of bottom segment.
            let len = top - middle;
            for i in 0..len {
                argv.swap(bottom + i, middle + i);
            }
            bottom += len;
        }
    }

    state.first_nonopt += state.ind - state.last_nonopt;
    state.last_nonopt = state.ind;
}

enum LongMatch<'a> {
    Found(usize, &'a VlcOption<'a>),
    Ambiguous,
    NotFound,
}

/// Searches `longopts` for an exact or unique prefix match against `name`.
fn find_long_option<'a>(name: &str, longopts: &'a [VlcOption<'a>]) -> LongMatch<'a> {
    let mut found: Option<(usize, &'a VlcOption<'a>)> = None;
    let mut exact = false;
    let mut ambig = false;

    for (option_index, opt) in longopts.iter().enumerate() {
        if opt.name.is_empty() {
            break;
        }
        if opt.name.starts_with(name) {
            if name.len() == opt.name.len() {
                found = Some((option_index, opt));
                exact = true;
                break;
            } else if found.is_none() {
                found = Some((option_index, opt));
            } else {
                ambig = true;
            }
        }
    }

    if ambig && !exact {
        LongMatch::Ambiguous
    } else if let Some((idx, opt)) = found {
        LongMatch::Found(idx, opt)
    } else {
        LongMatch::NotFound
    }
}

/// Extracts the argument for a short option (`-W` or `x:`), returning
/// `Ok(arg)` or `Err(err_code)` (`':'` or `'?'`) when missing at end of `argv`.
fn take_short_opt_arg<S: AsRef<str>>(
    argv: &[S],
    optstring: &str,
    c: char,
    state: &mut VlcGetopt,
) -> Result<String, i32> {
    if !state.nextchar.is_empty() {
        let arg = std::mem::take(&mut state.nextchar);
        state.ind += 1;
        Ok(arg)
    } else if state.ind >= argv.len() {
        state.opt = c as i32;
        Err(if optstring.starts_with(':') {
            ':' as i32
        } else {
            '?' as i32
        })
    } else {
        let arg = argv[state.ind].as_ref().to_string();
        state.ind += 1;
        Ok(arg)
    }
}

/// Shared resolution for a matched long option (both `--opt` and `-W opt`).
fn resolve_long_option<S: AsRef<str>>(
    argv: &[S],
    optstring: &str,
    option_index: usize,
    opt: &VlcOption<'_>,
    after_name: Option<&str>,
    longind: Option<&mut usize>,
    state: &mut VlcGetopt,
    set_opt_on_err: bool,
) -> i32 {
    if let Some(inline_arg) = after_name {
        if opt.has_arg {
            state.arg = Some(inline_arg.to_string());
        } else {
            state.nextchar.clear();
            if set_opt_on_err {
                state.opt = opt.val;
            }
            return '?' as i32;
        }
    } else if opt.has_arg {
        if state.ind < argv.len() {
            state.arg = Some(argv[state.ind].as_ref().to_string());
            state.ind += 1;
        } else {
            state.nextchar.clear();
            if set_opt_on_err {
                state.opt = opt.val;
            }
            return if optstring.starts_with(':') {
                ':' as i32
            } else {
                '?' as i32
            };
        }
    }

    state.nextchar.clear();
    if let Some(li) = longind {
        *li = option_index;
    }
    if let Some(flag) = opt.flag {
        flag.store(opt.val, Ordering::Relaxed);
        return 0;
    }
    opt.val
}

/// Scans `argv` for short options in `optstring` and long options in `longopts`,
/// permuting non-option elements so they end up after all options.
///
/// Mirrors VLC's `vlc_getopt_long()` contract from `src/config/getopt.c`:
/// - `argv[0]` is skipped as the program name when `state.ind == 0`.
/// - Returns `-1` ([`VLC_GETOPT_END`]) when no more options remain, leaving
///   `state.ind` at the first non-option element.
/// - Returns `0` when a long option with `flag: Some(...)` matches.
/// - Returns `opt.val` when a long option with `flag: None` matches.
/// - Returns the short option character (`c as i32`) on a short option match.
/// - Returns `'?' as i32` (or `':' as i32` when `optstring` starts with `':'`
///   and a required argument is missing) on error.
pub fn vlc_getopt_long<S: AsRef<str>>(
    argv: &mut [S],
    optstring: &str,
    longopts: &[VlcOption<'_>],
    mut longind: Option<&mut usize>,
    state: &mut VlcGetopt,
) -> i32 {
    state.arg = None;

    if state.ind == 0 {
        state.first_nonopt = 1;
        state.last_nonopt = 1;
        state.ind = 1;
        state.nextchar.clear();
    }

    if state.nextchar.is_empty() {
        // Clamp first_nonopt/last_nonopt if the caller moved ind backwards.
        if state.last_nonopt > state.ind {
            state.last_nonopt = state.ind;
        }
        if state.first_nonopt > state.ind {
            state.first_nonopt = state.ind;
        }

        // Permute skipped non-options behind newly processed options.
        if state.first_nonopt != state.last_nonopt && state.last_nonopt != state.ind {
            exchange(argv, state);
        } else if state.last_nonopt != state.ind {
            state.first_nonopt = state.ind;
        }

        // Skip any additional non-options.
        while state.ind < argv.len() && is_nonoption(argv[state.ind].as_ref()) {
            state.ind += 1;
        }
        state.last_nonopt = state.ind;

        // Special `--` element forces premature end of options.
        if state.ind < argv.len() && argv[state.ind].as_ref() == "--" {
            state.ind += 1;

            if state.first_nonopt != state.last_nonopt && state.last_nonopt != state.ind {
                exchange(argv, state);
            } else if state.first_nonopt == state.last_nonopt {
                state.first_nonopt = state.ind;
            }
            state.last_nonopt = argv.len();
            state.ind = argv.len();
        }

        if state.ind >= argv.len() {
            if state.first_nonopt != state.last_nonopt {
                state.ind = state.first_nonopt;
            }
            return VLC_GETOPT_END;
        }

        if is_nonoption(argv[state.ind].as_ref()) {
            state.arg = Some(argv[state.ind].as_ref().to_string());
            state.ind += 1;
            return 1;
        }

        let cur = argv[state.ind].as_ref();
        let skip = if cur.as_bytes().get(1) == Some(&b'-') {
            2
        } else {
            1
        };
        state.nextchar = cur[skip..].to_string();
    }

    // Long option (`--...`)
    if state.ind < argv.len() && argv[state.ind].as_ref().as_bytes().get(1) == Some(&b'-') {
        let next = state.nextchar.clone();
        let (name, after_name) = match next.find('=') {
            Some(eq_idx) => (&next[..eq_idx], Some(&next[eq_idx + 1..])),
            None => (next.as_str(), None),
        };

        match find_long_option(name, longopts) {
            LongMatch::Ambiguous => {
                state.nextchar.clear();
                state.ind += 1;
                state.opt = 0;
                return '?' as i32;
            }
            LongMatch::Found(option_index, opt) => {
                state.ind += 1;
                return resolve_long_option(
                    argv,
                    optstring,
                    option_index,
                    opt,
                    after_name,
                    longind.as_deref_mut(),
                    state,
                    true,
                );
            }
            LongMatch::NotFound => {
                state.nextchar.clear();
                state.ind += 1;
                state.opt = 0;
                return '?' as i32;
            }
        }
    }

    // Short option (`-...`)
    let c = state.nextchar.remove(0);
    if state.nextchar.is_empty() {
        state.ind += 1;
    }

    let Some(opt_idx) = optstring.find(c) else {
        state.opt = c as i32;
        return '?' as i32;
    };
    if c == ':' {
        state.opt = c as i32;
        return '?' as i32;
    }
    let temp = &optstring[opt_idx..];

    // POSIX `-W foo` convenience alias for `--foo`.
    if temp.starts_with("W;") {
        let arg_str = match take_short_opt_arg(argv, optstring, c, state) {
            Ok(arg) => {
                state.arg = Some(arg.clone());
                arg
            }
            Err(err_code) => return err_code,
        };

        let (name, after_name) = match arg_str.find('=') {
            Some(eq_idx) => (&arg_str[..eq_idx], Some(&arg_str[eq_idx + 1..])),
            None => (arg_str.as_str(), None),
        };

        match find_long_option(name, longopts) {
            LongMatch::Ambiguous => {
                state.nextchar.clear();
                return '?' as i32;
            }
            LongMatch::Found(option_index, opt) => {
                return resolve_long_option(
                    argv,
                    optstring,
                    option_index,
                    opt,
                    after_name,
                    longind,
                    state,
                    false,
                );
            }
            LongMatch::NotFound => {
                state.nextchar.clear();
                return 'W' as i32;
            }
        }
    }

    // Short option taking a required argument (`x:`).
    let mut ret = c as i32;
    if temp.as_bytes().get(1) == Some(&b':') {
        match take_short_opt_arg(argv, optstring, c, state) {
            Ok(arg) => state.arg = Some(arg),
            Err(err_code) => ret = err_code,
        }
        state.nextchar.clear();
    }

    ret
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_options_clustering_and_permutation() {
        let mut argv = vec!["vlc", "movie.mkv", "-ab", "-o", "out.mp4", "extra.srt"];
        let mut state = VlcGetopt::new();
        let mut parsed = Vec::new();

        loop {
            let opt = vlc_getopt_long(&mut argv, "abo:", &[], None, &mut state);
            if opt == VLC_GETOPT_END {
                break;
            }
            parsed.push((opt, state.arg.clone()));
        }

        assert_eq!(
            parsed,
            vec![
                ('a' as i32, None),
                ('b' as i32, None),
                ('o' as i32, Some("out.mp4".to_string())),
            ]
        );
        assert_eq!(&argv[state.ind..], &["movie.mkv", "extra.srt"]);
    }

    #[test]
    fn long_options_abbreviation_flag_and_inline_arg() {
        let verbose_flag = AtomicI32::new(0);
        let longopts = [
            VlcOption::with_flag("verbose", false, &verbose_flag, 42),
            VlcOption::new("width", true, 0x100),
            VlcOption::new("window", true, 0x101),
            VlcOption::SENTINEL,
        ];

        let mut argv = vec!["vlc", "--verb", "--width=1920", "--wi"];
        let mut state = VlcGetopt::new();
        let mut longind = 0usize;

        let r1 = vlc_getopt_long(&mut argv, "", &longopts, Some(&mut longind), &mut state);
        assert_eq!(r1, 0);
        assert_eq!(longind, 0);
        assert_eq!(verbose_flag.load(Ordering::Relaxed), 42);

        let r2 = vlc_getopt_long(&mut argv, "", &longopts, Some(&mut longind), &mut state);
        assert_eq!(r2, 0x100);
        assert_eq!(longind, 1);
        assert_eq!(state.arg_str(), Some("1920"));

        // `--wi` is ambiguous between `width` and `window`.
        let r3 = vlc_getopt_long(&mut argv, "", &longopts, Some(&mut longind), &mut state);
        assert_eq!(r3, '?' as i32);
        assert_eq!(state.opt, 0);

        assert_eq!(
            vlc_getopt_long(&mut argv, "", &longopts, None, &mut state),
            VLC_GETOPT_END
        );
    }

    #[test]
    fn double_dash_and_missing_arg_colon_mode() {
        let longopts = [VlcOption::new("input", true, 'i' as i32)];

        let mut argv = vec!["vlc", "a.mp4", "--", "-b", "--input"];
        let mut state = VlcGetopt::new();
        assert_eq!(
            vlc_getopt_long(&mut argv, ":i:", &longopts, None, &mut state),
            VLC_GETOPT_END
        );
        assert_eq!(&argv[state.ind..], &["a.mp4", "-b", "--input"]);

        // Missing required argument returns ':' when optstring starts with ':'.
        let mut argv2 = vec!["vlc", "--input"];
        state.reset();
        assert_eq!(
            vlc_getopt_long(&mut argv2, ":i:", &longopts, None, &mut state),
            ':' as i32
        );
        assert_eq!(state.opt, 'i' as i32);
    }

    #[test]
    fn posix_dash_w_long_option_mapping() {
        let longopts = [
            VlcOption::new("rate", true, 200),
            VlcOption::obsolete("old-flag", false, 201),
        ];

        let mut argv = vec!["vlc", "-W", "rate=48000", "-Wunknown"];
        let mut state = VlcGetopt::new();
        let mut longind = 0usize;

        let r1 = vlc_getopt_long(&mut argv, "W;", &longopts, Some(&mut longind), &mut state);
        assert_eq!(r1, 200);
        assert_eq!(longind, 0);
        assert_eq!(state.arg_str(), Some("48000"));

        let r2 = vlc_getopt_long(&mut argv, "W;", &longopts, Some(&mut longind), &mut state);
        assert_eq!(r2, 'W' as i32);
        assert_eq!(state.arg_str(), Some("unknown"));

        assert_eq!(
            vlc_getopt_long(&mut argv, "W;", &longopts, None, &mut state),
            VLC_GETOPT_END
        );
    }
}
