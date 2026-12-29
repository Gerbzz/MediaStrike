//! Pure-Rust port of `videolan/vlc` `include/vlc_diffutil.h` (and its Myers
//! linear-space diff implementation from `src/misc/diffutil.c`).
//!
//! Copyright (C) 2022 VLC authors and VideoLAN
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

use crate::prelude::{VlcError, VlcResult};

/// Callback interface to access and compare elements from the old and new lists
/// (`vlc_diffutil_callback_t`).
pub trait VlcDiffutilCallback<Old: ?Sized, New: ?Sized> {
    /// Return the size of the old list.
    fn get_old_size(&self, list: &Old) -> u32;

    /// Return the size of the new list.
    fn get_new_size(&self, list: &New) -> u32;

    /// Compare two elements at `old_index` in `list_old` and `new_index` in `list_new`.
    fn is_same(&self, list_old: &Old, old_index: u32, list_new: &New, new_index: u32) -> bool;
}

/// Default [`VlcDiffutilCallback`] implementation for any slice `[T]` where `T: PartialEq`.
#[derive(Debug, Copy, Clone, Default)]
pub struct SliceDiffutilCallback;

impl<T: PartialEq> VlcDiffutilCallback<[T], [T]> for SliceDiffutilCallback {
    fn get_old_size(&self, list: &[T]) -> u32 {
        u32::try_from(list.len()).unwrap_or(u32::MAX)
    }

    fn get_new_size(&self, list: &[T]) -> u32 {
        u32::try_from(list.len()).unwrap_or(u32::MAX)
    }

    fn is_same(&self, list_old: &[T], old_index: u32, list_new: &[T], new_index: u32) -> bool {
        match (list_old.get(old_index as usize), list_new.get(new_index as usize)) {
            (Some(a), Some(b)) => a == b,
            _ => false,
        }
    }
}

/// Closure/function-backed [`VlcDiffutilCallback`] mirroring `vlc_diffutil_callback_t`.
pub struct VlcDiffutilCallbackFn<FOld, FNew, FSame> {
    pub get_old_size: FOld,
    pub get_new_size: FNew,
    pub is_same: FSame,
}

impl<Old, New, FOld, FNew, FSame> VlcDiffutilCallback<Old, New>
    for VlcDiffutilCallbackFn<FOld, FNew, FSame>
where
    Old: ?Sized,
    New: ?Sized,
    FOld: Fn(&Old) -> u32,
    FNew: Fn(&New) -> u32,
    FSame: Fn(&Old, u32, &New, u32) -> bool,
{
    fn get_old_size(&self, list: &Old) -> u32 {
        (self.get_old_size)(list)
    }

    fn get_new_size(&self, list: &New) -> u32 {
        (self.get_new_size)(list)
    }

    fn is_same(&self, list_old: &Old, old_index: u32, list_new: &New, new_index: u32) -> bool {
        (self.is_same)(list_old, old_index, list_new, new_index)
    }
}

/// Visitor callbacks invoked while walking a diff snake (`vlc_diffutil_snake_callback_t`).
pub trait VlcDiffutilSnakeCallback<Old: ?Sized, New: ?Sized> {
    /// Notify that the item from `list_new` at `pos_new` is inserted into `list_old` at `pos_old`.
    fn insert(&mut self, _list_old: &Old, _pos_old: u32, _list_new: &New, _pos_new: u32) {}

    /// Notify that the item from `list_old` at `pos_old` is removed
    /// (with `pos_new` indicating the corresponding position in `list_new`).
    fn remove(&mut self, _list_old: &Old, _pos_old: u32, _list_new: &New, _pos_new: u32) {}

    /// Notify that the item at `pos_old` in `list_old` is unchanged and corresponds to
    /// `pos_new` in `list_new`.
    fn equal(&mut self, _list_old: &Old, _pos_old: u32, _list_new: &New, _pos_new: u32) {}
}

/// Coordinates of a vertex on the Myers edit graph (`diffutil_snakepoint_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DiffutilSnakepoint {
    pub x: u32,
    pub y: u32,
}

/// Computed Myers diff snake (`diffutil_snake_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DiffutilSnake {
    points: Vec<DiffutilSnakepoint>,
}

impl DiffutilSnake {
    /// Return the snake vertices in order from `(0, 0)` to `(old_size, new_size)`.
    pub fn points(&self) -> &[DiffutilSnakepoint] {
        &self.points
    }

    /// Number of vertices in the snake.
    pub fn len(&self) -> usize {
        self.points.len()
    }

    /// Returns `true` if the snake contains no vertices.
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }
}

/// Type of change operation (`enum vlc_diffutil_op_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcDiffutilOpType {
    /// Items have been added to the list.
    Insert,
    /// Items have been removed from the list.
    Remove,
    /// Items have been moved within the list.
    Move,
    /// Current change should be ignored.
    Ignore,
}

pub const VLC_DIFFUTIL_OP_INSERT: VlcDiffutilOpType = VlcDiffutilOpType::Insert;
pub const VLC_DIFFUTIL_OP_REMOVE: VlcDiffutilOpType = VlcDiffutilOpType::Remove;
pub const VLC_DIFFUTIL_OP_MOVE: VlcDiffutilOpType = VlcDiffutilOpType::Move;
pub const VLC_DIFFUTIL_OP_IGNORE: VlcDiffutilOpType = VlcDiffutilOpType::Ignore;

/// Data positioned at `new_model[y]` is inserted at position `index` in the current model
/// (`struct vlc_diffutil_insert`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcDiffutilInsert {
    /// Data position in the old model.
    pub x: u32,
    /// Data position in the new model.
    pub y: u32,
    /// Insertion position in the updated model.
    pub index: u32,
}

/// Data positioned at `old_model[x]` is removed at position `index` in the current model
/// (`struct vlc_diffutil_remove`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcDiffutilRemove {
    /// Data position in the old model.
    pub x: u32,
    /// Data position in the new model.
    pub y: u32,
    /// Removal position in the updated model.
    pub index: u32,
}

/// Moves data from `model[from]` to `model[to]` (`struct vlc_diffutil_move`).
///
/// The positions `from` and `to` are given in the referential before the operation.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcDiffutilMove {
    /// Move origin.
    pub from: u32,
    /// Move destination.
    pub to: u32,
    /// Data position in the old model.
    pub x: u32,
    /// Data position in the new model.
    pub y: u32,
}

/// Tagged payload for a diff change (`union { insert; remove; move; }` + `type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcDiffutilOp {
    Insert(VlcDiffutilInsert),
    Remove(VlcDiffutilRemove),
    Move(VlcDiffutilMove),
    Ignore,
}

/// Represents a change to the model; each change assumes previous changes
/// have already been applied (`vlc_diffutil_change_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcDiffutilChange {
    /// Change operation and coordinates.
    pub op: VlcDiffutilOp,
    /// Number of elements to be inserted/removed/moved.
    pub count: u32,
}

impl VlcDiffutilChange {
    /// Return the operation kind (`enum vlc_diffutil_op_type`).
    pub const fn op_type(&self) -> VlcDiffutilOpType {
        match self.op {
            VlcDiffutilOp::Insert(_) => VlcDiffutilOpType::Insert,
            VlcDiffutilOp::Remove(_) => VlcDiffutilOpType::Remove,
            VlcDiffutilOp::Move(_) => VlcDiffutilOpType::Move,
            VlcDiffutilOp::Ignore => VlcDiffutilOpType::Ignore,
        }
    }

    /// Return the insert payload if this change is an insert.
    pub const fn as_insert(&self) -> Option<&VlcDiffutilInsert> {
        match &self.op {
            VlcDiffutilOp::Insert(v) => Some(v),
            _ => None,
        }
    }

    /// Return the remove payload if this change is a remove.
    pub const fn as_remove(&self) -> Option<&VlcDiffutilRemove> {
        match &self.op {
            VlcDiffutilOp::Remove(v) => Some(v),
            _ => None,
        }
    }

    /// Return the move payload if this change is a move.
    pub const fn as_move(&self) -> Option<&VlcDiffutilMove> {
        match &self.op {
            VlcDiffutilOp::Move(v) => Some(v),
            _ => None,
        }
    }

    /// Returns `true` if this change was superseded and marked `Ignore`.
    pub const fn is_ignored(&self) -> bool {
        matches!(self.op, VlcDiffutilOp::Ignore)
    }
}

/// List of changes produced by [`vlc_diffutil_build_change_list`] (`vlc_diffutil_changelist_t`).
pub type VlcDiffutilChangelist = Vec<VlcDiffutilChange>;

/// Result flags controlling change-list post-processing (`enum vlc_diffutil_result_flag`).
pub const VLC_DIFFUTIL_RESULT_NONE: u32 = 0;
/// Try to transform an insertion with a matching suppression into a move operation.
pub const VLC_DIFFUTIL_RESULT_MOVE: u32 = 0x1;
/// Aggregate similar consecutive operations into a single operation.
pub const VLC_DIFFUTIL_RESULT_AGGREGATE: u32 = 0x2;

#[derive(Copy, Clone)]
struct DiffutilBox {
    left: i64,
    right: i64,
    top: i64,
    bottom: i64,
    size: i64,
    delta: i64,
}

struct DiffutilContext<'a, Old: ?Sized, New: ?Sized, C: VlcDiffutilCallback<Old, New>> {
    op: &'a C,
    data_old: &'a Old,
    data_new: &'a New,
    z: i64,
    forward: Vec<i64>,
    backward: Vec<i64>,
}

#[inline]
fn pos_mod(x: i64, n: i64) -> usize {
    x.rem_euclid(n) as usize
}

fn forwards<Old: ?Sized, New: ?Sized, C: VlcDiffutilCallback<Old, New>>(
    ctx: &mut DiffutilContext<'_, Old, New, C>,
    b: &DiffutilBox,
    d: i64,
) -> Option<[DiffutilSnakepoint; 2]> {
    let z = ctx.z;
    let box_delta = b.delta;
    let mut k = d;
    while k >= -d {
        let c = k - box_delta;
        let (px, x_start) = if k == -d
            || (k != d && ctx.forward[pos_mod(k - 1, z)] < ctx.forward[pos_mod(k + 1, z)])
        {
            let px = ctx.forward[pos_mod(k + 1, z)];
            (px, px)
        } else {
            let px = ctx.forward[pos_mod(k - 1, z)];
            (px, px + 1)
        };

        let mut x = x_start;
        let mut y = b.top + (x - b.left) - k;
        let py = if d == 0 || x != px { y } else { y - 1 };

        while x < b.right
            && y < b.bottom
            && ctx.op.is_same(ctx.data_old, x as u32, ctx.data_new, y as u32)
        {
            x += 1;
            y += 1;
        }
        ctx.forward[pos_mod(k, z)] = x;

        if box_delta.rem_euclid(2) != 0
            && (-(d - 1) <= c && c <= d - 1)
            && y >= ctx.backward[pos_mod(c, z)]
        {
            return Some([
                DiffutilSnakepoint {
                    x: px as u32,
                    y: py as u32,
                },
                DiffutilSnakepoint {
                    x: x as u32,
                    y: y as u32,
                },
            ]);
        }

        k -= 2;
    }

    None
}

fn backward<Old: ?Sized, New: ?Sized, C: VlcDiffutilCallback<Old, New>>(
    ctx: &mut DiffutilContext<'_, Old, New, C>,
    b: &DiffutilBox,
    d: i64,
) -> Option<[DiffutilSnakepoint; 2]> {
    let z = ctx.z;
    let box_delta = b.delta;
    let mut c = d;
    while c >= -d {
        let k = c + box_delta;
        let (py, y_start) = if c == -d
            || (c != d && ctx.backward[pos_mod(c - 1, z)] > ctx.backward[pos_mod(c + 1, z)])
        {
            let py = ctx.backward[pos_mod(c + 1, z)];
            (py, py)
        } else {
            let py = ctx.backward[pos_mod(c - 1, z)];
            (py, py - 1)
        };

        let mut y = y_start;
        let mut x = b.left + (y - b.top) + k;
        let px = if d == 0 || y != py { x } else { x + 1 };

        while x > b.left
            && y > b.top
            && ctx
                .op
                .is_same(ctx.data_old, (x - 1) as u32, ctx.data_new, (y - 1) as u32)
        {
            x -= 1;
            y -= 1;
        }
        ctx.backward[pos_mod(c, z)] = y;

        if box_delta.rem_euclid(2) == 0 && (-d <= k && k <= d) && x <= ctx.forward[pos_mod(k, z)]
        {
            return Some([
                DiffutilSnakepoint {
                    x: x as u32,
                    y: y as u32,
                },
                DiffutilSnakepoint {
                    x: px as u32,
                    y: py as u32,
                },
            ]);
        }

        c -= 2;
    }

    None
}

fn find_midpoint<Old: ?Sized, New: ?Sized, C: VlcDiffutilCallback<Old, New>>(
    ctx: &mut DiffutilContext<'_, Old, New, C>,
    b: &DiffutilBox,
) -> Option<[DiffutilSnakepoint; 2]> {
    if b.size == 0 {
        return None;
    }

    let boxmax = (b.size + 1) / 2;
    ctx.forward[1] = b.left;
    ctx.backward[1] = b.bottom;

    for i in 0..=boxmax {
        if let Some(snake) = forwards(ctx, b, i) {
            return Some(snake);
        }
        if let Some(snake) = backward(ctx, b, i) {
            return Some(snake);
        }
    }

    None
}

fn merge_snake(
    start: DiffutilSnakepoint,
    stop: DiffutilSnakepoint,
    head: Option<Vec<DiffutilSnakepoint>>,
    tail: Option<Vec<DiffutilSnakepoint>>,
) -> Vec<DiffutilSnakepoint> {
    let mut snake = head.unwrap_or_else(|| vec![start]);
    match tail {
        Some(tail_pts) => snake.extend(tail_pts),
        None => snake.push(stop),
    }
    snake
}

fn diff_util_find_path<Old: ?Sized, New: ?Sized, C: VlcDiffutilCallback<Old, New>>(
    ctx: &mut DiffutilContext<'_, Old, New, C>,
    left: i64,
    top: i64,
    right: i64,
    bottom: i64,
) -> Option<Vec<DiffutilSnakepoint>> {
    let box_width = right - left;
    let box_height = bottom - top;
    let b = DiffutilBox {
        left,
        right,
        top,
        bottom,
        size: box_width + box_height,
        delta: box_width - box_height,
    };

    let snake = find_midpoint(ctx, &b)?;
    let head = diff_util_find_path(ctx, b.left, b.top, snake[0].x as i64, snake[0].y as i64);
    let tail = diff_util_find_path(ctx, snake[1].x as i64, snake[1].y as i64, b.right, b.bottom);
    Some(merge_snake(snake[0], snake[1], head, tail))
}

/// Compute a diff model (`DiffutilSnake`) between `data_old` and `data_new`
/// (`vlc_diffutil_build_snake`).
///
/// The resulting snake can be walked directly via [`vlc_diffutil_walk_snake`] or
/// converted into an actionable change list via [`vlc_diffutil_build_change_list`].
pub fn vlc_diffutil_build_snake<
    Old: ?Sized,
    New: ?Sized,
    C: VlcDiffutilCallback<Old, New>,
>(
    diff_op: &C,
    data_old: &Old,
    data_new: &New,
) -> VlcResult<DiffutilSnake> {
    let old_size = diff_op.get_old_size(data_old);
    let new_size = diff_op.get_new_size(data_new);

    if old_size == 0 && new_size == 0 {
        return Ok(DiffutilSnake::default());
    }

    let z = 2i64 * (old_size as i64 + new_size as i64) + 1;
    let z_usize = usize::try_from(z)
        .map_err(|_| VlcError::InvalidArg("diff input dimensions overflow buffer size".into()))?;

    let mut ctx = DiffutilContext {
        op: diff_op,
        data_old,
        data_new,
        z,
        forward: vec![0; z_usize],
        backward: vec![0; z_usize],
    };

    let points = diff_util_find_path(&mut ctx, 0, 0, old_size as i64, new_size as i64)
        .ok_or_else(|| VlcError::Generic("failed to compute diffutil snake".into()))?;

    Ok(DiffutilSnake { points })
}

/// Release a `DiffutilSnake` created by [`vlc_diffutil_build_snake`] (`vlc_diffutil_free_snake`).
pub fn vlc_diffutil_free_snake(_snake: DiffutilSnake) {}

/// Iterate over the snake and invoke `snake_op` on each equal/insert/remove operation
/// (`vlc_diffutil_walk_snake`).
pub fn vlc_diffutil_walk_snake<
    Old: ?Sized,
    New: ?Sized,
    S: VlcDiffutilSnakeCallback<Old, New>,
    C: VlcDiffutilCallback<Old, New>,
>(
    snake: &DiffutilSnake,
    snake_op: &mut S,
    diff_op: &C,
    data_old: &Old,
    data_new: &New,
) -> bool {
    let points = snake.points();
    for i in 1..points.len() {
        let mut x1 = points[i - 1].x;
        let mut y1 = points[i - 1].y;
        let x2 = points[i].x;
        let y2 = points[i].y;

        while x1 < x2 && y1 < y2 && diff_op.is_same(data_old, x1, data_new, y1) {
            snake_op.equal(data_old, x1, data_new, y1);
            x1 += 1;
            y1 += 1;
        }

        let sign = (x2 as i64 - x1 as i64) - (y2 as i64 - y1 as i64);
        if sign < 0 {
            snake_op.insert(data_old, x1, data_new, y1);
            y1 += 1;
        } else if sign > 0 {
            snake_op.remove(data_old, x1, data_new, y1);
            x1 += 1;
        }

        while x1 < x2 && y1 < y2 && diff_op.is_same(data_old, x1, data_new, y1) {
            snake_op.equal(data_old, x1, data_new, y1);
            x1 += 1;
            y1 += 1;
        }
    }

    true
}

struct BuildResultContext {
    result: VlcDiffutilChangelist,
    flags: u32,
    head: u32,
    count_insert: u32,
    count_remove: u32,
}

impl<Old: ?Sized, New: ?Sized> VlcDiffutilSnakeCallback<Old, New> for BuildResultContext {
    fn insert(&mut self, _list_old: &Old, pos_old: u32, _list_new: &New, pos_new: u32) {
        if (self.flags & VLC_DIFFUTIL_RESULT_AGGREGATE) != 0
            && (self.flags & VLC_DIFFUTIL_RESULT_MOVE) == 0
        {
            if let Some(prev) = self.result.last_mut() {
                if let VlcDiffutilOp::Insert(ins) = prev.op {
                    if ins.y + prev.count == pos_new {
                        self.head += 1;
                        prev.count += 1;
                        return;
                    }
                }
            }
        }

        let op = VlcDiffutilChange {
            op: VlcDiffutilOp::Insert(VlcDiffutilInsert {
                x: pos_old,
                y: pos_new,
                index: self.head,
            }),
            count: 1,
        };
        self.head += 1;
        self.count_insert += 1;
        self.result.push(op);
    }

    fn remove(&mut self, _list_old: &Old, pos_old: u32, _list_new: &New, pos_new: u32) {
        if (self.flags & VLC_DIFFUTIL_RESULT_AGGREGATE) != 0
            && (self.flags & VLC_DIFFUTIL_RESULT_MOVE) == 0
        {
            if let Some(prev) = self.result.last_mut() {
                if let VlcDiffutilOp::Remove(rem) = prev.op {
                    if rem.x + prev.count == pos_old {
                        prev.count += 1;
                        return;
                    }
                }
            }
        }

        let op = VlcDiffutilChange {
            op: VlcDiffutilOp::Remove(VlcDiffutilRemove {
                x: pos_old,
                y: pos_new,
                index: self.head,
            }),
            count: 1,
        };
        self.count_remove += 1;
        self.result.push(op);
    }

    fn equal(&mut self, _list_old: &Old, _pos_old: u32, _list_new: &New, _pos_new: u32) {
        self.head += 1;
    }
}

fn gather_move_changes<Old: ?Sized, New: ?Sized, C: VlcDiffutilCallback<Old, New>>(
    ctx: &mut BuildResultContext,
    diff_op: &C,
    data_old: &Old,
    data_new: &New,
    flags: u32,
) {
    let mut prev_idx: Option<usize> = None;
    let len = ctx.result.len();

    for i in 0..len {
        match ctx.result[i].op {
            VlcDiffutilOp::Insert(_) => ctx.count_insert = ctx.count_insert.saturating_sub(1),
            VlcDiffutilOp::Remove(_) => ctx.count_remove = ctx.count_remove.saturating_sub(1),
            VlcDiffutilOp::Move(_) | VlcDiffutilOp::Ignore => {}
        }

        if let VlcDiffutilOp::Insert(ins) = ctx.result[i].op {
            if ctx.count_remove > 0 {
                let mut delta: i64 = -1;
                for j in (i + 1)..len {
                    match ctx.result[j].op {
                        VlcDiffutilOp::Remove(rem) => {
                            if diff_op.is_same(data_old, rem.x, data_new, ins.y) {
                                let from = (rem.index as i64 + delta).max(0) as u32;
                                ctx.result[i].op = VlcDiffutilOp::Move(VlcDiffutilMove {
                                    from,
                                    to: ins.index,
                                    x: rem.x,
                                    y: ins.y,
                                });
                                ctx.result[j].op = VlcDiffutilOp::Ignore;
                                ctx.count_remove -= 1;
                                break;
                            } else {
                                delta += 1;
                            }
                        }
                        VlcDiffutilOp::Insert(_) => {
                            delta -= 1;
                        }
                        VlcDiffutilOp::Move(_) | VlcDiffutilOp::Ignore => {}
                    }
                }
            }
        } else if let VlcDiffutilOp::Remove(rem) = ctx.result[i].op {
            if ctx.count_insert > 0 {
                let mut delta: i64 = 1;
                for j in (i + 1)..len {
                    match ctx.result[j].op {
                        VlcDiffutilOp::Insert(ins) => {
                            if diff_op.is_same(data_old, rem.x, data_new, ins.y) {
                                let to = (ins.index as i64 + delta).max(0) as u32;
                                ctx.result[i].op = VlcDiffutilOp::Move(VlcDiffutilMove {
                                    from: rem.index,
                                    to,
                                    x: rem.x,
                                    y: ins.y,
                                });
                                ctx.result[j].op = VlcDiffutilOp::Ignore;
                                ctx.count_insert -= 1;
                                break;
                            } else {
                                delta -= 1;
                            }
                        }
                        VlcDiffutilOp::Remove(_) => {
                            delta += 1;
                        }
                        VlcDiffutilOp::Move(_) | VlcDiffutilOp::Ignore => {}
                    }
                }
            }
        }

        if (flags & VLC_DIFFUTIL_RESULT_AGGREGATE) != 0 {
            let cur_op = ctx.result[i].op;
            if matches!(cur_op, VlcDiffutilOp::Ignore) {
                continue;
            }

            if let Some(pi) = prev_idx {
                let prev = ctx.result[pi];
                let should_merge = match (prev.op, cur_op) {
                    (VlcDiffutilOp::Insert(p), VlcDiffutilOp::Insert(c)) => {
                        c.index == p.index + prev.count
                    }
                    (VlcDiffutilOp::Remove(p), VlcDiffutilOp::Remove(c)) => c.index == p.index,
                    (VlcDiffutilOp::Move(p), VlcDiffutilOp::Move(c)) => {
                        (c.from == p.from && c.to == p.to)
                            || (c.from == p.from + prev.count && c.to == p.to + prev.count)
                    }
                    _ => false,
                };

                if should_merge {
                    ctx.result[pi].count += 1;
                    ctx.result[i].op = VlcDiffutilOp::Ignore;
                }
            }

            if !ctx.result[i].is_ignored() {
                prev_idx = Some(i);
            }
        }
    }
}

/// Create a list of changes to transform `data_old` into `data_new`
/// (`vlc_diffutil_build_change_list`).
pub fn vlc_diffutil_build_change_list<
    Old: ?Sized,
    New: ?Sized,
    C: VlcDiffutilCallback<Old, New>,
>(
    snake: &DiffutilSnake,
    diff_op: &C,
    data_old: &Old,
    data_new: &New,
    flags: u32,
) -> VlcResult<VlcDiffutilChangelist> {
    let mut ctx = BuildResultContext {
        result: Vec::new(),
        flags,
        head: 0,
        count_insert: 0,
        count_remove: 0,
    };

    if !vlc_diffutil_walk_snake(snake, &mut ctx, diff_op, data_old, data_new) {
        return Err(VlcError::Generic("failed to walk diffutil snake".into()));
    }

    if (flags & VLC_DIFFUTIL_RESULT_MOVE) != 0 {
        gather_move_changes(&mut ctx, diff_op, data_old, data_new, flags);
    }

    Ok(ctx.result)
}

/// Release a `VlcDiffutilChangelist` created by [`vlc_diffutil_build_change_list`]
/// (`vlc_diffutil_free_change_list`).
pub fn vlc_diffutil_free_change_list(_changelist: VlcDiffutilChangelist) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply_changelist(old: &[char], new: &[char], changes: &[VlcDiffutilChange]) -> Vec<char> {
        let mut model = old.to_vec();
        for ch in changes {
            match ch.op {
                VlcDiffutilOp::Insert(ins) => {
                    let idx = ins.index as usize;
                    let start = ins.y as usize;
                    let count = ch.count as usize;
                    model.splice(idx..idx, new[start..start + count].iter().copied());
                }
                VlcDiffutilOp::Remove(rem) => {
                    let idx = rem.index as usize;
                    let count = ch.count as usize;
                    model.drain(idx..idx + count);
                }
                VlcDiffutilOp::Move(mv) => {
                    let from = mv.from as usize;
                    let to = mv.to as usize;
                    let count = ch.count as usize;
                    let moved: Vec<char> = model.drain(from..from + count).collect();
                    let insert_at = if from < to { to - count } else { to };
                    model.splice(insert_at..insert_at, moved);
                }
                VlcDiffutilOp::Ignore => {}
            }
        }
        model
    }

    #[test]
    fn constants_and_empty_lists() {
        assert_eq!(VLC_DIFFUTIL_RESULT_MOVE, 0x1);
        assert_eq!(VLC_DIFFUTIL_RESULT_AGGREGATE, 0x2);
        assert_eq!(VLC_DIFFUTIL_OP_INSERT, VlcDiffutilOpType::Insert);
        assert_eq!(VLC_DIFFUTIL_OP_REMOVE, VlcDiffutilOpType::Remove);
        assert_eq!(VLC_DIFFUTIL_OP_MOVE, VlcDiffutilOpType::Move);
        assert_eq!(VLC_DIFFUTIL_OP_IGNORE, VlcDiffutilOpType::Ignore);

        let cb = SliceDiffutilCallback;
        let empty: [char; 0] = [];
        let snake = vlc_diffutil_build_snake(&cb, &empty[..], &empty[..]).unwrap();
        assert!(snake.is_empty());

        let changes =
            vlc_diffutil_build_change_list(&snake, &cb, &empty[..], &empty[..], 0).unwrap();
        assert!(changes.is_empty());
    }

    #[test]
    fn insert_remove_and_aggregate() {
        let cb = SliceDiffutilCallback;
        let old: Vec<char> = "aBcDef".chars().collect();
        let new: Vec<char> = "acefXYZ".chars().collect();

        let snake = vlc_diffutil_build_snake(&cb, old.as_slice(), new.as_slice()).unwrap();
        let changes_raw =
            vlc_diffutil_build_change_list(&snake, &cb, old.as_slice(), new.as_slice(), 0).unwrap();
        assert_eq!(apply_changelist(&old, &new, &changes_raw), new);

        let changes_agg = vlc_diffutil_build_change_list(
            &snake,
            &cb,
            old.as_slice(),
            new.as_slice(),
            VLC_DIFFUTIL_RESULT_AGGREGATE,
        )
        .unwrap();
        assert_eq!(apply_changelist(&old, &new, &changes_agg), new);
        let last = changes_agg.last().unwrap();
        assert_eq!(last.op_type(), VlcDiffutilOpType::Insert);
        assert_eq!(last.count, 3);
    }

    #[test]
    fn move_forward_and_backward_with_aggregation() {
        let cb = SliceDiffutilCallback;

        // Forward move: "aBCdefg" -> "adeBCfg"
        let old_fwd: Vec<char> = "aBCdefg".chars().collect();
        let new_fwd: Vec<char> = "adeBCfg".chars().collect();
        let snake_fwd =
            vlc_diffutil_build_snake(&cb, old_fwd.as_slice(), new_fwd.as_slice()).unwrap();
        let changes_fwd = vlc_diffutil_build_change_list(
            &snake_fwd,
            &cb,
            old_fwd.as_slice(),
            new_fwd.as_slice(),
            VLC_DIFFUTIL_RESULT_MOVE | VLC_DIFFUTIL_RESULT_AGGREGATE,
        )
        .unwrap();
        assert_eq!(apply_changelist(&old_fwd, &new_fwd, &changes_fwd), new_fwd);
        let active_fwd: Vec<_> = changes_fwd.iter().filter(|c| !c.is_ignored()).collect();
        assert_eq!(active_fwd.len(), 1);
        assert_eq!(
            active_fwd[0].as_move(),
            Some(&VlcDiffutilMove {
                from: 1,
                to: 5,
                x: 1,
                y: 3
            })
        );
        assert_eq!(active_fwd[0].count, 2);

        // Backward move: "aBCDEFghij" -> "aghBCDEFij"
        let old_bwd: Vec<char> = "aBCDEFghij".chars().collect();
        let new_bwd: Vec<char> = "aghBCDEFij".chars().collect();
        let snake_bwd =
            vlc_diffutil_build_snake(&cb, old_bwd.as_slice(), new_bwd.as_slice()).unwrap();
        let changes_bwd = vlc_diffutil_build_change_list(
            &snake_bwd,
            &cb,
            old_bwd.as_slice(),
            new_bwd.as_slice(),
            VLC_DIFFUTIL_RESULT_MOVE | VLC_DIFFUTIL_RESULT_AGGREGATE,
        )
        .unwrap();
        assert_eq!(apply_changelist(&old_bwd, &new_bwd, &changes_bwd), new_bwd);
        let active_bwd: Vec<_> = changes_bwd.iter().filter(|c| !c.is_ignored()).collect();
        assert_eq!(active_bwd.len(), 1);
        assert_eq!(
            active_bwd[0].as_move(),
            Some(&VlcDiffutilMove {
                from: 6,
                to: 1,
                x: 6,
                y: 1
            })
        );
        assert_eq!(active_bwd[0].count, 2);
    }

    #[test]
    fn walk_snake_and_custom_callback_fn() {
        struct Recorder {
            equals: Vec<(u32, u32)>,
            inserts: Vec<(u32, u32)>,
            removes: Vec<(u32, u32)>,
        }
        impl VlcDiffutilSnakeCallback<[u8], [u8]> for Recorder {
            fn insert(&mut self, _: &[u8], pos_old: u32, _: &[u8], pos_new: u32) {
                self.inserts.push((pos_old, pos_new));
            }
            fn remove(&mut self, _: &[u8], pos_old: u32, _: &[u8], pos_new: u32) {
                self.removes.push((pos_old, pos_new));
            }
            fn equal(&mut self, _: &[u8], pos_old: u32, _: &[u8], pos_new: u32) {
                self.equals.push((pos_old, pos_new));
            }
        }

        let cb = VlcDiffutilCallbackFn {
            get_old_size: |s: &[u8]| s.len() as u32,
            get_new_size: |s: &[u8]| s.len() as u32,
            is_same: |a: &[u8], i: u32, b: &[u8], j: u32| a[i as usize] == b[j as usize],
        };

        let old = b"abc";
        let new = b"axc";
        let snake = vlc_diffutil_build_snake(&cb, &old[..], &new[..]).unwrap();
        let mut rec = Recorder {
            equals: Vec::new(),
            inserts: Vec::new(),
            removes: Vec::new(),
        };
        assert!(vlc_diffutil_walk_snake(&snake, &mut rec, &cb, &old[..], &new[..]));
        assert_eq!(rec.equals, vec![(0, 0), (2, 2)]);
        assert_eq!(rec.removes.len(), 1);
        assert_eq!(rec.inserts.len(), 1);

        vlc_diffutil_free_snake(snake);
    }
}
