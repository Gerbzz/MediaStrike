//! Pure-Rust port of `videolan/vlc` `include/vlc_sort.h`.
//!
//! Copyright © 2019 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::cmp::Ordering;

use crate::prelude::*;

/// Function pointer type matching the C `vlc_qsort` comparator signature
/// (`int (*compar)(const void *, const void *, void *)`).
///
/// Negative values indicate `a < b`, `0` indicates `a == b`, and positive
/// values indicate `a > b`.
pub type VlcQsortCCompar<T, Arg> = fn(&T, &T, &mut Arg) -> i32;

/// Function pointer type for idiomatic Rust `Ordering`-based reentrant
/// comparators.
pub type VlcQsortCompar<T, Arg> = fn(&T, &T, &mut Arg) -> Ordering;

/// Sort a slice with reentrancy and user-supplied context, mirroring `vlc_qsort`
/// (`cf. POSIX qsort_r`).
///
/// Because the context `arg` and comparator `compar` are passed directly with
/// no global or thread-local state, nested (reentrant) and concurrent calls
/// are safe by construction.
pub fn vlc_qsort<T, Arg, F>(base: &mut [T], arg: &mut Arg, mut compar: F)
where
    F: FnMut(&T, &T, &mut Arg) -> Ordering,
{
    base.sort_unstable_by(|a, b| compar(a, b, arg));
}

/// Sort a slice using a C-style three-way integer comparator (`< 0`, `0`, `> 0`)
/// and reentrant context `arg`, mirroring `vlc_qsort`'s C comparator contract.
pub fn vlc_qsort_c<T, Arg, F>(base: &mut [T], arg: &mut Arg, mut compar: F)
where
    F: FnMut(&T, &T, &mut Arg) -> i32,
{
    base.sort_unstable_by(|a, b| compar(a, b, arg).cmp(&0));
}

/// Sort `nmemb` fixed-size elements of `size` bytes within `base` using a
/// reentrant byte-slice comparator, mirroring `vlc_qsort(void *base, size_t nmemb,
/// size_t size, compar, arg)` in safe Rust without `unsafe`.
///
/// Returns `Err(VlcError::InvalidArg)` if `nmemb * size` overflows `usize` or
/// exceeds `base.len()`. Trailing bytes beyond `nmemb * size` are left
/// untouched.
pub fn vlc_qsort_bytes<Arg, F>(
    base: &mut [u8],
    nmemb: usize,
    size: usize,
    arg: &mut Arg,
    mut compar: F,
) -> VlcResult<()>
where
    F: FnMut(&[u8], &[u8], &mut Arg) -> Ordering,
{
    let total = nmemb
        .checked_mul(size)
        .ok_or_else(|| VlcError::InvalidArg("nmemb * size overflows usize".to_string()))?;

    if total > base.len() {
        return Err(VlcError::InvalidArg(format!(
            "buffer too small: need {total} bytes for {nmemb} elements of {size} bytes, got {}",
            base.len()
        )));
    }

    if nmemb <= 1 || size == 0 {
        return Ok(());
    }

    let slice = &mut base[..total];
    let mut indices: Vec<usize> = (0..nmemb).collect();
    indices.sort_unstable_by(|&i, &j| {
        let a = &slice[i * size..(i + 1) * size];
        let b = &slice[j * size..(j + 1) * size];
        compar(a, b, arg)
    });

    // Apply the sorted permutation in-place via cycle decomposition.
    let mut visited = vec![false; nmemb];
    let mut scratch = vec![0u8; size];

    for start in 0..nmemb {
        if visited[start] || indices[start] == start {
            visited[start] = true;
            continue;
        }

        scratch.copy_from_slice(&slice[start * size..(start + 1) * size]);
        let mut cur = start;
        loop {
            visited[cur] = true;
            let next = indices[cur];
            if next == start {
                slice[cur * size..(cur + 1) * size].copy_from_slice(&scratch);
                break;
            }
            slice.copy_within(next * size..(next + 1) * size, cur * size);
            cur = next;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qsort_with_reentrant_context_and_direction() {
        struct SortCtx {
            descending: bool,
            comparisons: usize,
        }

        let mut data = [5, 1, 4, 2, 8, 3];
        let mut ctx = SortCtx {
            descending: false,
            comparisons: 0,
        };
        vlc_qsort(&mut data, &mut ctx, |a, b, c| {
            c.comparisons += 1;
            if c.descending { b.cmp(a) } else { a.cmp(b) }
        });
        assert_eq!(data, [1, 2, 3, 4, 5, 8]);
        assert!(ctx.comparisons > 0);

        ctx.descending = true;
        vlc_qsort(&mut data, &mut ctx, |a, b, c| {
            c.comparisons += 1;
            if c.descending { b.cmp(a) } else { a.cmp(b) }
        });
        assert_eq!(data, [8, 5, 4, 3, 2, 1]);
    }

    #[test]
    fn qsort_c_three_way_comparator_and_nested_reentrancy() {
        let mut items = vec![
            (3, vec![9, 1, 4]),
            (1, vec![7, 2]),
            (2, vec![5, 3, 8]),
        ];
        let mut scratch = [30, 10, 20];

        // Invoke a nested `vlc_qsort` inside the outer `vlc_qsort_c` comparator.
        vlc_qsort_c(&mut items, &mut scratch, |a, b, inner| {
            let mut asc = true;
            vlc_qsort(inner, &mut asc, |x, y, _| x.cmp(y));
            a.0 - b.0
        });

        assert_eq!(items.iter().map(|x| x.0).collect::<Vec<_>>(), vec![1, 2, 3]);
        assert_eq!(scratch, [10, 20, 30]);
    }

    #[test]
    fn qsort_bytes_fixed_stride_and_trailing_preservation() {
        // 4 elements of 2 bytes each (u16 LE), plus 2 trailing sentinel bytes.
        let mut buf = [
            0x20, 0x00, // 32
            0x05, 0x00, // 5
            0x00, 0x01, // 256
            0x0a, 0x00, // 10
            0xde, 0xad, // trailing untouched
        ];
        let mut mult: i32 = 1;
        vlc_qsort_bytes(&mut buf, 4, 2, &mut mult, |a, b, m| {
            let va = u16::from_le_bytes([a[0], a[1]]);
            let vb = u16::from_le_bytes([b[0], b[1]]);
            if *m < 0 { vb.cmp(&va) } else { va.cmp(&vb) }
        })
        .expect("valid byte sort");

        assert_eq!(
            buf,
            [
                0x05, 0x00, // 5
                0x0a, 0x00, // 10
                0x20, 0x00, // 32
                0x00, 0x01, // 256
                0xde, 0xad, // untouched
            ]
        );
    }

    #[test]
    fn qsort_bytes_edge_cases_and_bounds_errors() {
        let mut empty = [];
        let mut dummy = ();
        assert!(vlc_qsort_bytes(&mut empty, 0, 4, &mut dummy, |_, _, _| Ordering::Equal).is_ok());
        assert!(vlc_qsort_bytes(&mut empty, 10, 0, &mut dummy, |_, _, _| Ordering::Equal).is_ok());

        let mut small = [1u8, 2, 3];
        let err_bounds =
            vlc_qsort_bytes(&mut small, 2, 2, &mut dummy, |_, _, _| Ordering::Equal).unwrap_err();
        assert!(matches!(err_bounds, VlcError::InvalidArg(_)));

        let err_overflow =
            vlc_qsort_bytes(&mut small, usize::MAX, 2, &mut dummy, |_, _, _| Ordering::Equal)
                .unwrap_err();
        assert!(matches!(err_overflow, VlcError::InvalidArg(_)));
    }
}
