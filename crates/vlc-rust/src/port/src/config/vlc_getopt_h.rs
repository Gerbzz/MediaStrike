//! Pure-Rust port of `videolan/vlc` `src/config/vlc_getopt.h`.
//!
//! Upstream provenance:
//! - File: `src/config/vlc_getopt.h`
//! - Copyright (C) 1987-1997 Free Software Foundation, Inc.
//! - Copyright (C) 2005-2010 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides `VlcGetopt` (`vlc_getopt_t`), `VlcOption` (`struct vlc_option`),
//! and `vlc_getopt_long` for command-line short and long option parsing
//! with argument permutation and VLC's `is_obsolete` option metadata.

#[allow(unused_imports)]
use crate::prelude::*;
use std::sync::atomic::{AtomicI32, Ordering};

/// Return value from [`vlc_getopt_long`] when all options have been parsed.
pub const GETOPT_END: i32 = -1;

/// State preserved across successive calls to [`vlc_getopt_long`] (`vlc_getopt_t` / `struct vlc_getopt_s`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcGetopt {
    /// Argument value returned when an option takes an argument (`char *arg`).
    pub arg: Option<String>,
    /// Index in `argv` of the next element to be scanned (`int ind`).
    ///
    /// On entry, `0` means this is the first call (initialize).
    /// When [`vlc_getopt_long`] returns `-1`, this is the index of the first
    /// non-option element that the caller should scan.
    pub ind: usize,
    /// Set to an option character which was unrecognized (`int opt`).
    pub opt: i32,
    /// Remaining characters to be scanned in the current option element (`char *nextchar`).
    ///
    /// If `None` or `Some("")`, resume the scan by advancing to the next `argv` element.
    pub nextchar: Option<String>,
    /// Index in `argv` of the first skipped non-option (`int first_nonopt`).
    pub first_nonopt: usize,
    /// Index in `argv` right after the last skipped non-option (`int last_nonopt`).
    pub last_nonopt: usize,
}

impl VlcGetopt {
    /// Creates a fresh zero-initialized [`VlcGetopt`] state (`ind == 0`).
    pub fn new() -> Self {
        Self::default()
    }
}

/// C-style type alias matching `vlc_getopt_t`.
#[allow(non_camel_case_types)]
pub type vlc_getopt_t = VlcGetopt;

/// Description of a long-named option requested by the application (`struct vlc_option`).
#[derive(Debug, Clone, Copy)]
pub struct VlcOption<'a> {
    /// Long option name without leading `--` (`const char *name`).
    pub name: &'a str,
    /// `false` if the option does not take an argument; `true` if it requires one (`bool has_arg`).
    pub has_arg: bool,
    /// VLC-specific flag tracking whether the option is obsolete (`bool is_obsolete`).
    ///
    /// Obsolete options remain recognized for compatibility with a distinct warning,
    /// and are ignored by VLC's suggestion-matching feature.
    pub is_obsolete: bool,
    /// If `Some`, the referenced atomic is set to `val` when the option is found and
    /// [`vlc_getopt_long`] returns `0`; if `None`, [`vlc_getopt_long`] returns `val` (`int *flag`).
    pub flag: Option<&'a AtomicI32>,
    /// Value returned directly (when `flag` is `None`) or stored in `*flag` (`int val`).
    pub val: i32,
}

impl<'a> VlcOption<'a> {
    /// Constructs a non-obsolete [`VlcOption`] without an external flag pointer.
    pub const fn new(name: &'a str, has_arg: bool, val: i32) -> Self {
        Self {
            name,
            has_arg,
            is_obsolete: false,
            flag: None,
            val,
        }
    }
}

/// C-style type alias matching `struct vlc_option`.
#[allow(non_camel_case_types)]
pub type vlc_option<'a> = VlcOption<'a>;

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum OrderingMode {
    RequireOrder,
    Permute,
    ReturnInOrder,
}

struct ShortOptsSpec<'a> {
    ordering: OrderingMode,
    return_colon: bool,
    body: &'a str,
}

fn parse_shortopts_spec(shortopts: &str) -> ShortOptsSpec<'_> {
    let (ordering, rest) = if let Some(s) = shortopts.strip_prefix('+') {
        (OrderingMode::RequireOrder, s)
    } else if let Some(s) = shortopts.strip_prefix('-') {
        (OrderingMode::ReturnInOrder, s)
    } else {
        (OrderingMode::Permute, shortopts)
    };

    let (return_colon, body) = if let Some(s) = rest.strip_prefix(':') {
        (true, s)
    } else {
        (false, rest)
    };

    ShortOptsSpec {
        ordering,
        return_colon,
        body,
    }
}

fn find_short_opt(body: &str, target: char) -> Option<bool> {
    if target == ':' {
        return None;
    }
    let mut chars = body.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == ':' {
            continue;
        }
        let takes_arg = chars.peek() == Some(&':');
        if takes_arg {
            chars.next();
        }
        if ch == target {
            return Some(takes_arg);
        }
    }
    None
}

/// Exchanges the two adjacent subsequences `argv[first_nonopt..last_nonopt]` (non-options)
/// and `argv[last_nonopt..ind]` (newly scanned options), updating `first_nonopt` and `last_nonopt`.
fn exchange(argv: &mut [String], state: &mut VlcGetopt) {
    let bottom = state.first_nonopt;
    let middle = state.last_nonopt;
    let top = state.ind;
    if bottom < middle && middle < top && top <= argv.len() {
        argv[bottom..top].rotate_right(top - middle);
        state.first_nonopt += top - middle;
        state.last_nonopt = top;
    }
}

fn is_non_option(arg: &str) -> bool {
    !arg.starts_with('-') || arg == "-"
}

/// Parses short and long command-line options (`vlc_getopt_long`).
///
/// Mirrors the C signature:
/// `int vlc_getopt_long(int argc, char *const *argv, const char *shortopts,
///                      const struct vlc_option *longopts, int *longind,
///                      vlc_getopt_t *restrict state)`
///
/// - `argv[0]` is treated as the program name (matching C `argc`/`argv`).
/// - When `state.ind == 0`, `state` is initialized (`ind = 1`, `first_nonopt = 1`, `last_nonopt = 1`).
/// - Returns [`GETOPT_END`] (`-1`) when no more options remain, leaving `state.ind` pointing at the
///   first non-option argument.
/// - Returns `'?' as i32` (or `':' as i32` on missing argument when `shortopts` starts with `':'`)
///   for unrecognized, ambiguous, or malformed options.
pub fn vlc_getopt_long(
    argv: &mut [String],
    shortopts: &str,
    longopts: &[VlcOption<'_>],
    longind: Option<&mut usize>,
    state: &mut VlcGetopt,
) -> i32 {
    if argv.is_empty() {
        state.arg = None;
        state.nextchar = None;
        state.ind = 0;
        state.first_nonopt = 0;
        state.last_nonopt = 0;
        return GETOPT_END;
    }

    let spec = parse_shortopts_spec(shortopts);
    state.arg = None;

    if state.ind == 0 {
        state.ind = 1;
        state.first_nonopt = 1;
        state.last_nonopt = 1;
        state.nextchar = None;
        state.opt = 0;
    }

    let needs_next_elem = state.nextchar.as_deref().is_none_or(str::is_empty);
    if needs_next_elem {
        state.nextchar = None;

        if spec.ordering == OrderingMode::Permute {
            if state.last_nonopt > state.ind {
                state.last_nonopt = state.ind;
            }
            if state.first_nonopt > state.ind {
                state.first_nonopt = state.ind;
            }

            if state.first_nonopt != state.last_nonopt && state.last_nonopt != state.ind {
                exchange(argv, state);
            } else if state.last_nonopt != state.ind {
                state.first_nonopt = state.ind;
            }

            while state.ind < argv.len() && is_non_option(&argv[state.ind]) {
                state.ind += 1;
            }
            state.last_nonopt = state.ind;
        }

        if state.ind < argv.len() && argv[state.ind] == "--" {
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
            return GETOPT_END;
        }

        if is_non_option(&argv[state.ind]) {
            match spec.ordering {
                OrderingMode::RequireOrder => return GETOPT_END,
                OrderingMode::ReturnInOrder => {
                    state.arg = Some(argv[state.ind].clone());
                    state.ind += 1;
                    return 1;
                }
                OrderingMode::Permute => unreachable!("non-options already skipped in Permute mode"),
            }
        }

        // Handle long option `--name` or `--name=value`.
        if let Some(long_body) = argv[state.ind].strip_prefix("--") {
            let (opt_name, opt_val) = match long_body.split_once('=') {
                Some((n, v)) => (n, Some(v)),
                None => (long_body, None),
            };

            let mut exact_match: Option<(usize, &VlcOption<'_>)> = None;
            let mut prefix_matches: Vec<(usize, &VlcOption<'_>)> = Vec::new();

            for (idx, opt) in longopts.iter().enumerate() {
                if opt.name.is_empty() {
                    break;
                }
                if opt.name == opt_name {
                    exact_match = Some((idx, opt));
                    break;
                }
                if opt.name.starts_with(opt_name) {
                    prefix_matches.push((idx, opt));
                }
            }

            let found = if let Some(m) = exact_match {
                Some(m)
            } else if prefix_matches.len() == 1 {
                Some(prefix_matches[0])
            } else if prefix_matches.len() > 1 {
                // Ambiguous prefix match unless all matches are identical in behavior.
                let first = prefix_matches[0].1;
                let all_equivalent = prefix_matches.iter().all(|(_, o)| {
                    o.has_arg == first.has_arg
                        && o.val == first.val
                        && match (o.flag, first.flag) {
                            (Some(a), Some(b)) => std::ptr::eq(a, b),
                            (None, None) => true,
                            _ => false,
                        }
                });
                if all_equivalent {
                    Some(prefix_matches[0])
                } else {
                    state.ind += 1;
                    state.opt = 0;
                    return b'?' as i32;
                }
            } else {
                None
            };

            if let Some((option_index, pfound)) = found {
                state.ind += 1;
                if let Some(val_str) = opt_val {
                    if pfound.has_arg {
                        state.arg = Some(val_str.to_string());
                    } else {
                        state.opt = pfound.val;
                        return b'?' as i32;
                    }
                } else if pfound.has_arg {
                    if state.ind < argv.len() {
                        state.arg = Some(argv[state.ind].clone());
                        state.ind += 1;
                    } else {
                        state.opt = pfound.val;
                        return if spec.return_colon {
                            b':' as i32
                        } else {
                            b'?' as i32
                        };
                    }
                }

                if let Some(out_idx) = longind {
                    *out_idx = option_index;
                }
                return if let Some(flag) = pfound.flag {
                    flag.store(pfound.val, Ordering::Relaxed);
                    0
                } else {
                    pfound.val
                };
            }

            // Unrecognized long option.
            state.ind += 1;
            state.opt = 0;
            return b'?' as i32;
        }

        // Start a short option element (`-...`).
        let tail = argv[state.ind].strip_prefix('-').unwrap_or(&argv[state.ind]);
        state.nextchar = Some(tail.to_string());
    }

    // Scan next short option character from `state.nextchar`.
    let current = state.nextchar.take().unwrap_or_default();
    let mut chars = current.chars();
    let Some(c) = chars.next() else {
        state.ind += 1;
        return b'?' as i32;
    };
    let rest = chars.as_str();

    match find_short_opt(spec.body, c) {
        None => {
            if rest.is_empty() {
                state.ind += 1;
            } else {
                state.nextchar = Some(rest.to_string());
            }
            state.opt = c as i32;
            b'?' as i32
        }
        Some(false) => {
            if rest.is_empty() {
                state.ind += 1;
            } else {
                state.nextchar = Some(rest.to_string());
            }
            c as i32
        }
        Some(true) => {
            if !rest.is_empty() {
                state.arg = Some(rest.to_string());
                state.ind += 1;
                c as i32
            } else {
                state.ind += 1;
                if state.ind >= argv.len() {
                    state.opt = c as i32;
                    if spec.return_colon {
                        b':' as i32
                    } else {
                        b'?' as i32
                    }
                } else {
                    state.arg = Some(argv[state.ind].clone());
                    state.ind += 1;
                    c as i32
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_argv(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn test_short_options_clustered_and_arguments() {
        let mut argv = mk_argv(&["vlc", "-ab", "-o", "out.mp4", "-fraw", "input.mkv"]);
        let mut state = VlcGetopt::new();
        let mut parsed = Vec::new();

        loop {
            let opt = vlc_getopt_long(&mut argv, "abo:f:", &[], None, &mut state);
            if opt == GETOPT_END {
                break;
            }
            parsed.push((char::from_u32(opt as u32).unwrap(), state.arg.clone()));
        }

        assert_eq!(
            parsed,
            vec![
                ('a', None),
                ('b', None),
                ('o', Some("out.mp4".to_string())),
                ('f', Some("raw".to_string())),
            ]
        );
        assert_eq!(state.ind, 5);
        assert_eq!(argv[state.ind], "input.mkv");
    }

    #[test]
    fn test_long_options_flag_obsolete_and_equals() {
        let verbose_flag = AtomicI32::new(0);
        let longopts = [
            VlcOption {
                name: "verbose",
                has_arg: false,
                is_obsolete: false,
                flag: Some(&verbose_flag),
                val: 2,
            },
            VlcOption {
                name: "old-opt",
                has_arg: false,
                is_obsolete: true,
                flag: None,
                val: 1000,
            },
            VlcOption::new("codec", true, b'c' as i32),
        ];

        let mut argv = mk_argv(&["vlc", "--verbose", "--codec=h264", "--old-opt"]);
        let mut state = VlcGetopt::new();

        let mut longind = usize::MAX;
        assert_eq!(
            vlc_getopt_long(&mut argv, "c:", &longopts, Some(&mut longind), &mut state),
            0
        );
        assert_eq!(longind, 0);
        assert_eq!(verbose_flag.load(Ordering::Relaxed), 2);

        assert_eq!(
            vlc_getopt_long(&mut argv, "c:", &longopts, Some(&mut longind), &mut state),
            b'c' as i32
        );
        assert_eq!(longind, 2);
        assert_eq!(state.arg.as_deref(), Some("h264"));

        assert_eq!(
            vlc_getopt_long(&mut argv, "c:", &longopts, Some(&mut longind), &mut state),
            1000
        );
        assert_eq!(longind, 1);
        assert!(longopts[longind].is_obsolete);

        assert_eq!(
            vlc_getopt_long(&mut argv, "c:", &longopts, None, &mut state),
            GETOPT_END
        );
    }

    #[test]
    fn test_permutation_and_double_dash_terminator() {
        let mut argv = mk_argv(&["vlc", "first.mp4", "-v", "--", "-literal.mp4", "last.mp4"]);
        let mut state = VlcGetopt::new();

        assert_eq!(vlc_getopt_long(&mut argv, "v", &[], None, &mut state), b'v' as i32);
        assert_eq!(vlc_getopt_long(&mut argv, "v", &[], None, &mut state), GETOPT_END);
        assert_eq!(
            argv,
            mk_argv(&["vlc", "-v", "--", "first.mp4", "-literal.mp4", "last.mp4"])
        );
        assert_eq!(state.ind, 3);
        assert_eq!(&argv[state.ind..], &["first.mp4", "-literal.mp4", "last.mp4"]);
    }

    #[test]
    fn test_ambiguous_unknown_and_missing_arg() {
        let longopts = [
            VlcOption::new("version", false, 1),
            VlcOption::new("verbose", false, 2),
            VlcOption::new("file", true, b'f' as i32),
        ];

        let mut argv = mk_argv(&["vlc", "--ver", "-z", "--file"]);
        let mut state = VlcGetopt::new();

        // Ambiguous long prefix `--ver`
        assert_eq!(vlc_getopt_long(&mut argv, ":f:", &longopts, None, &mut state), b'?' as i32);
        assert_eq!(state.opt, 0);

        // Unknown short option `-z`
        assert_eq!(vlc_getopt_long(&mut argv, ":f:", &longopts, None, &mut state), b'?' as i32);
        assert_eq!(state.opt, b'z' as i32);

        // Missing required argument for `--file` with leading `:` in shortopts
        assert_eq!(vlc_getopt_long(&mut argv, ":f:", &longopts, None, &mut state), b':' as i32);
        assert_eq!(state.opt, b'f' as i32);

        assert_eq!(vlc_getopt_long(&mut argv, ":f:", &longopts, None, &mut state), GETOPT_END);

        // Missing required argument for short option `-f` (colon mode vs question-mark mode)
        let mut argv_short_colon = mk_argv(&["vlc", "-f"]);
        let mut state_short_colon = VlcGetopt::new();
        assert_eq!(
            vlc_getopt_long(&mut argv_short_colon, ":f:", &longopts, None, &mut state_short_colon),
            b':' as i32
        );
        assert_eq!(state_short_colon.opt, b'f' as i32);

        let mut argv_short_qmark = mk_argv(&["vlc", "-f"]);
        let mut state_short_qmark = VlcGetopt::new();
        assert_eq!(
            vlc_getopt_long(&mut argv_short_qmark, "f:", &longopts, None, &mut state_short_qmark),
            b'?' as i32
        );
        assert_eq!(state_short_qmark.opt, b'f' as i32);
    }
}
