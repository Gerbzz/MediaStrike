//! Pure-Rust port of `videolan/vlc` `src/misc/diffutil.c` (and `include/vlc_diffutil.h`).
//!
//! Myers linear-space difference algorithm ("An O(ND) Difference Algorithm and Its Variations",
//! Eugene W. Myers) with snake walking, operation aggregation, and move detection.
//!
//! Upstream provenance:
//! - Original C source: `videolan/vlc` `src/misc/diffutil.c`
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

/// Flag: try to transform a matching insertion and removal into a move operation
/// (`VLC_DIFFUTIL_RESULT_MOVE`).
pub const VLC_DIFFUTIL_RESULT_MOVE: u32 = 0x1;

/// Flag: aggregate similar consecutive operations into a single operation
/// (`VLC_DIFFUTIL_RESULT_AGGREGATE`).
pub const VLC_DIFFUTIL_RESULT_AGGREGATE: u32 = 0x2;

/// A coordinate along the edit graph snake (`diffutil_snakepoint_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DiffutilSnakepoint {
    pub x: i32,
    pub y: i32,
}

/// Sequence of snake points representing an edit path (`diffutil_snake_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DiffutilSnake {
    pub points: Vec<DiffutilSnakepoint>,
}

impl DiffutilSnake {
    /// Creates an empty snake.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of points in the snake.
    pub fn len(&self) -> usize {
        self.points.len()
    }

    /// Returns `true` if the snake contains no points.
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// Returns the snake points as a slice.
    pub fn as_slice(&self) -> &[DiffutilSnakepoint] {
        &self.points
    }
}

/// Callback interface to access and compare elements from the old and new models
/// (`vlc_diffutil_callback_t`).
pub trait VlcDiffutilCallback<Old: ?Sized, New: ?Sized> {
    /// Returns the size of `list_old`.
    fn old_size(&self, list_old: &Old) -> u32;

    /// Returns the size of `list_new`.
    fn new_size(&self, list_new: &New) -> u32;

    /// Compares element `old_index` of `list_old` with `new_index` of `list_new`.
    fn is_same(&self, list_old: &Old, old_index: u32, list_new: &New, new_index: u32) -> bool;
}

/// Default `VlcDiffutilCallback` implementation for slices of `PartialEq` items.
#[derive(Debug, Copy, Clone, Default)]
pub struct SliceDiffutilCallback;

impl<T: PartialEq> VlcDiffutilCallback<[T], [T]> for SliceDiffutilCallback {
    fn old_size(&self, list_old: &[T]) -> u32 {
        list_old.len() as u32
    }

    fn new_size(&self, list_new: &[T]) -> u32 {
        list_new.len() as u32
    }

    fn is_same(&self, list_old: &[T], old_index: u32, list_new: &[T], new_index: u32) -> bool {
        list_old[old_index as usize] == list_new[new_index as usize]
    }
}

/// Callback interface invoked while walking a snake (`vlc_diffutil_snake_callback_t`).
pub trait VlcDiffutilSnakeCallback<Old: ?Sized, New: ?Sized> {
    /// Called when an item from `list_new` at `pos_new` is inserted at `pos_old` in `list_old`.
    fn insert(&mut self, _list_old: &Old, _pos_old: u32, _list_new: &New, _pos_new: u32) {}

    /// Called when an item from `list_old` at `pos_old` is removed.
    fn remove(&mut self, _list_old: &Old, _pos_old: u32, _list_new: &New, _pos_new: u32) {}

    /// Called when `list_old[pos_old]` and `list_new[pos_new]` are unchanged.
    fn equal(&mut self, _list_old: &Old, _pos_old: u32, _list_new: &New, _pos_new: u32) {}
}

/// Change operation kind (`enum vlc_diffutil_op_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcDiffutilOpType {
    /// Items have been added to the list (`VLC_DIFFUTIL_OP_INSERT`).
    Insert,
    /// Items have been removed from the list (`VLC_DIFFUTIL_OP_REMOVE`).
    Remove,
    /// Items have been moved within the list (`VLC_DIFFUTIL_OP_MOVE`).
    Move,
    /// Current change should be ignored (`VLC_DIFFUTIL_OP_IGNORE`).
    Ignore,
}

/// Insertion payload (`struct vlc_diffutil_insert`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcDiffutilInsert {
    /// Data position in the old model.
    pub x: u32,
    /// Data position in the new model.
    pub y: u32,
    /// Insertion position in the updated model.
    pub index: u32,
}

/// Removal payload (`struct vlc_diffutil_remove`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcDiffutilRemove {
    /// Data position in the old model.
    pub x: u32,
    /// Data position in the new model.
    pub y: u32,
    /// Removal position in the updated model.
    pub index: u32,
}

/// Move payload (`struct vlc_diffutil_move`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcDiffutilMove {
    /// Move origin in the referential before the operation.
    pub from: u32,
    /// Move destination in the referential before the operation.
    pub to: u32,
    /// Data position in the old model.
    pub x: u32,
    /// Data position in the new model.
    pub y: u32,
}

/// Typed operation payload corresponding to the C union in `vlc_diffutil_change_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcDiffutilOp {
    Insert(VlcDiffutilInsert),
    Remove(VlcDiffutilRemove),
    Move(VlcDiffutilMove),
    Ignore,
}

/// Represents a change to the model assuming previous changes have already been applied
/// (`vlc_diffutil_change_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcDiffutilChange {
    pub op: VlcDiffutilOp,
    pub count: u32,
}

impl VlcDiffutilChange {
    /// Returns the operation type (`vlc_diffutil_change_t::type`).
    pub const fn op_type(&self) -> VlcDiffutilOpType {
        match self.op {
            VlcDiffutilOp::Insert(_) => VlcDiffutilOpType::Insert,
            VlcDiffutilOp::Remove(_) => VlcDiffutilOpType::Remove,
            VlcDiffutilOp::Move(_) => VlcDiffutilOpType::Move,
            VlcDiffutilOp::Ignore => VlcDiffutilOpType::Ignore,
        }
    }

    /// Returns the insertion payload if this change is `Insert`.
    pub const fn as_insert(&self) -> Option<&VlcDiffutilInsert> {
        match &self.op {
            VlcDiffutilOp::Insert(v) => Some(v),
            _ => None,
        }
    }

    /// Returns the removal payload if this change is `Remove`.
    pub const fn as_remove(&self) -> Option<&VlcDiffutilRemove> {
        match &self.op {
            VlcDiffutilOp::Remove(v) => Some(v),
            _ => None,
        }
    }

    /// Returns the move payload if this change is `Move`.
    pub const fn as_move(&self) -> Option<&VlcDiffutilMove> {
        match &self.op {
            VlcDiffutilOp::Move(v) => Some(v),
            _ => None,
        }
    }
}

/// List of diff changes (`vlc_diffutil_changelist_t`).
pub type VlcDiffutilChangelist = Vec<VlcDiffutilChange>;

#[derive(Debug, Copy, Clone)]
struct DiffutilBox {
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
    size: i32,
    delta: i32,
}

struct DiffutilContext<'a, Old: ?Sized, New: ?Sized, C: VlcDiffutilCallback<Old, New>> {
    op: &'a C,
    data_old: &'a Old,
    data_new: &'a New,
    z: i32,
    forward: Vec<i32>,
    backward: Vec<i32>,
}

#[inline]
fn pos_mod(x: i32, n: i32) -> usize {
    x.rem_euclid(n) as usize
}

fn forwards<Old: ?Sized, New: ?Sized, C: VlcDiffutilCallback<Old, New>>(
    ctx: &mut DiffutilContext<'_, Old, New, C>,
    box_item: &DiffutilBox,
    d: i32,
    snake_out: &mut [DiffutilSnakepoint; 2],
) -> bool {
    let z = ctx.z;
    let boxdelta = box_item.delta;
    let mut k = d;
    while k >= -d {
        let c = k - boxdelta;

        let (px, mut x) = if k == -d
            || (k != d && ctx.forward[pos_mod(k - 1, z)] < ctx.forward[pos_mod(k + 1, z)])
        {
            let px = ctx.forward[pos_mod(k + 1, z)];
            (px, px)
        } else {
            let px = ctx.forward[pos_mod(k - 1, z)];
            (px, px + 1)
        };

        let mut y = box_item.top + (x - box_item.left) - k;
        let py = if d == 0 || x != px { y } else { y - 1 };

        while x < box_item.right
            && y < box_item.bottom
            && ctx
                .op
                .is_same(ctx.data_old, x as u32, ctx.data_new, y as u32)
        {
            x += 1;
            y += 1;
        }
        ctx.forward[pos_mod(k, z)] = x;

        if boxdelta % 2 != 0
            && (-(d - 1) <= c && c <= d - 1)
            && y >= ctx.backward[pos_mod(c, z)]
        {
            snake_out[0] = DiffutilSnakepoint { x: px, y: py };
            snake_out[1] = DiffutilSnakepoint { x, y };
            return true;
        }

        k -= 2;
    }

    false
}

fn backward<Old: ?Sized, New: ?Sized, C: VlcDiffutilCallback<Old, New>>(
    ctx: &mut DiffutilContext<'_, Old, New, C>,
    box_item: &DiffutilBox,
    d: i32,
    snake_out: &mut [DiffutilSnakepoint; 2],
) -> bool {
    let z = ctx.z;
    let boxdelta = box_item.delta;
    let mut c = d;
    while c >= -d {
        let k = c + boxdelta;

        let (py, mut y) = if c == -d
            || (c != d && ctx.backward[pos_mod(c - 1, z)] > ctx.backward[pos_mod(c + 1, z)])
        {
            let py = ctx.backward[pos_mod(c + 1, z)];
            (py, py)
        } else {
            let py = ctx.backward[pos_mod(c - 1, z)];
            (py, py - 1)
        };

        let mut x = box_item.left + (y - box_item.top) + k;
        let px = if d == 0 || y != py { x } else { x + 1 };

        while x > box_item.left
            && y > box_item.top
            && ctx
                .op
                .is_same(ctx.data_old, (x - 1) as u32, ctx.data_new, (y - 1) as u32)
        {
            x -= 1;
            y -= 1;
        }
        ctx.backward[pos_mod(c, z)] = y;

        if boxdelta % 2 == 0 && (-d <= k && k <= d) && x <= ctx.forward[pos_mod(k, z)] {
            snake_out[0] = DiffutilSnakepoint { x, y };
            snake_out[1] = DiffutilSnakepoint { x: px, y: py };
            return true;
        }

        c -= 2;
    }

    false
}

fn find_mid_point<Old: ?Sized, New: ?Sized, C: VlcDiffutilCallback<Old, New>>(
    ctx: &mut DiffutilContext<'_, Old, New, C>,
    box_item: &DiffutilBox,
) -> Option<[DiffutilSnakepoint; 2]> {
    if box_item.size == 0 {
        return None;
    }

    let boxmax = (box_item.size + 1) / 2;
    let z = ctx.z;
    ctx.forward[pos_mod(1, z)] = box_item.left;
    ctx.backward[pos_mod(1, z)] = box_item.bottom;

    let mut snake_out = [DiffutilSnakepoint::default(); 2];
    for i in 0..=boxmax {
        if forwards(ctx, box_item, i, &mut snake_out) {
            return Some(snake_out);
        }
        if backward(ctx, box_item, i, &mut snake_out) {
            return Some(snake_out);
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
    let mut snake = match head {
        Some(h) => h,
        None => vec![start],
    };
    match tail {
        Some(t) => snake.extend(t),
        None => snake.push(stop),
    }
    snake
}

fn diff_util_find_path<Old: ?Sized, New: ?Sized, C: VlcDiffutilCallback<Old, New>>(
    ctx: &mut DiffutilContext<'_, Old, New, C>,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
) -> Option<Vec<DiffutilSnakepoint>> {
    let box_width = right - left;
    let box_height = bottom - top;
    let box_item = DiffutilBox {
        left,
        right,
        top,
        bottom,
        size: box_width + box_height,
        delta: box_width - box_height,
    };

    let snake = find_mid_point(ctx, &box_item)?;
    let head = diff_util_find_path(ctx, box_item.left, box_item.top, snake[0].x, snake[0].y);
    let tail = diff_util_find_path(ctx, snake[1].x, snake[1].y, box_item.right, box_item.bottom);
    Some(merge_snake(snake[0], snake[1], head, tail))
}

/// Computes a Myers diff snake between `data_old` and `data_new`
/// (`vlc_diffutil_build_snake`).
pub fn vlc_diffutil_build_snake<Old: ?Sized, New: ?Sized, C: VlcDiffutilCallback<Old, New>>(
    diff_op: &C,
    data_old: &Old,
    data_new: &New,
) -> VlcResult<DiffutilSnake> {
    let old_size = i32::try_from(diff_op.old_size(data_old))
        .map_err(|_| VlcError::InvalidArg("old list size exceeds i32::MAX".into()))?;
    let new_size = i32::try_from(diff_op.new_size(data_new))
        .map_err(|_| VlcError::InvalidArg("new list size exceeds i32::MAX".into()))?;

    if old_size == 0 && new_size == 0 {
        return Ok(DiffutilSnake::new());
    }

    let z_i64 = 2_i64 * (old_size as i64 + new_size as i64) + 1;
    let z = i32::try_from(z_i64)
        .map_err(|_| VlcError::InvalidArg("combined list size overflows diff buffer".into()))?;

    let mut ctx = DiffutilContext {
        op: diff_op,
        data_old,
        data_new,
        z,
        forward: vec![0; z as usize],
        backward: vec![0; z as usize],
    };

    let points = diff_util_find_path(&mut ctx, 0, 0, old_size, new_size)
        .ok_or_else(|| VlcError::Generic("failed to compute diff snake".into()))?;

    Ok(DiffutilSnake { points })
}

/// No-op RAII helper mirroring `vlc_diffutil_free_snake`.
pub fn vlc_diffutil_free_snake(_snake: DiffutilSnake) {}

/// Walks a computed `snake` and invokes `snake_op` callbacks for each keep/insert/remove step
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
    let points = &snake.points;
    for i in 1..points.len() {
        let mut x1 = points[i - 1].x;
        let mut y1 = points[i - 1].y;
        let x2 = points[i].x;
        let y2 = points[i].y;

        while x1 < x2
            && y1 < y2
            && diff_op.is_same(data_old, x1 as u32, data_new, y1 as u32)
        {
            snake_op.equal(data_old, x1 as u32, data_new, y1 as u32);
            x1 += 1;
            y1 += 1;
        }

        let sign = (x2 - x1) - (y2 - y1);
        if sign < 0 {
            snake_op.insert(data_old, x1 as u32, data_new, y1 as u32);
            y1 += 1;
        } else if sign > 0 {
            snake_op.remove(data_old, x1 as u32, data_new, y1 as u32);
            x1 += 1;
        }

        while x1 < x2
            && y1 < y2
            && diff_op.is_same(data_old, x1 as u32, data_new, y1 as u32)
        {
            snake_op.equal(data_old, x1 as u32, data_new, y1 as u32);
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

        let change = VlcDiffutilChange {
            op: VlcDiffutilOp::Insert(VlcDiffutilInsert {
                x: pos_old,
                y: pos_new,
                index: self.head,
            }),
            count: 1,
        };
        self.head += 1;
        self.count_insert += 1;
        self.result.push(change);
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

        let change = VlcDiffutilChange {
            op: VlcDiffutilOp::Remove(VlcDiffutilRemove {
                x: pos_old,
                y: pos_new,
                index: self.head,
            }),
            count: 1,
        };
        self.count_remove += 1;
        self.result.push(change);
    }

    fn equal(&mut self, _list_old: &Old, _pos_old: u32, _list_new: &New, _pos_new: u32) {
        self.head += 1;
    }
}

fn vlc_diffutil_gather_move_changes<Old: ?Sized, New: ?Sized, C: VlcDiffutilCallback<Old, New>>(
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
            VlcDiffutilOp::Insert(_) => ctx.count_insert -= 1,
            VlcDiffutilOp::Remove(_) => ctx.count_remove -= 1,
            _ => {}
        }

        match ctx.result[i].op {
            VlcDiffutilOp::Insert(ins) if ctx.count_remove > 0 => {
                // Account for items in between that will be deleted.
                let mut delta: i32 = -1;
                for j in (i + 1)..len {
                    match ctx.result[j].op {
                        VlcDiffutilOp::Remove(rem) => {
                            if diff_op.is_same(data_old, rem.x, data_new, ins.y) {
                                let to_x = ins.index;
                                let from_x = rem.index as i32;
                                ctx.result[i].op = VlcDiffutilOp::Move(VlcDiffutilMove {
                                    from: (from_x + delta) as u32,
                                    to: to_x,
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
                        _ => {}
                    }
                }
            }
            VlcDiffutilOp::Remove(rem) if ctx.count_insert > 0 => {
                // Account for items in between that will be inserted/deleted.
                let mut delta: i32 = 1;
                for j in (i + 1)..len {
                    match ctx.result[j].op {
                        VlcDiffutilOp::Insert(ins) => {
                            if diff_op.is_same(data_old, rem.x, data_new, ins.y) {
                                let to_x = ins.index as i32;
                                let from_x = rem.index;
                                ctx.result[i].op = VlcDiffutilOp::Move(VlcDiffutilMove {
                                    from: from_x,
                                    to: (to_x + delta) as u32,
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
                        _ => {}
                    }
                }
            }
            _ => {}
        }

        // Test if we can aggregate this node with the previous non-ignored one.
        if (flags & VLC_DIFFUTIL_RESULT_AGGREGATE) != 0 {
            if ctx.result[i].op_type() == VlcDiffutilOpType::Ignore {
                continue;
            }

            if let Some(p_idx) = prev_idx {
                let prev = ctx.result[p_idx];
                let curr = ctx.result[i];
                if curr.op_type() == prev.op_type() {
                    let merge = match (prev.op, curr.op) {
                        (VlcDiffutilOp::Insert(p_ins), VlcDiffutilOp::Insert(c_ins)) => {
                            c_ins.index == p_ins.index + prev.count
                        }
                        (VlcDiffutilOp::Remove(p_rem), VlcDiffutilOp::Remove(c_rem)) => {
                            c_rem.index == p_rem.index
                        }
                        (VlcDiffutilOp::Move(p_mov), VlcDiffutilOp::Move(c_mov)) => {
                            // Move forward or move backward.
                            (c_mov.from == p_mov.from && c_mov.to == p_mov.to)
                                || (c_mov.from == p_mov.from + prev.count
                                    && c_mov.to == p_mov.to + prev.count)
                        }
                        _ => false,
                    };
                    if merge {
                        ctx.result[p_idx].count += 1;
                        ctx.result[i].op = VlcDiffutilOp::Ignore;
                    }
                }
            }

            if ctx.result[i].op_type() != VlcDiffutilOpType::Ignore {
                prev_idx = Some(i);
            }
        }
    }
}

/// Builds a list of change operations to transform `data_old` into `data_new`
/// (`vlc_diffutil_build_change_list`).
pub fn vlc_diffutil_build_change_list<Old: ?Sized, New: ?Sized, C: VlcDiffutilCallback<Old, New>>(
    snake: &DiffutilSnake,
    diff_op: &C,
    data_old: &Old,
    data_new: &New,
    flags: u32,
) -> VlcDiffutilChangelist {
    let mut ctx = BuildResultContext {
        result: Vec::new(),
        flags,
        head: 0,
        count_insert: 0,
        count_remove: 0,
    };

    vlc_diffutil_walk_snake(snake, &mut ctx, diff_op, data_old, data_new);

    if (flags & VLC_DIFFUTIL_RESULT_MOVE) != 0 {
        vlc_diffutil_gather_move_changes(&mut ctx, diff_op, data_old, data_new, flags);
    }

    ctx.result
}

/// No-op RAII helper mirroring `vlc_diffutil_free_change_list`.
pub fn vlc_diffutil_free_change_list(_changelist: VlcDiffutilChangelist) {}

/// Convenience helper: computes the change list between two `PartialEq` slices.
pub fn diff_slices<T: PartialEq>(
    data_old: &[T],
    data_new: &[T],
    flags: u32,
) -> VlcResult<VlcDiffutilChangelist> {
    let cb = SliceDiffutilCallback;
    let snake = vlc_diffutil_build_snake(&cb, data_old, data_new)?;
    Ok(vlc_diffutil_build_change_list(&snake, &cb, data_old, data_new, flags))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply_changes<T: Clone>(old: &[T], new: &[T], changes: &[VlcDiffutilChange]) -> Vec<T> {
        let mut model = old.to_vec();
        for ch in changes {
            match ch.op {
                VlcDiffutilOp::Insert(ins) => {
                    let y = ins.y as usize;
                    let idx = ins.index as usize;
                    let cnt = ch.count as usize;
                    model.splice(idx..idx, new[y..y + cnt].iter().cloned());
                }
                VlcDiffutilOp::Remove(rem) => {
                    let idx = rem.index as usize;
                    let cnt = ch.count as usize;
                    model.drain(idx..idx + cnt);
                }
                VlcDiffutilOp::Move(mov) => {
                    let from = mov.from as usize;
                    let to = mov.to as usize;
                    let cnt = ch.count as usize;
                    let moved: Vec<T> = model.drain(from..from + cnt).collect();
                    let insert_at = if to > from { to - cnt } else { to };
                    model.splice(insert_at..insert_at, moved);
                }
                VlcDiffutilOp::Ignore => {}
            }
        }
        model
    }

    #[test]
    fn empty_and_identical_sequences() {
        let empty: &[u8] = &[];
        let cl = diff_slices(empty, empty, VLC_DIFFUTIL_RESULT_AGGREGATE | VLC_DIFFUTIL_RESULT_MOVE)
            .expect("empty diff succeeds");
        assert!(cl.is_empty());

        let same = b"abcdef";
        let cl_same = diff_slices(same, same, VLC_DIFFUTIL_RESULT_AGGREGATE).expect("same diff");
        assert!(cl_same.is_empty());
    }

    #[test]
    fn insert_remove_aggregate_round_trip() {
        let old = b"aBcDefG";
        let new = b"acXYefGH";
        for flags in [0, VLC_DIFFUTIL_RESULT_AGGREGATE] {
            let cl = diff_slices(old, new, flags).expect("diff succeeds");
            let applied = apply_changes(old, new, &cl);
            assert_eq!(applied, new, "failed for flags={flags}");
        }

        // Verify aggregation collapses consecutive inserts and removes.
        let agg = diff_slices(b"abXXXXcd", b"abYYYYYYcd", VLC_DIFFUTIL_RESULT_AGGREGATE).unwrap();
        assert_eq!(agg.len(), 2);
        assert_eq!(agg[0].op_type(), VlcDiffutilOpType::Remove);
        assert_eq!(agg[0].count, 4);
        assert_eq!(agg[1].op_type(), VlcDiffutilOpType::Insert);
        assert_eq!(agg[1].count, 6);
    }

    #[test]
    fn move_detection_forward_and_backward() {
        // Move block forward: "aBCdefg" -> "adeBCfg"
        let old_fwd = b"aBCdefg";
        let new_fwd = b"adeBCfg";
        let cl_fwd = diff_slices(
            old_fwd,
            new_fwd,
            VLC_DIFFUTIL_RESULT_MOVE | VLC_DIFFUTIL_RESULT_AGGREGATE,
        )
        .unwrap();
        let active_fwd: Vec<_> = cl_fwd
            .iter()
            .filter(|c| c.op_type() != VlcDiffutilOpType::Ignore)
            .collect();
        assert_eq!(active_fwd.len(), 1);
        assert_eq!(
            active_fwd[0].op,
            VlcDiffutilOp::Move(VlcDiffutilMove {
                from: 1,
                to: 5,
                x: 1,
                y: 3,
            })
        );
        assert_eq!(active_fwd[0].count, 2);
        assert_eq!(apply_changes(old_fwd, new_fwd, &cl_fwd), new_fwd);

        // Move block backward: "adeBCfg" -> "aBCdefg"
        let cl_bwd = diff_slices(
            new_fwd,
            old_fwd,
            VLC_DIFFUTIL_RESULT_MOVE | VLC_DIFFUTIL_RESULT_AGGREGATE,
        )
        .unwrap();
        let active_bwd: Vec<_> = cl_bwd
            .iter()
            .filter(|c| c.op_type() != VlcDiffutilOpType::Ignore)
            .collect();
        assert_eq!(active_bwd.len(), 1);
        assert_eq!(active_bwd[0].op_type(), VlcDiffutilOpType::Move);
        assert_eq!(active_bwd[0].count, 2);
        assert_eq!(apply_changes(new_fwd, old_fwd, &cl_bwd), old_fwd);
    }

    #[test]
    fn mixed_edits_and_moves_round_trip() {
        let cases: &[(&[u8], &[u8])] = &[
            (b"abcd", b"bcda"),
            (b"123456", b"654321"),
            (b"", b"xyz"),
            (b"xyz", b""),
            (b"kitten", b"sitting"),
            (b"ABRACADABRA", b"CADABRAABRA"),
        ];
        for &(old, new) in cases {
            for flags in [
                0,
                VLC_DIFFUTIL_RESULT_AGGREGATE,
                VLC_DIFFUTIL_RESULT_MOVE,
                VLC_DIFFUTIL_RESULT_MOVE | VLC_DIFFUTIL_RESULT_AGGREGATE,
            ] {
                let cl = diff_slices(old, new, flags).unwrap();
                let result = apply_changes(old, new, &cl);
                assert_eq!(result, new, "old={old:?} new={new:?} flags={flags}");
            }
        }
    }
}
