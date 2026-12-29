//! Pure-Rust port of `videolan/vlc` `src/posix/sort.c` (POSIX sort back-end).
//!
//! Upstream provenance:
//! - File: `src/posix/sort.c` (and public header `include/vlc_sort.h`)
//! - Copyright © 2019 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Upstream `vlc_qsort` provides a reentrant sort matching the POSIX `qsort_r`
//! prototype `(base, nmemb, size, compar, arg)` and, under `HAVE_BROKEN_QSORT_R`,
//! adapts the FreeBSD `qsort_r` callback argument order via `struct compat_arg`
//! and `compar_compat`. In safe pure Rust, reentrant context passing is natively
//! supported by closures and `&mut Arg` without raw `void *` casts or `unsafe`.

use std::cmp::Ordering;

use crate::prelude::*;

/// Reentrancy adapter state mirroring upstream `struct compat_arg` from
/// `src/posix/sort.c` (`HAVE_BROKEN_QSORT_R` fallback).
#[derive(Debug)]
pub struct CompatArg<'a, Arg, F> {
    pub compar: F,
    pub arg: &'a mut Arg,
}

/// Converts a C-style tri-state comparator result (`< 0`, `0`, `> 0`) into a
/// Rust [`Ordering`].
#[inline]
pub const fn c_cmp_to_ordering(cmp: i32) -> Ordering {
    if cmp < 0 {
        Ordering::Less
    } else if cmp > 0 {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

/// Adapter callback mirroring upstream `compar_compat(arg, a, b)` which
/// forwards to `compar(a, b, arg)`.
#[inline]
pub fn compar_compat<T, Arg, F>(compat_arg: &mut CompatArg<'_, Arg, F>, a: &T, b: &T) -> i32
where
    F: FnMut(&T, &T, &mut Arg) -> i32,
{
    (compat_arg.compar)(a, b, compat_arg.arg)
}

/// Reentrant slice sort mirroring POSIX `vlc_qsort` with Rust [`Ordering`].
///
/// Sorts `base` in place using `compar(a, b, arg)`, passing the mutable user
/// context `arg` on every comparison without requiring `unsafe` or global state.
pub fn vlc_qsort<T, Arg, F>(base: &mut [T], mut compar: F, arg: &mut Arg)
where
    F: FnMut(&T, &T, &mut Arg) -> Ordering,
{
    if base.len() <= 1 {
        return;
    }
    base.sort_by(|a, b| compar(a, b, arg));
}

/// Reentrant slice sort mirroring upstream `vlc_qsort` with a C-style `i32`
/// comparator (`< 0`, `0`, `> 0`), routed through [`CompatArg`] and
/// [`compar_compat`].
pub fn vlc_qsort_c<T, Arg, F>(base: &mut [T], compar: F, arg: &mut Arg)
where
    F: FnMut(&T, &T, &mut Arg) -> i32,
{
    if base.len() <= 1 {
        return;
    }
    let mut compat = CompatArg { compar, arg };
    base.sort_by(|a, b| c_cmp_to_ordering(compar_compat(&mut compat, a, b)));
}

/// Reentrant byte-buffer sort mirroring the `(base, nmemb, size, compar, arg)`
/// contract of upstream `vlc_qsort` in safe Rust.
///
/// Sorts the first `nmemb` contiguous chunks of `size` bytes within `base` in
/// place according to `compar(a, b, arg)`. Returns [`VlcError::InvalidArg`] if
/// `nmemb * size` overflows `usize` or exceeds `base.len()`.
pub fn vlc_qsort_bytes<Arg, F>(
    base: &mut [u8],
    nmemb: usize,
    size: usize,
    mut compar: F,
    arg: &mut Arg,
) -> VlcResult<()>
where
    F: FnMut(&[u8], &[u8], &mut Arg) -> Ordering,
{
    let total_bytes = nmemb
        .checked_mul(size)
        .ok_or_else(|| VlcError::InvalidArg("nmemb * size overflow".to_string()))?;

    if total_bytes > base.len() {
        return Err(VlcError::InvalidArg(format!(
            "buffer length {} is smaller than required {} bytes",
            base.len(),
            total_bytes
        )));
    }

    if nmemb <= 1 || size == 0 {
        return Ok(());
    }

    let mut indices: Vec<usize> = (0..nmemb).collect();
    {
        let slice = &base[..total_bytes];
        indices.sort_by(|&ia, &ib| {
            let a = &slice[ia * size..(ia + 1) * size];
            let b = &slice[ib * size..(ib + 1) * size];
            compar(a, b, arg)
        });
    }

    // Apply the sorted index permutation in place via cycle decomposition.
    let mut tmp = vec![0u8; size];
    for start in 0..nmemb {
        if indices[start] == start {
            continue;
        }
        tmp.copy_from_slice(&base[start * size..(start + 1) * size]);
        let mut dst = start;
        loop {
            let src = indices[dst];
            indices[dst] = dst;
            if src == start {
                base[dst * size..(dst + 1) * size].copy_from_slice(&tmp);
                break;
            }
            base.copy_within(src * size..(src + 1) * size, dst * size);
            dst = src;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct SortCtx {
        descending: bool,
        comparisons: usize,
    }

    #[test]
    fn test_vlc_qsort_reentrant_context() {
        let mut data = [5, 1, 4, 2, 3];
        let mut ctx = SortCtx {
            descending: false,
            comparisons: 0,
        };

        vlc_qsort(
            &mut data,
            |a, b, state| {
                state.comparisons += 1;
                if state.descending { b.cmp(a) } else { a.cmp(b) }
            },
            &mut ctx,
        );
        assert_eq!(data, [1, 2, 3, 4, 5]);
        assert!(ctx.comparisons > 0);

        ctx.descending = true;
        ctx.comparisons = 0;
        vlc_qsort(
            &mut data,
            |a, b, state| {
                state.comparisons += 1;
                if state.descending { b.cmp(a) } else { a.cmp(b) }
            },
            &mut ctx,
        );
        assert_eq!(data, [5, 4, 3, 2, 1]);
        assert!(ctx.comparisons > 0);
    }

    #[test]
    fn test_vlc_qsort_c_and_compat_arg() {
        assert_eq!(c_cmp_to_ordering(i32::MIN), Ordering::Less);
        assert_eq!(c_cmp_to_ordering(-1), Ordering::Less);
        assert_eq!(c_cmp_to_ordering(0), Ordering::Equal);
        assert_eq!(c_cmp_to_ordering(1), Ordering::Greater);
        assert_eq!(c_cmp_to_ordering(i32::MAX), Ordering::Greater);

        let mut empty: [i32; 0] = [];
        let mut scale = 1i32;
        vlc_qsort_c(&mut empty, |a, b, s| (a - b) * *s, &mut scale);
        assert_eq!(empty, []);

        let mut single = [42];
        vlc_qsort_c(&mut single, |a, b, s| (a - b) * *s, &mut scale);
        assert_eq!(single, [42]);

        let mut items = [30, 10, 50, 20, 40];
        scale = -1;
        vlc_qsort_c(
            &mut items,
            |a, b, s| match a.cmp(b) {
                Ordering::Less => -*s,
                Ordering::Greater => *s,
                Ordering::Equal => 0,
            },
            &mut scale,
        );
        assert_eq!(items, [50, 40, 30, 20, 10]);
    }

    #[test]
    fn test_vlc_qsort_bytes_sorts_fixed_records_and_preserves_tail() {
        // 5 records of 2 bytes each: [key, tag], plus 2 trailing sentinel bytes.
        let mut buf = [
            3, b'a',
            1, b'b',
            3, b'c',
            2, b'd',
            0, b'e',
            0xAA, 0xBB,
        ];
        let mut bias: u8 = 0;

        vlc_qsort_bytes(
            &mut buf,
            5,
            2,
            |a, b, offset| a[0].wrapping_add(*offset).cmp(&b[0].wrapping_add(*offset)),
            &mut bias,
        )
        .expect("valid byte slice should sort");

        // Keys sorted ascending; equal key `3` preserves original order ('a' before 'c');
        // trailing sentinel bytes remain untouched.
        assert_eq!(
            buf,
            [
                0, b'e',
                1, b'b',
                2, b'd',
                3, b'a',
                3, b'c',
                0xAA, 0xBB,
            ]
        );
    }

    #[test]
    fn test_vlc_qsort_bytes_edge_cases_and_errors() {
        let mut dummy = ();
        let mut small = [1u8, 2, 3];

        assert!(vlc_qsort_bytes(&mut small, 0, 2, |a, b, _| a.cmp(b), &mut dummy).is_ok());
        assert!(vlc_qsort_bytes(&mut small, 1, 2, |a, b, _| a.cmp(b), &mut dummy).is_ok());
        assert!(vlc_qsort_bytes(&mut small, 3, 0, |a, b, _| a.cmp(b), &mut dummy).is_ok());
        assert_eq!(small, [1, 2, 3]);

        let overflow = vlc_qsort_bytes(&mut small, usize::MAX, 2, |a, b, _| a.cmp(b), &mut dummy);
        assert!(matches!(overflow, Err(VlcError::InvalidArg(_))));

        let too_short = vlc_qsort_bytes(&mut small, 2, 2, |a, b, _| a.cmp(b), &mut dummy);
        assert!(matches!(too_short, Err(VlcError::InvalidArg(_))));
    }
}
