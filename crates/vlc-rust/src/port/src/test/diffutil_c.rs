//! Pure-Rust port of `videolan/vlc` `src/test/diffutil.c` (with self-contained
//! `vlc_diffutil` Myers-diff / changelist primitives from `include/vlc_diffutil.h`
//! and `src/misc/diffutil.c`).
//!
//! Upstream provenance:
//! - `src/test/diffutil.c`: Copyright (C) 2022 VLC authors and VideoLAN, GPL-2.0-or-later.
//! - `include/vlc_diffutil.h` / `src/misc/diffutil.c`: Copyright (C) 2022 VLC authors and
//!   VideoLAN, LGPL-2.1-or-later.

#[allow(unused_imports)]
use crate::prelude::*;

/// Result flag: try to transform matching insert/remove pairs into move operations.
pub const VLC_DIFFUTIL_RESULT_MOVE: u32 = 0x1;

/// Result flag: aggregate similar consecutive operations into a single operation.
pub const VLC_DIFFUTIL_RESULT_AGGREGATE: u32 = 0x2;

/// Operation kind in a `vlc_diffutil` changelist (`enum vlc_diffutil_op_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcDiffutilOpType {
    Insert,
    Remove,
    Move,
    Ignore,
}

/// Insert operation payload (`struct vlc_diffutil_insert`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcDiffutilInsert {
    /// Data position in the old model.
    pub x: u32,
    /// Data position in the new model.
    pub y: u32,
    /// Insertion position in the updated model.
    pub index: u32,
}

/// Remove operation payload (`struct vlc_diffutil_remove`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcDiffutilRemove {
    /// Data position in the old model.
    pub x: u32,
    /// Data position in the new model.
    pub y: u32,
    /// Removal position in the updated model.
    pub index: u32,
}

/// Move operation payload (`struct vlc_diffutil_move`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcDiffutilMove {
    /// Move origin in the current model before the operation.
    pub from: u32,
    /// Move destination in the current model before the operation.
    pub to: u32,
    /// Data position in the old model.
    pub x: u32,
    /// Data position in the new model.
    pub y: u32,
}

/// Tagged operation union for `VlcDiffutilChange`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcDiffutilOp {
    Insert(VlcDiffutilInsert),
    Remove(VlcDiffutilRemove),
    Move(VlcDiffutilMove),
    Ignore,
}

/// Single change step in a diffutil changelist (`vlc_diffutil_change_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcDiffutilChange {
    pub op: VlcDiffutilOp,
    pub count: u32,
}

impl VlcDiffutilChange {
    /// Returns the operation type (`enum vlc_diffutil_op_type`).
    pub const fn op_type(&self) -> VlcDiffutilOpType {
        match self.op {
            VlcDiffutilOp::Insert(_) => VlcDiffutilOpType::Insert,
            VlcDiffutilOp::Remove(_) => VlcDiffutilOpType::Remove,
            VlcDiffutilOp::Move(_) => VlcDiffutilOpType::Move,
            VlcDiffutilOp::Ignore => VlcDiffutilOpType::Ignore,
        }
    }
}

/// Coordinate pair in a Myers diff snake (`diffutil_snakepoint_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DiffutilSnakepoint {
    pub x: i32,
    pub y: i32,
}

/// Opaque snake sequence returned by `vlc_diffutil_build_snake` (`diffutil_snake_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DiffutilSnake {
    pub points: Vec<DiffutilSnakepoint>,
}

/// Trait mirroring `vlc_diffutil_callback_t` for comparing two indexed sequences.
pub trait VlcDiffutilModel<O: ?Sized, N: ?Sized> {
    fn get_old_size(&self, list: &O) -> u32;
    fn get_new_size(&self, list: &N) -> u32;
    fn is_same(&self, list_old: &O, old_index: u32, list_new: &N, new_index: u32) -> bool;
}

/// Trait mirroring `vlc_diffutil_snake_callback_t` for walking a Myers diff snake.
pub trait VlcDiffutilSnakeVisitor<O: ?Sized, N: ?Sized> {
    fn insert(&mut self, list_old: &O, pos_old: u32, list_new: &N, pos_new: u32);
    fn remove(&mut self, list_old: &O, pos_old: u32, list_new: &N, pos_new: u32);
    fn equal(&mut self, list_old: &O, pos_old: u32, list_new: &N, pos_new: u32);
}

#[derive(Debug, Copy, Clone)]
struct DiffutilBox {
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
    size: i32,
    delta: i32,
}

struct DiffutilContext<'a, M, O: ?Sized, N: ?Sized> {
    op: &'a M,
    data_old: &'a O,
    data_new: &'a N,
    z: i32,
    forward: Vec<i32>,
    backward: Vec<i32>,
}

#[inline]
fn pos_mod(x: i32, n: i32) -> usize {
    x.rem_euclid(n) as usize
}

fn forwards<M, O, N>(
    ctx: &mut DiffutilContext<'_, M, O, N>,
    b: &DiffutilBox,
    d: i32,
    snake_out: &mut [DiffutilSnakepoint; 2],
) -> bool
where
    M: VlcDiffutilModel<O, N>,
    O: ?Sized,
    N: ?Sized,
{
    let z = ctx.z;
    let box_delta = b.delta;
    let mut k = d;
    while k >= -d {
        let c = k - box_delta;
        let (px, mut x) = if k == -d
            || (k != d && ctx.forward[pos_mod(k - 1, z)] < ctx.forward[pos_mod(k + 1, z)])
        {
            let px = ctx.forward[pos_mod(k + 1, z)];
            (px, px)
        } else {
            let px = ctx.forward[pos_mod(k - 1, z)];
            (px, px + 1)
        };

        let mut y = b.top + (x - b.left) - k;
        let py = if d == 0 || x != px { y } else { y - 1 };

        while x >= 0
            && y >= 0
            && x < b.right
            && y < b.bottom
            && ctx.op.is_same(ctx.data_old, x as u32, ctx.data_new, y as u32)
        {
            x += 1;
            y += 1;
        }
        ctx.forward[pos_mod(k, z)] = x;

        if box_delta % 2 != 0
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

fn backward<M, O, N>(
    ctx: &mut DiffutilContext<'_, M, O, N>,
    b: &DiffutilBox,
    d: i32,
    snake_out: &mut [DiffutilSnakepoint; 2],
) -> bool
where
    M: VlcDiffutilModel<O, N>,
    O: ?Sized,
    N: ?Sized,
{
    let z = ctx.z;
    let box_delta = b.delta;
    let mut c = d;
    while c >= -d {
        let k = c + box_delta;
        let (py, mut y) = if c == -d
            || (c != d && ctx.backward[pos_mod(c - 1, z)] > ctx.backward[pos_mod(c + 1, z)])
        {
            let py = ctx.backward[pos_mod(c + 1, z)];
            (py, py)
        } else {
            let py = ctx.backward[pos_mod(c - 1, z)];
            (py, py - 1)
        };

        let mut x = b.left + (y - b.top) + k;
        let px = if d == 0 || y != py { x } else { x + 1 };

        while x > b.left
            && y > b.top
            && x >= 1
            && y >= 1
            && ctx
                .op
                .is_same(ctx.data_old, (x - 1) as u32, ctx.data_new, (y - 1) as u32)
        {
            x -= 1;
            y -= 1;
        }

        ctx.backward[pos_mod(c, z)] = y;

        if box_delta % 2 == 0 && (-d <= k && k <= d) && x <= ctx.forward[pos_mod(k, z)] {
            snake_out[0] = DiffutilSnakepoint { x, y };
            snake_out[1] = DiffutilSnakepoint { x: px, y: py };
            return true;
        }

        c -= 2;
    }

    false
}

fn find_mid_point<M, O, N>(
    ctx: &mut DiffutilContext<'_, M, O, N>,
    b: &DiffutilBox,
    snake_out: &mut [DiffutilSnakepoint; 2],
) -> bool
where
    M: VlcDiffutilModel<O, N>,
    O: ?Sized,
    N: ?Sized,
{
    if b.size == 0 {
        return false;
    }

    let box_max = (b.size + 1) / 2;
    ctx.forward[1] = b.left;
    ctx.backward[1] = b.bottom;

    for i in 0..=box_max {
        if forwards(ctx, b, i, snake_out) {
            return true;
        }
        if backward(ctx, b, i, snake_out) {
            return true;
        }
    }

    false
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

fn diffutil_find_path<M, O, N>(
    ctx: &mut DiffutilContext<'_, M, O, N>,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
) -> Option<Vec<DiffutilSnakepoint>>
where
    M: VlcDiffutilModel<O, N>,
    O: ?Sized,
    N: ?Sized,
{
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

    let mut snake = [DiffutilSnakepoint { x: 0, y: 0 }; 2];
    if !find_mid_point(ctx, &b, &mut snake) {
        return None;
    }

    let head = diffutil_find_path(ctx, b.left, b.top, snake[0].x, snake[0].y);
    let tail = diffutil_find_path(ctx, snake[1].x, snake[1].y, b.right, b.bottom);
    Some(merge_snake(snake[0], snake[1], head, tail))
}

/// Computes a Myers diff snake model between `data_old` and `data_new`
/// (`vlc_diffutil_build_snake`).
pub fn vlc_diffutil_build_snake<M, O, N>(
    diff_op: &M,
    data_old: &O,
    data_new: &N,
) -> VlcResult<DiffutilSnake>
where
    M: VlcDiffutilModel<O, N>,
    O: ?Sized,
    N: ?Sized,
{
    let old_size = i32::try_from(diff_op.get_old_size(data_old))
        .map_err(|_| VlcError::InvalidArg("old size overflows i32".into()))?;
    let new_size = i32::try_from(diff_op.get_new_size(data_new))
        .map_err(|_| VlcError::InvalidArg("new size overflows i32".into()))?;

    if old_size == 0 && new_size == 0 {
        return Ok(DiffutilSnake { points: Vec::new() });
    }

    let z = 2 * (old_size + new_size) + 1;
    let mut ctx = DiffutilContext {
        op: diff_op,
        data_old,
        data_new,
        z,
        forward: vec![0; z as usize],
        backward: vec![0; z as usize],
    };

    let points = diffutil_find_path(&mut ctx, 0, 0, old_size, new_size).unwrap_or_default();
    Ok(DiffutilSnake { points })
}

/// Iterates over a diff snake and invokes `snake_op` on each keep/insert/remove step
/// (`vlc_diffutil_walk_snake`).
pub fn vlc_diffutil_walk_snake<M, V, O, N>(
    snake: &DiffutilSnake,
    snake_op: &mut V,
    diff_op: &M,
    data_old: &O,
    data_new: &N,
) -> bool
where
    M: VlcDiffutilModel<O, N>,
    V: VlcDiffutilSnakeVisitor<O, N>,
    O: ?Sized,
    N: ?Sized,
{
    for pair in snake.points.windows(2) {
        let mut x1 = pair[0].x;
        let mut y1 = pair[0].y;
        let x2 = pair[1].x;
        let y2 = pair[1].y;

        while x1 < x2
            && y1 < y2
            && x1 >= 0
            && y1 >= 0
            && diff_op.is_same(data_old, x1 as u32, data_new, y1 as u32)
        {
            snake_op.equal(data_old, x1 as u32, data_new, y1 as u32);
            x1 += 1;
            y1 += 1;
        }

        let sign = (x2 - x1) - (y2 - y1);
        if sign < 0 {
            if x1 >= 0 && y1 >= 0 {
                snake_op.insert(data_old, x1 as u32, data_new, y1 as u32);
            }
            y1 += 1;
        } else if sign > 0 {
            if x1 >= 0 && y1 >= 0 {
                snake_op.remove(data_old, x1 as u32, data_new, y1 as u32);
            }
            x1 += 1;
        }

        while x1 < x2
            && y1 < y2
            && x1 >= 0
            && y1 >= 0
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
    result: Vec<VlcDiffutilChange>,
    flags: u32,
    head: u32,
    count_insert: u32,
    count_remove: u32,
}

impl<O: ?Sized, N: ?Sized> VlcDiffutilSnakeVisitor<O, N> for BuildResultContext {
    fn insert(&mut self, _list_old: &O, old_pos: u32, _list_new: &N, new_pos: u32) {
        if (self.flags & VLC_DIFFUTIL_RESULT_AGGREGATE) != 0
            && (self.flags & VLC_DIFFUTIL_RESULT_MOVE) == 0
        {
            if let Some(prev) = self.result.last_mut() {
                if let VlcDiffutilOp::Insert(ins) = prev.op {
                    if ins.y + prev.count == new_pos {
                        self.head += 1;
                        prev.count += 1;
                        return;
                    }
                }
            }
        }

        let op = VlcDiffutilChange {
            op: VlcDiffutilOp::Insert(VlcDiffutilInsert {
                x: old_pos,
                y: new_pos,
                index: self.head,
            }),
            count: 1,
        };
        self.head += 1;
        self.count_insert += 1;
        self.result.push(op);
    }

    fn remove(&mut self, _list_old: &O, pos_old: u32, _list_new: &N, pos_new: u32) {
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

    fn equal(&mut self, _list_old: &O, _pos_old: u32, _list_new: &N, _pos_new: u32) {
        self.head += 1;
    }
}

fn gather_move_changes<M, O, N>(
    ctx: &mut BuildResultContext,
    diff_op: &M,
    data_old: &O,
    data_new: &N,
    flags: u32,
) where
    M: VlcDiffutilModel<O, N>,
    O: ?Sized,
    N: ?Sized,
{
    let mut prev_idx: Option<usize> = None;
    let len = ctx.result.len();

    for i in 0..len {
        match ctx.result[i].op {
            VlcDiffutilOp::Insert(_) => ctx.count_insert -= 1,
            VlcDiffutilOp::Remove(_) => ctx.count_remove -= 1,
            VlcDiffutilOp::Move(_) | VlcDiffutilOp::Ignore => {}
        }

        match ctx.result[i].op {
            VlcDiffutilOp::Insert(ins) if ctx.count_remove > 0 => {
                let mut delta: i32 = -1;
                for j in (i + 1)..len {
                    match ctx.result[j].op {
                        VlcDiffutilOp::Remove(rem) => {
                            if diff_op.is_same(data_old, rem.x, data_new, ins.y) {
                                let to_x = ins.index as i32;
                                let from_x = rem.index as i32;
                                ctx.result[i].op = VlcDiffutilOp::Move(VlcDiffutilMove {
                                    from: (from_x + delta) as u32,
                                    to: to_x as u32,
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
            VlcDiffutilOp::Remove(rem) if ctx.count_insert > 0 => {
                let mut delta: i32 = 1;
                for j in (i + 1)..len {
                    match ctx.result[j].op {
                        VlcDiffutilOp::Insert(ins) => {
                            if diff_op.is_same(data_old, rem.x, data_new, ins.y) {
                                let to_x = ins.index as i32;
                                let from_x = rem.index as i32;
                                ctx.result[i].op = VlcDiffutilOp::Move(VlcDiffutilMove {
                                    from: from_x as u32,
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
                        VlcDiffutilOp::Move(_) | VlcDiffutilOp::Ignore => {}
                    }
                }
            }
            _ => {}
        }

        if (flags & VLC_DIFFUTIL_RESULT_AGGREGATE) != 0 {
            if matches!(ctx.result[i].op, VlcDiffutilOp::Ignore) {
                continue;
            }
            if let Some(pi) = prev_idx {
                let prev_op = ctx.result[pi].op;
                let prev_count = ctx.result[pi].count;
                let cur_op = ctx.result[i].op;

                let merged = match (prev_op, cur_op) {
                    (VlcDiffutilOp::Insert(p), VlcDiffutilOp::Insert(c))
                        if c.index == p.index + prev_count =>
                    {
                        true
                    }
                    (VlcDiffutilOp::Remove(p), VlcDiffutilOp::Remove(c))
                        if c.index == p.index =>
                    {
                        true
                    }
                    (VlcDiffutilOp::Move(p), VlcDiffutilOp::Move(c)) => {
                        (c.from == p.from && c.to == p.to)
                            || (c.from == p.from + prev_count && c.to == p.to + prev_count)
                    }
                    _ => false,
                };

                if merged {
                    ctx.result[pi].count += 1;
                    ctx.result[i].op = VlcDiffutilOp::Ignore;
                }
            }

            if !matches!(ctx.result[i].op, VlcDiffutilOp::Ignore) {
                prev_idx = Some(i);
            }
        }
    }
}

/// Builds a list of edit operations transforming `data_old` into `data_new`
/// (`vlc_diffutil_build_change_list`).
pub fn vlc_diffutil_build_change_list<M, O, N>(
    snake: &DiffutilSnake,
    diff_op: &M,
    data_old: &O,
    data_new: &N,
    flags: u32,
) -> Vec<VlcDiffutilChange>
where
    M: VlcDiffutilModel<O, N>,
    O: ?Sized,
    N: ?Sized,
{
    let mut ctx = BuildResultContext {
        result: Vec::new(),
        flags,
        head: 0,
        count_insert: 0,
        count_remove: 0,
    };

    vlc_diffutil_walk_snake(snake, &mut ctx, diff_op, data_old, data_new);

    if (flags & VLC_DIFFUTIL_RESULT_MOVE) != 0 {
        gather_move_changes(&mut ctx, diff_op, data_old, data_new, flags);
    }

    ctx.result
}

// ============================================================================
// Port of src/test/diffutil.c
// ============================================================================

/// Returns byte length of a string slice (`getSize` in `src/test/diffutil.c`).
pub fn get_size(s: &str) -> u32 {
    s.len() as u32
}

/// Compares two byte positions in two strings (`isSame` in `src/test/diffutil.c`).
pub fn is_same(str_a: &str, pos_a: u32, str_b: &str, pos_b: u32) -> bool {
    str_a.as_bytes()[pos_a as usize] == str_b.as_bytes()[pos_b as usize]
}

/// String model implementing `VlcDiffutilModel<str, str>`.
#[derive(Debug, Copy, Clone, Default)]
pub struct StrDiffModel;

impl VlcDiffutilModel<str, str> for StrDiffModel {
    fn get_old_size(&self, list: &str) -> u32 {
        get_size(list)
    }

    fn get_new_size(&self, list: &str) -> u32 {
        get_size(list)
    }

    fn is_same(&self, list_old: &str, old_index: u32, list_new: &str, new_index: u32) -> bool {
        is_same(list_old, old_index, list_new, new_index)
    }
}

/// Appends `+<char>` into `out` (`buildSnakeResultInsert` in `src/test/diffutil.c`).
pub fn build_snake_result_insert(out: &mut String, _list_old: &str, _pos_old: u32, list_new: &str, pos_new: u32) {
    out.push('+');
    out.push(list_new.as_bytes()[pos_new as usize] as char);
}

/// Appends `-<char>` into `out` (`buildSnakeResultRemove` in `src/test/diffutil.c`).
pub fn build_snake_result_remove(out: &mut String, list_old: &str, pos_old: u32, _list_new: &str, _pos_new: u32) {
    out.push('-');
    out.push(list_old.as_bytes()[pos_old as usize] as char);
}

/// Appends `=<char>` into `out` (`buildSnakeResultEqual` in `src/test/diffutil.c`).
pub fn build_snake_result_equal(out: &mut String, list_old: &str, pos_old: u32, _list_new: &str, _pos_new: u32) {
    out.push('=');
    out.push(list_old.as_bytes()[pos_old as usize] as char);
}

#[derive(Debug, Default)]
struct SnakeOutputVisitor {
    output: String,
}

impl VlcDiffutilSnakeVisitor<str, str> for SnakeOutputVisitor {
    fn insert(&mut self, list_old: &str, pos_old: u32, list_new: &str, pos_new: u32) {
        build_snake_result_insert(&mut self.output, list_old, pos_old, list_new, pos_new);
    }

    fn remove(&mut self, list_old: &str, pos_old: u32, list_new: &str, pos_new: u32) {
        build_snake_result_remove(&mut self.output, list_old, pos_old, list_new, pos_new);
    }

    fn equal(&mut self, list_old: &str, pos_old: u32, list_new: &str, pos_new: u32) {
        build_snake_result_equal(&mut self.output, list_old, pos_old, list_new, pos_new);
    }
}

/// Builds and walks a diff snake between `old_input` and `new_input` and asserts
/// the serialized output matches `mod_list` (`check_snake` in `src/test/diffutil.c`).
pub fn check_snake(old_input: &str, new_input: &str, mod_list: &str) {
    let diff_op = StrDiffModel;
    let snake = vlc_diffutil_build_snake(&diff_op, old_input, new_input)
        .expect("vlc_diffutil_build_snake should succeed");
    let mut visitor = SnakeOutputVisitor::default();
    let ok = vlc_diffutil_walk_snake(&snake, &mut visitor, &diff_op, old_input, new_input);
    assert!(ok);
    assert_eq!(visitor.output, mod_list);
}

/// Expected changelist entry (`changelist_check_t` in `src/test/diffutil.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChangelistCheck<'a> {
    pub op: char,
    pub pos: u32,
    pub data: &'a str,
}

impl<'a> ChangelistCheck<'a> {
    pub const fn new(op: char, pos: u32, data: &'a str) -> Self {
        Self { op, pos, data }
    }
}

/// Packs `(from, to)` 16-bit positions into `pos` (`CHECK_MOVE_PACK`).
pub const fn check_move_pack(from: u32, to: u32) -> u32 {
    ((to & 0xFFFF) << 16) + (from & 0xFFFF)
}

/// Unpacks the `from` position (`CHECK_MOVE_UNPACK_FROM`).
pub const fn check_move_unpack_from(num: u32) -> u16 {
    (num & 0xFFFF) as u16
}

/// Unpacks the `to` position (`CHECK_MOVE_UNPACK_TO`).
pub const fn check_move_unpack_to(num: u32) -> u16 {
    ((num >> 16) & 0xFFFF) as u16
}

/// Builds a changelist with `flags`, verifies every entry against `expected_result`,
/// applies each change to a working buffer, and asserts the rebuilt string equals `new_input`
/// (`check_changelist` in `src/test/diffutil.c`).
pub fn check_changelist(
    old_input: &str,
    new_input: &str,
    flags: u32,
    expected_result: &[ChangelistCheck<'_>],
) {
    let diff_op = StrDiffModel;
    let old_bytes = old_input.as_bytes();
    let new_bytes = new_input.as_bytes();
    let mut strvec: Vec<u8> = old_bytes.to_vec();

    let snake = vlc_diffutil_build_snake(&diff_op, old_input, new_input)
        .expect("vlc_diffutil_build_snake should succeed");
    let changelist = vlc_diffutil_build_change_list(&snake, &diff_op, old_input, new_input, flags);

    let mut change_pos = 0usize;
    for op in &changelist {
        match op.op {
            VlcDiffutilOp::Insert(ins) => {
                assert!(change_pos < expected_result.len());
                assert_eq!(expected_result[change_pos].op, '+');
                assert_eq!(expected_result[change_pos].pos, ins.index);
                assert_eq!(expected_result[change_pos].data.len() as u32, op.count);
                let slice = &new_bytes[ins.y as usize..ins.y as usize + op.count as usize];
                assert_eq!(expected_result[change_pos].data.as_bytes(), slice);
                let idx = ins.index as usize;
                strvec.splice(idx..idx, slice.iter().copied());
                change_pos += 1;
            }
            VlcDiffutilOp::Remove(rem) => {
                assert!(change_pos < expected_result.len());
                assert_eq!(expected_result[change_pos].op, '-');
                assert_eq!(expected_result[change_pos].pos, rem.index);
                assert_eq!(expected_result[change_pos].data.len() as u32, op.count);
                let slice = &old_bytes[rem.x as usize..rem.x as usize + op.count as usize];
                assert_eq!(expected_result[change_pos].data.as_bytes(), slice);
                let idx = rem.index as usize;
                strvec.drain(idx..idx + op.count as usize);
                change_pos += 1;
            }
            VlcDiffutilOp::Move(mv) => {
                assert!(change_pos < expected_result.len());
                let from_pos = check_move_unpack_from(expected_result[change_pos].pos);
                let to_pos = check_move_unpack_to(expected_result[change_pos].pos);
                assert_eq!(expected_result[change_pos].op, 'm');
                assert_eq!(u32::from(from_pos), mv.from);
                assert_eq!(u32::from(to_pos), mv.to);
                assert_eq!(expected_result[change_pos].data.len() as u32, op.count);
                let slice = &old_bytes[mv.x as usize..mv.x as usize + op.count as usize];
                assert_eq!(expected_result[change_pos].data.as_bytes(), slice);

                let from = mv.from as usize;
                let to = mv.to as usize;
                let count = op.count as usize;
                let moved: Vec<u8> = strvec.drain(from..from + count).collect();
                let target = if from < to { to - count } else { to };
                strvec.splice(target..target, moved);
                change_pos += 1;
            }
            VlcDiffutilOp::Ignore => {}
        }
    }

    assert_eq!(change_pos, expected_result.len());
    assert_eq!(strvec.as_slice(), new_bytes);
}

#[inline]
fn check_simple(from: &str, to: &str, expected: &[ChangelistCheck<'_>]) {
    check_changelist(from, to, 0, expected);
}

#[inline]
fn check_aggreg(from: &str, to: &str, expected: &[ChangelistCheck<'_>]) {
    check_changelist(from, to, VLC_DIFFUTIL_RESULT_AGGREGATE, expected);
}

#[inline]
fn check_move(from: &str, to: &str, expected: &[ChangelistCheck<'_>]) {
    check_changelist(from, to, VLC_DIFFUTIL_RESULT_MOVE, expected);
}

#[inline]
fn check_move_ag(from: &str, to: &str, expected: &[ChangelistCheck<'_>]) {
    check_changelist(
        from,
        to,
        VLC_DIFFUTIL_RESULT_MOVE | VLC_DIFFUTIL_RESULT_AGGREGATE,
        expected,
    );
}

/// Runs the snake test cases from `main()` in `src/test/diffutil.c`.
pub fn run_snake_suite() {
    check_snake("", "", "");
    check_snake("unchanged", "unchanged", "=u=n=c=h=a=n=g=e=d");
    check_snake("", "add only", "+a+d+d+ +o+n+l+y");
    check_snake("delete only", "", "-d-e-l-e-t-e- -o-n-l-y");

    check_snake("DDDD", "AAA", "-D-D-D-D+A+A+A");
    check_snake("____", "__AA__", "=_=_+A+A=_=_");
    check_snake("__DD__", "____", "=_=_-D-D=_=_");
    check_snake("__DD__", "__A__", "=_=_-D-D+A=_=_");
    check_snake("__DD____", "____A__", "=_=_-D-D=_=_+A=_=_");
    check_snake("____DD__", "__A____", "=_=_+A=_=_-D-D=_=_");
    check_snake("_MD___D_", "__A_A_M_", "=_-M-D=_+A=_+A=_-D+M=_");
}

/// Runs the simple and aggregated changelist test cases from `main()` in `src/test/diffutil.c`.
pub fn run_simple_and_aggregate_suite() {
    use ChangelistCheck as C;

    // check sequences without moves nor aggregation
    check_simple("", "", &[]);
    check_simple("unchanged", "unchanged", &[]);
    check_simple(
        "",
        "add only",
        &[
            C::new('+', 0, "a"),
            C::new('+', 1, "d"),
            C::new('+', 2, "d"),
            C::new('+', 3, " "),
            C::new('+', 4, "o"),
            C::new('+', 5, "n"),
            C::new('+', 6, "l"),
            C::new('+', 7, "y"),
        ],
    );
    check_simple(
        "delete only",
        "",
        &[
            C::new('-', 0, "d"),
            C::new('-', 0, "e"),
            C::new('-', 0, "l"),
            C::new('-', 0, "e"),
            C::new('-', 0, "t"),
            C::new('-', 0, "e"),
            C::new('-', 0, " "),
            C::new('-', 0, "o"),
            C::new('-', 0, "n"),
            C::new('-', 0, "l"),
            C::new('-', 0, "y"),
        ],
    );

    check_simple("____", "__AA__", &[C::new('+', 2, "A"), C::new('+', 3, "A")]);
    check_simple("____", "__A_A_", &[C::new('+', 2, "A"), C::new('+', 4, "A")]);
    check_simple("__", "A__A", &[C::new('+', 0, "A"), C::new('+', 3, "A")]);
    check_simple(
        "____",
        "AA____AA",
        &[
            C::new('+', 0, "A"),
            C::new('+', 1, "A"),
            C::new('+', 6, "A"),
            C::new('+', 7, "A"),
        ],
    );
    check_simple("__DD__", "____", &[C::new('-', 2, "D"), C::new('-', 2, "D")]);
    check_simple("__D_D_", "____", &[C::new('-', 2, "D"), C::new('-', 3, "D")]);
    check_simple("D__D", "__", &[C::new('-', 0, "D"), C::new('-', 2, "D")]);
    check_simple(
        "__DD__",
        "__A__",
        &[C::new('-', 2, "D"), C::new('-', 2, "D"), C::new('+', 2, "A")],
    );
    check_simple(
        "__DD____",
        "____A__",
        &[C::new('-', 2, "D"), C::new('-', 2, "D"), C::new('+', 4, "A")],
    );
    check_simple(
        "____DD__",
        "__A____",
        &[C::new('+', 2, "A"), C::new('-', 5, "D"), C::new('-', 5, "D")],
    );

    // check insert&delete only with aggregation
    check_aggreg("", "", &[]);
    check_aggreg("unchanged", "unchanged", &[]);
    check_aggreg("", "add only", &[C::new('+', 0, "add only")]);
    check_aggreg("delete only", "", &[C::new('-', 0, "delete only")]);

    check_aggreg("DDDD", "AAA", &[C::new('-', 0, "DDDD"), C::new('+', 0, "AAA")]);
    check_aggreg("____", "__AA__", &[C::new('+', 2, "AA")]);
    check_aggreg("____", "__A_A_", &[C::new('+', 2, "A"), C::new('+', 4, "A")]);
    check_aggreg("____", "AA____AA", &[C::new('+', 0, "AA"), C::new('+', 6, "AA")]);
    check_aggreg(
        "____",
        "AA__AA__AA",
        &[C::new('+', 0, "AA"), C::new('+', 4, "AA"), C::new('+', 8, "AA")],
    );
    check_aggreg("__DD__", "____", &[C::new('-', 2, "DD")]);
    check_aggreg("__D_D_", "____", &[C::new('-', 2, "D"), C::new('-', 3, "D")]);
    check_aggreg("DD____DD", "____", &[C::new('-', 0, "DD"), C::new('-', 4, "DD")]);
    check_aggreg(
        "DD__DD__DD",
        "____",
        &[C::new('-', 0, "DD"), C::new('-', 2, "DD"), C::new('-', 4, "DD")],
    );
    check_aggreg("__DD__", "__A__", &[C::new('-', 2, "DD"), C::new('+', 2, "A")]);
    check_aggreg("__DD____", "____A__", &[C::new('-', 2, "DD"), C::new('+', 4, "A")]);
    check_aggreg("____DD__", "__A____", &[C::new('+', 2, "A"), C::new('-', 5, "DD")]);
    check_aggreg(
        "__DD__",
        "AA____AA",
        &[C::new('+', 0, "AA"), C::new('-', 4, "DD"), C::new('+', 6, "AA")],
    );
    check_aggreg(
        "DD____DD",
        "__AA__",
        &[C::new('-', 0, "DD"), C::new('+', 2, "AA"), C::new('-', 6, "DD")],
    );
}

/// Runs the move & swap changelist test cases from `main()` in `src/test/diffutil.c`.
pub fn run_move_suite() {
    use ChangelistCheck as C;

    // move forward
    check_move("_M____", "____M_", &[C::new('m', check_move_pack(1, 5), "M")]);
    check_move(
        "_DM____",
        "____M_",
        &[C::new('-', 1, "D"), C::new('m', check_move_pack(1, 5), "M")],
    );
    check_move(
        "_MD____",
        "____M_",
        &[C::new('m', check_move_pack(1, 6), "M"), C::new('-', 1, "D")],
    );
    check_move(
        "_mM____",
        "____mM_",
        &[
            C::new('m', check_move_pack(1, 6), "m"),
            C::new('m', check_move_pack(1, 6), "M"),
        ],
    );
    check_move(
        "_M__D_D__",
        "_____M_",
        &[
            C::new('m', check_move_pack(1, 8), "M"),
            C::new('-', 3, "D"),
            C::new('-', 4, "D"),
        ],
    );
    check_move(
        "_M__DD___",
        "_____M_",
        &[
            C::new('m', check_move_pack(1, 8), "M"),
            C::new('-', 3, "D"),
            C::new('-', 3, "D"),
        ],
    );
    check_move(
        "_M____",
        "__A_A_M_",
        &[
            C::new('m', check_move_pack(1, 5), "M"),
            C::new('+', 2, "A"),
            C::new('+', 4, "A"),
        ],
    );
    check_move(
        "_MD___D_",
        "__A_A_M_",
        &[
            C::new('m', check_move_pack(1, 7), "M"),
            C::new('-', 1, "D"),
            C::new('+', 2, "A"),
            C::new('+', 4, "A"),
            C::new('-', 6, "D"),
        ],
    );

    // move backward
    check_move("____M_", "_M____", &[C::new('m', check_move_pack(4, 1), "M")]);
    check_move(
        "____DM_",
        "_M____",
        &[C::new('m', check_move_pack(5, 1), "M"), C::new('-', 5, "D")],
    );
    check_move(
        "____MD_",
        "_M____",
        &[C::new('m', check_move_pack(4, 1), "M"), C::new('-', 5, "D")],
    );
    check_move(
        "____mM_",
        "_mM____",
        &[
            C::new('m', check_move_pack(4, 1), "m"),
            C::new('m', check_move_pack(5, 2), "M"),
        ],
    );
    check_move(
        "___D_M_",
        "_M_A___",
        &[
            C::new('m', check_move_pack(5, 1), "M"),
            C::new('+', 3, "A"),
            C::new('-', 5, "D"),
        ],
    );

    // swap
    check_move(
        "_M___m_",
        "_m___M_",
        &[
            C::new('m', check_move_pack(1, 6), "M"),
            C::new('m', check_move_pack(4, 1), "m"),
        ],
    );
    check_move(
        "_M_n__m_N_",
        "_m_N__M_n_",
        &[
            C::new('m', check_move_pack(1, 7), "M"),
            C::new('m', check_move_pack(5, 1), "m"),
            C::new('m', check_move_pack(3, 9), "n"),
            C::new('m', check_move_pack(7, 3), "N"),
        ],
    );
}

/// Runs the move + aggregate changelist test cases from `main()` in `src/test/diffutil.c`.
pub fn run_move_aggregate_suite() {
    use ChangelistCheck as C;

    check_move_ag("", "", &[]);
    check_move_ag("unchanged", "unchanged", &[]);
    check_move_ag("", "add only", &[C::new('+', 0, "add only")]);
    check_move_ag("delete only", "", &[C::new('-', 0, "delete only")]);

    // Move with aggregate
    check_move_ag("DDDD", "AAA", &[C::new('-', 0, "DDDD"), C::new('+', 0, "AAA")]);
    check_move_ag("____", "__AA__", &[C::new('+', 2, "AA")]);
    check_move_ag("____", "__A_A_", &[C::new('+', 2, "A"), C::new('+', 4, "A")]);
    check_move_ag("__DD__", "____", &[C::new('-', 2, "DD")]);
    check_move_ag("__D_D_", "____", &[C::new('-', 2, "D"), C::new('-', 3, "D")]);
    check_move_ag("__DD__", "__A__", &[C::new('-', 2, "DD"), C::new('+', 2, "A")]);
    check_move_ag("__DD____", "____A__", &[C::new('-', 2, "DD"), C::new('+', 4, "A")]);
    check_move_ag("____DD__", "__A____", &[C::new('+', 2, "A"), C::new('-', 5, "DD")]);
    check_move_ag("____", "AA____AA", &[C::new('+', 0, "AA"), C::new('+', 6, "AA")]);
    check_move_ag(
        "____",
        "AA__AA__AA",
        &[C::new('+', 0, "AA"), C::new('+', 4, "AA"), C::new('+', 8, "AA")],
    );
    check_move_ag("DD____DD", "____", &[C::new('-', 0, "DD"), C::new('-', 4, "DD")]);
    check_move_ag(
        "DD__DD__DD",
        "____",
        &[C::new('-', 0, "DD"), C::new('-', 2, "DD"), C::new('-', 4, "DD")],
    );
    check_move_ag(
        "__DD__",
        "AA____AA",
        &[C::new('+', 0, "AA"), C::new('-', 4, "DD"), C::new('+', 6, "AA")],
    );
    check_move_ag(
        "DD____DD",
        "__AA__",
        &[C::new('-', 0, "DD"), C::new('+', 2, "AA"), C::new('-', 6, "DD")],
    );

    check_move_ag(
        "_123______",
        "______123_",
        &[C::new('m', check_move_pack(1, 9), "123")],
    );
    check_move_ag(
        "______123_",
        "_123______",
        &[C::new('m', check_move_pack(6, 1), "123")],
    );
    check_move_ag(
        "_123_____456_",
        "_456_____123_",
        &[
            C::new('m', check_move_pack(1, 12), "123"),
            C::new('m', check_move_pack(6, 1), "456"),
        ],
    );

    check_move_ag(
        "_123__DD____",
        "_____AA_123_",
        &[
            C::new('m', check_move_pack(1, 11), "123"),
            C::new('-', 3, "DD"),
            C::new('+', 5, "AA"),
        ],
    );
    check_move_ag(
        "___DD___123_",
        "_123____AA__",
        &[
            C::new('m', check_move_pack(8, 1), "123"),
            C::new('-', 6, "DD"),
            C::new('+', 8, "AA"),
        ],
    );

    check_move_ag(
        "_123___",
        "___312_",
        &[
            C::new('m', check_move_pack(1, 6), "12"),
            C::new('m', check_move_pack(1, 4), "3"),
        ],
    );
    check_move_ag(
        "______123_",
        "_312______",
        &[
            C::new('m', check_move_pack(8, 1), "3"),
            C::new('m', check_move_pack(7, 2), "12"),
        ],
    );
}

/// Entry point mirroring `main(void)` in `src/test/diffutil.c`.
pub fn diffutil_test_main() -> i32 {
    run_snake_suite();
    run_simple_and_aggregate_suite();
    run_move_suite();
    run_move_aggregate_suite();
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_snake_sequences() {
        run_snake_suite();
    }

    #[test]
    fn test_changelist_simple_and_aggregated() {
        run_simple_and_aggregate_suite();
    }

    #[test]
    fn test_changelist_moves_and_swaps() {
        run_move_suite();
    }

    #[test]
    fn test_changelist_move_with_aggregate() {
        run_move_aggregate_suite();
    }

    #[test]
    fn test_move_pack_unpack_and_main_entry() {
        let packed = check_move_pack(12, 345);
        assert_eq!(check_move_unpack_from(packed), 12);
        assert_eq!(check_move_unpack_to(packed), 345);
        assert_eq!(VLC_DIFFUTIL_RESULT_MOVE, 0x1);
        assert_eq!(VLC_DIFFUTIL_RESULT_AGGREGATE, 0x2);
        assert_eq!(diffutil_test_main(), 0);
    }
}
