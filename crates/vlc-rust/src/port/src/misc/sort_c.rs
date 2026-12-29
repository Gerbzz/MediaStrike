//! Pure-Rust port of `videolan/vlc` `src/misc/sort.c` (reentrant sort back-end).
//!
//! Upstream provenance: `src/misc/sort.c` (`include/vlc_sort.h`)
//! Copyright © 2019 VLC authors and VideoLAN
//! Copyright © 2018 Rémi Denis-Courmont
//! Licensed under LGPL-2.1-or-later.
//!
//! In upstream VLC, `vlc_qsort` bridges C's non-reentrant `qsort` to the
//! POSIX/GNU `qsort_r`-style comparator `(a, b, arg)` by saving and restoring
//! `thread_local` comparator state across nested calls. In pure safe Rust,
//! closures and stack-scoped comparator arguments provide reentrant sorting
//! directly without thread-local mutable state or `unsafe`.

use std::cmp::Ordering;

use crate::prelude::*;

/// Sort a typed mutable slice using a C-style three-way comparator with an
/// explicit context argument (`vlc_qsort` / POSIX `qsort_r` semantics).
///
/// The comparator returns `< 0`, `0`, or `> 0` when the first element is less
/// than, equal to, or greater than the second element, respectively.
/// Reentrant (nested) calls from within `compar` are safe because no global or
/// thread-local state is shared.
pub fn vlc_qsort<T, C, F>(base: &mut [T], mut compar: F, arg: &mut C)
where
    F: FnMut(&T, &T, &mut C) -> i32,
{
    base.sort_by(|a, b| compar(a, b, arg).cmp(&0));
}

/// Sort a typed mutable slice using a Rust [`Ordering`] comparator with an
/// explicit context argument.
pub fn vlc_qsort_ord<T, C, F>(base: &mut [T], mut compar: F, arg: &mut C)
where
    F: FnMut(&T, &T, &mut C) -> Ordering,
{
    base.sort_by(|a, b| compar(a, b, arg));
}

/// Sort a raw byte buffer containing `nmemb` fixed-size elements of `size`
/// bytes each using a C-style three-way comparator with a context argument.
///
/// Mirrors the full `void vlc_qsort(void *base, size_t nmemb, size_t size,
/// int (*compar)(const void *, const void *, void *), void *arg)` contract in
/// safe Rust.
pub fn vlc_qsort_bytes<C, F>(
    base: &mut [u8],
    nmemb: usize,
    size: usize,
    mut compar: F,
    arg: &mut C,
) -> VlcResult<()>
where
    F: FnMut(&[u8], &[u8], &mut C) -> i32,
{
    let total_bytes = nmemb
        .checked_mul(size)
        .ok_or_else(|| VlcError::InvalidArg("nmemb * size overflow".to_string()))?;

    if total_bytes > base.len() {
        return Err(VlcError::InvalidArg(format!(
            "buffer too small: need {total_bytes} bytes, got {}",
            base.len()
        )));
    }

    if nmemb <= 1 || size == 0 {
        return Ok(());
    }

    let slice = &mut base[..total_bytes];
    let mut indices: Vec<usize> = (0..nmemb).collect();
    indices.sort_by(|&ia, &ib| {
        let a = &slice[ia * size..(ia + 1) * size];
        let b = &slice[ib * size..(ib + 1) * size];
        compar(a, b, arg).cmp(&0)
    });

    // Apply the sorted index permutation in-place via cycle decomposition.
    let mut visited = vec![false; nmemb];
    let mut tmp = vec![0u8; size];
    for start in 0..nmemb {
        if visited[start] || indices[start] == start {
            visited[start] = true;
            continue;
        }
        tmp.copy_from_slice(&slice[start * size..(start + 1) * size]);
        let mut cur = start;
        loop {
            visited[cur] = true;
            let next = indices[cur];
            if next == start {
                slice[cur * size..(cur + 1) * size].copy_from_slice(&tmp);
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
    fn sorts_with_context_direction() {
        let mut data = [5, 1, 4, 2, 3];
        let mut descending = false;
        vlc_qsort(
            &mut data,
            |a, b, desc| if *desc { b.cmp(a) as i32 } else { a.cmp(b) as i32 },
            &mut descending,
        );
        assert_eq!(data, [1, 2, 3, 4, 5]);

        descending = true;
        vlc_qsort(
            &mut data,
            |a, b, desc| if *desc { b.cmp(a) as i32 } else { a.cmp(b) as i32 },
            &mut descending,
        );
        assert_eq!(data, [5, 4, 3, 2, 1]);
    }

    #[test]
    fn supports_reentrant_nested_qsort() {
        // Mirrors sort.c's core guarantee: calling vlc_qsort inside a comparator
        // does not corrupt the outer sort's comparator or context.
        struct OuterCtx {
            multiplier: i32,
            nested_done: bool,
        }

        let mut outer = [30, 10, 20];
        let mut ctx = OuterCtx {
            multiplier: 1,
            nested_done: false,
        };

        vlc_qsort(
            &mut outer,
            |a, b, outer_ctx| {
                if !outer_ctx.nested_done {
                    let mut inner = [3, 1, 2];
                    let mut inner_scale = -1i32;
                    vlc_qsort(
                        &mut inner,
                        |x, y, scale| (*x * *scale).cmp(&(*y * *scale)) as i32,
                        &mut inner_scale,
                    );
                    assert_eq!(inner, [3, 2, 1]);
                    outer_ctx.nested_done = true;
                }
                (*a * outer_ctx.multiplier).cmp(&(*b * outer_ctx.multiplier)) as i32
            },
            &mut ctx,
        );

        assert!(ctx.nested_done);
        assert_eq!(outer, [10, 20, 30]);
    }

    #[test]
    fn sorts_byte_records_and_validates_bounds() {
        // 4 records of 2 bytes each: (key: u8, payload: u8)
        let mut buf = [3u8, b'c', 1, b'a', 4, b'd', 2, b'b'];
        let mut comparisons = 0usize;
        vlc_qsort_bytes(
            &mut buf,
            4,
            2,
            |a, b, count| {
                *count += 1;
                (a[0] as i32) - (b[0] as i32)
            },
            &mut comparisons,
        )
        .expect("valid byte sort");

        assert_eq!(buf, [1, b'a', 2, b'b', 3, b'c', 4, b'd']);
        assert!(comparisons > 0);

        let mut empty = [0u8; 2];
        assert!(matches!(
            vlc_qsort_bytes(&mut empty, 2, 4, |_, _, _: &mut ()| 0, &mut ()),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn handles_extreme_i32_comparator_values_and_empty_slices() {
        let mut empty: [i32; 0] = [];
        vlc_qsort(&mut empty, |_, _, _: &mut ()| i32::MIN, &mut ());

        let mut pair = [10, 2];
        vlc_qsort_ord(&mut pair, |a, b, _: &mut ()| a.cmp(b), &mut ());
        assert_eq!(pair, [2, 10]);

        let mut extremes = [2, 1];
        vlc_qsort(
            &mut extremes,
            |a, b, _: &mut ()| if a < b { i32::MIN } else if a > b { i32::MAX } else { 0 },
            &mut (),
        );
        assert_eq!(extremes, [1, 2]);
    }
}
