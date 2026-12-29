//! Pure-Rust port of `videolan/vlc` `modules/video_filter/puzzle/puzzle_bezier.h`
//! (with faithful Bezier curve generation, scaling, and reflection logic from
//! `modules/video_filter/puzzle/puzzle_bezier.c`).
//!
//! Upstream provenance:
//! - File: `modules/video_filter/puzzle/puzzle_bezier.h`
//! - Copyright (C) 2013 Vianney Boyer
//! - Author: Vianney Boyer <vlcvboyer -at- gmail -dot- com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Number of built-in jigsaw Bezier primitive shapes (`NB_PRIM`).
pub const PUZZLE_BEZIER_PRIM_COUNT: usize = 13;

/// Expected anchor-point count for [`puzzle_rand_bezier`] (`i_pts_nbr == 7`).
pub const PUZZLE_BEZIER_PTS_NBR: u8 = 7;

/// Total control points in a 7-anchor cubic Bezier spline (`3 * (7 - 1) + 1`).
pub const PUZZLE_BEZIER_CTRL_PTS: usize = 19;

/// Monotonic entropy counter used by [`puzzle_rand_bezier`] when no explicit seed is given.
static BEZIER_RNG_COUNTER: AtomicU64 = AtomicU64::new(1);

/// 2D floating-point coordinate (`point_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Point {
    /// Horizontal coordinate (`f_x`).
    pub f_x: f32,
    /// Vertical coordinate (`f_y`).
    pub f_y: f32,
}

/// C-compatible type alias for [`Point`] (`point_t`).
#[allow(non_camel_case_types)]
pub type point_t = Point;

impl Point {
    /// Constructs a new [`Point`] from `(f_x, f_y)`.
    pub const fn new(f_x: f32, f_y: f32) -> Self {
        Self { f_x, f_y }
    }
}

/// Computes the expected control-point slice length `3 * (i_pts_nbr - 1) + 1`.
fn control_point_count(i_pts_nbr: u8, min_anchors: u8) -> VlcResult<usize> {
    if i_pts_nbr < min_anchors {
        return Err(VlcError::InvalidArg(format!(
            "i_pts_nbr ({i_pts_nbr}) must be at least {min_anchors}"
        )));
    }
    Ok(3 * usize::from(i_pts_nbr - 1) + 1)
}

/// Evaluates a 1D cubic Bezier polynomial at parameter `t`.
#[inline]
fn bezier_cubic(p0: f32, p1: f32, p2: f32, p3: f32, t: f32) -> f32 {
    let omt = 1.0_f32 - t;
    let omt2 = omt * omt;
    let t2 = t * t;
    omt2 * omt * p0 + 3.0 * t * omt2 * p1 + 3.0 * t2 * omt * p2 + t2 * t * p3
}

/// Evaluates a cubic Bezier segment `(ps_pt, f_sub_t, i_main_t)` for both axes
/// (equivalent to the upstream `bezier_val` macro).
pub fn bezier_val(ps_pt: &[Point], f_sub_t: f32, i_main_t: usize) -> VlcResult<Point> {
    let base = i_main_t
        .checked_mul(3)
        .ok_or_else(|| VlcError::InvalidArg("i_main_t index overflow".to_string()))?;
    let end = base
        .checked_add(4)
        .ok_or_else(|| VlcError::InvalidArg("bezier segment end overflow".to_string()))?;
    let seg = ps_pt.get(base..end).ok_or_else(|| {
        VlcError::InvalidArg(format!(
            "bezier segment {i_main_t} requires indices {base}..{end}, slice len is {}",
            ps_pt.len()
        ))
    })?;
    Ok(Point {
        f_x: bezier_cubic(seg[0].f_x, seg[1].f_x, seg[2].f_x, seg[3].f_x, f_sub_t),
        f_y: bezier_cubic(seg[0].f_y, seg[1].f_y, seg[2].f_y, seg[3].f_y, f_sub_t),
    })
}

/// Evaluates the X coordinate of a cubic Bezier segment (`bezier_val(..., x)`).
pub fn bezier_val_x(ps_pt: &[Point], f_sub_t: f32, i_main_t: usize) -> VlcResult<f32> {
    Ok(bezier_val(ps_pt, f_sub_t, i_main_t)?.f_x)
}

/// Evaluates the Y coordinate of a cubic Bezier segment (`bezier_val(..., y)`).
pub fn bezier_val_y(ps_pt: &[Point], f_sub_t: f32, i_main_t: usize) -> VlcResult<f32> {
    Ok(bezier_val(ps_pt, f_sub_t, i_main_t)?.f_y)
}

/// Applies horizontal sector scaling to control points in `src`, writing into `dst`.
fn apply_scale_h(
    src: &[Point],
    dst: &mut [Point],
    f_x_ratio: f32,
    f_y_ratio: f32,
    f_x_offset: f32,
    f_y_offset: f32,
    f_current_scale: f32,
) {
    let i_last_pt = dst.len();
    for (i_p, (s, d)) in src.iter().zip(dst.iter_mut()).enumerate() {
        if i_p == 0 || i_p == 1 || i_p == i_last_pt - 2 || i_p == i_last_pt - 1 {
            d.f_x = s.f_x * f_x_ratio + f_x_offset;
        } else {
            d.f_x = s.f_x * f_x_ratio * f_current_scale + f_x_offset;
        }
        d.f_y = s.f_y * f_y_ratio * f_current_scale + f_y_offset;
    }
}

/// Scales a normalized horizontal Bezier curve so that it fits inside a puzzle piece
/// sector of width `i_width` and height `i_lines` without overlapping adjacent sectors.
#[allow(non_snake_case)]
pub fn puzzle_scale_curve_H(
    i_width: i32,
    i_lines: i32,
    i_pts_nbr: u8,
    ps_pt: &[Point],
    i_shape_size: i32,
) -> VlcResult<Vec<Point>> {
    if i_width <= 0 || i_lines <= 0 {
        return Err(VlcError::InvalidArg(format!(
            "piece dimensions must be positive (got {i_width}x{i_lines})"
        )));
    }
    let i_last_pt = control_point_count(i_pts_nbr, 2)?;
    let src = ps_pt.get(..i_last_pt).ok_or_else(|| {
        VlcError::InvalidArg(format!(
            "ps_pt length ({}) smaller than required ({i_last_pt})",
            ps_pt.len()
        ))
    })?;

    let w = i_width as f32;
    let l = i_lines as f32;
    let f_x_ratio = w / 2.0_f32;
    let f_y_ratio = l / 2.0_f32;
    let f_x_offset = w / 2.0_f32;
    let f_y_offset = 0.0_f32;

    let mut f_current_scale = 1.0_f32;
    let mut ps_new_pt = vec![Point::default(); i_last_pt];
    let max_t = f32::from(i_pts_nbr - 1);
    let max_main_t = usize::from(i_pts_nbr - 2);
    let slope = 0.9_f32 * l / w;

    let mut b_fit;
    loop {
        b_fit = true;
        apply_scale_h(
            src,
            &mut ps_new_pt,
            f_x_ratio,
            f_y_ratio,
            f_x_offset,
            f_y_offset,
            f_current_scale,
        );

        let mut f_t = 0.0_f32;
        while f_t <= max_t {
            let i_main_t = (f_t.floor() as usize).min(max_main_t);
            let f_sub_t = f_t - (i_main_t as f32);
            let base = 3 * i_main_t;

            let f_bez_x = bezier_cubic(
                ps_new_pt[base].f_x,
                ps_new_pt[base + 1].f_x,
                ps_new_pt[base + 2].f_x,
                ps_new_pt[base + 3].f_x,
                f_sub_t,
            );
            let f_bez_y = bezier_cubic(
                ps_new_pt[base].f_y,
                ps_new_pt[base + 1].f_y,
                ps_new_pt[base + 2].f_y,
                ps_new_pt[base + 3].f_y,
                f_sub_t,
            );

            let bound = if f_bez_x < w / 2.0_f32 {
                f_bez_x * slope
            } else {
                (w - f_bez_x) * slope
            };
            if f_bez_y.abs() > bound {
                b_fit = false;
            }

            f_t += 0.1_f32;
        }

        if !b_fit {
            f_current_scale *= 0.9_f32;
        }
        if b_fit || f_current_scale <= 0.1_f32 {
            break;
        }
    }

    if !b_fit {
        return Err(VlcError::Generic(
            "bezier curve does not fit within puzzle piece sector".to_string(),
        ));
    }

    f_current_scale *= 0.5_f32 + 0.5_f32 * (i_shape_size as f32) / 100.0_f32;
    apply_scale_h(
        src,
        &mut ps_new_pt,
        f_x_ratio,
        f_y_ratio,
        f_x_offset,
        f_y_offset,
        f_current_scale,
    );

    Ok(ps_new_pt)
}

/// Computes scaled vertical curve control points from normalized horizontal curve data.
#[allow(non_snake_case)]
pub fn puzzle_H_2_scale_curve_V(
    i_width: i32,
    i_lines: i32,
    i_pts_nbr: u8,
    ps_pt: &[Point],
    i_shape_size: i32,
) -> VlcResult<Vec<Point>> {
    let ps_bezier_scale_h =
        puzzle_scale_curve_H(i_lines, i_width, i_pts_nbr, ps_pt, i_shape_size)?;
    puzzle_curve_H_2_V(i_pts_nbr, &ps_bezier_scale_h)
}

/// Shared point-wise curve transformer validating `i_pts_nbr` and input slice length.
fn transform_curve(
    i_pts_nbr: u8,
    ps_pt: &[Point],
    transform: impl Fn(Point) -> Point,
) -> VlcResult<Vec<Point>> {
    let count = control_point_count(i_pts_nbr, 1)?;
    let src = ps_pt.get(..count).ok_or_else(|| {
        VlcError::InvalidArg(format!(
            "ps_pt length ({}) smaller than required ({count})",
            ps_pt.len()
        ))
    })?;
    Ok(src.iter().copied().map(transform).collect())
}

/// Converts horizontal Bezier control points into vertical ones by swapping `f_x` and `f_y`.
#[allow(non_snake_case)]
pub fn puzzle_curve_H_2_V(i_pts_nbr: u8, ps_pt: &[Point]) -> VlcResult<Vec<Point>> {
    transform_curve(i_pts_nbr, ps_pt, |p| Point::new(p.f_y, p.f_x))
}

/// Mirrors a horizontal Bezier curve vertically (`f_y -> -f_y`).
#[allow(non_snake_case)]
pub fn puzzle_curve_H_2_negative(i_pts_nbr: u8, ps_pt: &[Point]) -> VlcResult<Vec<Point>> {
    transform_curve(i_pts_nbr, ps_pt, |p| Point::new(p.f_x, -p.f_y))
}

/// Mirrors a vertical Bezier curve horizontally (`f_x -> -f_x`).
#[allow(non_snake_case)]
pub fn puzzle_curve_V_2_negative(i_pts_nbr: u8, ps_pt: &[Point]) -> VlcResult<Vec<Point>> {
    transform_curve(i_pts_nbr, ps_pt, |p| Point::new(-p.f_x, p.f_y))
}

/// Built-in table of 13 typical jigsaw puzzle piece Bezier control point curves
/// (`19` control points per curve, matching `i_pts_nbr == 7`).
pub const PUZZLE_BEZIER_PRIMITIVES: [[Point; PUZZLE_BEZIER_CTRL_PTS]; PUZZLE_BEZIER_PRIM_COUNT] = [
    [
        Point::new(-1.0, 0.0),
        Point::new(-0.708333333333333, 0.0),
        Point::new(-0.375, -0.333333333333333),
        Point::new(-0.166666666666667, 0.0833333333333333),
        Point::new(-0.0833333333333334, 0.208333333333333),
        Point::new(-0.375, 0.416666666666667),
        Point::new(-0.4, 0.583333333333333),
        Point::new(-0.416666666666667, 0.833333333333333),
        Point::new(-0.25, 1.0),
        Point::new(0.0, 1.0),
        Point::new(0.25, 1.0),
        Point::new(0.416666666666667, 0.833333333333333),
        Point::new(0.4, 0.583333333333333),
        Point::new(0.375, 0.416666666666667),
        Point::new(0.0833333333333334, 0.208333333333333),
        Point::new(0.166666666666667, 0.0833333333333333),
        Point::new(0.375, -0.333333333333333),
        Point::new(0.708333333333333, 0.0),
        Point::new(1.0, 0.0),
    ],
    [
        Point::new(-1.0, 0.0),
        Point::new(-0.708231074018077, 0.00464090724581488),
        Point::new(-0.323236452068492, -0.372786060362316),
        Point::new(-0.116455168200171, 0.044302770499351),
        Point::new(-0.0335691043909019, 0.211488362938889),
        Point::new(-0.437927544463254, 0.38719460194857),
        Point::new(-0.465325829944998, 0.551293871552922),
        Point::new(-0.483454564038933, 0.65987409733561),
        Point::new(-0.190232837055291, 0.93567381392124),
        Point::new(0.0642797691187335, 0.936855546259066),
        Point::new(0.313367868665637, 0.938012091966671),
        Point::new(0.487146524283283, 0.816195130161918),
        Point::new(0.469545566313243, 0.564387421486367),
        Point::new(0.446892478470506, 0.24030153060388),
        Point::new(0.207135456718658, 0.246041323358689),
        Point::new(0.287851875888374, 0.122157561245575),
        Point::new(0.492785457693622, -0.19237501290106),
        Point::new(0.707786879710212, 0.000871347032899226),
        Point::new(1.0, 0.0),
    ],
    [
        Point::new(-1.0, 0.0),
        Point::new(-0.704537606957651, 0.00470344095405053),
        Point::new(-0.435930692234854, -0.352359270526667),
        Point::new(-0.228149843936683, 0.0679948519756222),
        Point::new(-0.146863413857337, 0.232442568245956),
        Point::new(-0.400774053301818, 0.353459760810654),
        Point::new(-0.422294600163745, 0.522585095895632),
        Point::new(-0.436816721748459, 0.636711316521778),
        Point::new(-0.139151386987432, 1.08020929564109),
        Point::new(0.110882572064929, 1.08261729027387),
        Point::new(0.36153850539327, 1.08503127493587),
        Point::new(0.34588115345217, 0.865990116291394),
        Point::new(0.329903557511847, 0.612892723601664),
        Point::new(0.308148644342904, 0.26827818823501),
        Point::new(0.127493141873546, 0.13002329074962),
        Point::new(0.214157995034913, 0.0010516930680228),
        Point::new(0.419298604696494, -0.304231373969182),
        Point::new(0.710915592189813, -0.00442574861414977),
        Point::new(1.0, 0.0),
    ],
    [
        Point::new(-1.0, 0.0),
        Point::new(-0.712310641244798, -0.00176730760415818),
        Point::new(-0.493540738434648, -0.309260977632173),
        Point::new(-0.285884861158849, 0.102814242456153),
        Point::new(-0.204387117876255, 0.264539501285563),
        Point::new(-0.420693738052021, 0.397849004532357),
        Point::new(-0.441431505287778, 0.562611714939519),
        Point::new(-0.461628378308195, 0.723076990818189),
        Point::new(-0.237390284827422, 0.937205665156549),
        Point::new(0.012635296180645, 0.941029970697368),
        Point::new(0.262998571390198, 0.94485944149288),
        Point::new(0.388416614305901, 0.85661645417048),
        Point::new(0.371248440058972, 0.611257540385605),
        Point::new(0.345208629600827, 0.239109662732447),
        Point::new(0.0581354739284663, 0.176880217503811),
        Point::new(0.136998743377185, 0.0517079719473858),
        Point::new(0.348267592311711, -0.283619188873049),
        Point::new(0.708090161530147, 0.000345266964160967),
        Point::new(1.0, 0.0),
    ],
    [
        Point::new(-1.0, 0.0),
        Point::new(-0.711243094744545, -0.00459592941542872),
        Point::new(-0.344045254972826, -0.249350550360079),
        Point::new(-0.133712969208732, 0.170729185550043),
        Point::new(-0.0464161071620253, 0.345080177938788),
        Point::new(-0.422103631801675, 0.334575981154338),
        Point::new(-0.450380528566562, 0.498555760394576),
        Point::new(-0.467099640727027, 0.595511106801977),
        Point::new(-0.207078052226595, 0.975846125373965),
        Point::new(0.042159574981007, 0.973462055639965),
        Point::new(0.287191021206139, 0.971118219914322),
        Point::new(0.330852515542335, 0.808592956913444),
        Point::new(0.310390322812144, 0.55585802623889),
        Point::new(0.283433878730578, 0.222910569628582),
        Point::new(0.164262943948071, 0.173598366742734),
        Point::new(0.251741291720702, 0.049453960261478),
        Point::new(0.457341230249114, -0.24232203906962),
        Point::new(0.708383662881845, 0.00453591968074395),
        Point::new(1.0, 0.0),
    ],
    [
        Point::new(-1.0, 0.0),
        Point::new(-0.709563566764519, 0.000504612933340335),
        Point::new(-0.401784990268149, -0.401999124062464),
        Point::new(-0.193592021826356, 0.0146187796927396),
        Point::new(-0.111906932669809, 0.178079970851903),
        Point::new(-0.31875772800715, 0.350308507939804),
        Point::new(-0.348317101378293, 0.519642874263023),
        Point::new(-0.364751907373417, 0.613791604139223),
        Point::new(-0.261109769059908, 0.917602975781519),
        Point::new(-0.0140971269841824, 0.920487199482641),
        Point::new(0.239116574515885, 0.923443829366756),
        Point::new(0.464370661288271, 0.826483978760365),
        Point::new(0.447638420230199, 0.579781906213412),
        Point::new(0.422345781938457, 0.206864359478527),
        Point::new(0.125463036793575, 0.196073913812856),
        Point::new(0.210079852894537, 0.0665488867084866),
        Point::new(0.418467910269307, -0.25243580242811),
        Point::new(0.703900021885974, 0.00330911444674605),
        Point::new(1.0, 0.0),
    ],
    [
        Point::new(-1.0, 0.0),
        Point::new(-0.705550924110721, 0.00312677407583926),
        Point::new(-0.415041079490389, -0.256262603613135),
        Point::new(-0.206251758814373, 0.165228519752475),
        Point::new(-0.127460686840124, 0.324287121648782),
        Point::new(-0.353486555975517, 0.448219649272319),
        Point::new(-0.374301593332884, 0.615673871700604),
        Point::new(-0.394013085772568, 0.774250221227079),
        Point::new(-0.28341474824943, 1.03226208905838),
        Point::new(-0.0332682368974526, 1.03258310507818),
        Point::new(0.21500235815775, 1.03290171371209),
        Point::new(0.359673321091526, 0.870921326239785),
        Point::new(0.339932613238046, 0.624982013252291),
        Point::new(0.312186121753393, 0.279302764858672),
        Point::new(0.115889225615101, 0.23413749518865),
        Point::new(0.199563649684811, 0.112671061164123),
        Point::new(0.404949947429742, -0.185479078044395),
        Point::new(0.711077310890697, -0.00496397607736578),
        Point::new(1.0, 0.0),
    ],
    [
        Point::new(-1.0, 0.0),
        Point::new(-0.703393023950601, 0.00477096251262726),
        Point::new(-0.397655885794691, -0.396549402674607),
        Point::new(-0.188941722741602, 0.0154382717692692),
        Point::new(-0.108388702754651, 0.174444497740687),
        Point::new(-0.373390092271521, 0.482883861046198),
        Point::new(-0.40085845720332, 0.649893787354158),
        Point::new(-0.415216707820891, 0.73719313638733),
        Point::new(-0.207371750103189, 0.945376369116883),
        Point::new(0.0450859051405016, 0.945770549381538),
        Point::new(0.295681992651987, 0.946161823046823),
        Point::new(0.436428045351514, 0.895032817250379),
        Point::new(0.416214840162102, 0.640148265397975),
        Point::new(0.392784984133714, 0.344702377534045),
        Point::new(0.112552686103251, 0.228040049100136),
        Point::new(0.197835182813393, 0.100734153702732),
        Point::new(0.405083123585628, -0.208636299638369),
        Point::new(0.710532321943806, 0.00118461271792703),
        Point::new(1.0, 0.0),
    ],
    [
        Point::new(-1.0, 0.0),
        Point::new(-0.708545258498605, -0.00125649641636185),
        Point::new(-0.337498620726249, -0.244893936731276),
        Point::new(-0.124910631945282, 0.17201407250253),
        Point::new(-0.0378099534640198, 0.342827911406433),
        Point::new(-0.388593443990334, 0.484174318751186),
        Point::new(-0.418161094500799, 0.649198946145559),
        Point::new(-0.437373248647437, 0.756426897124284),
        Point::new(-0.189109020838902, 0.919750563663455),
        Point::new(0.0617320119458061, 0.92141119323056),
        Point::new(0.31608889374516, 0.923095098586168),
        Point::new(0.498311890876136, 0.848907293614162),
        Point::new(0.486010157001842, 0.596632149071449),
        Point::new(0.461260133020122, 0.0890763897591911),
        Point::new(0.075676233826577, 0.15314863012444),
        Point::new(0.155893607369245, 0.0261168678327565),
        Point::new(0.366248653274704, -0.307000149194794),
        Point::new(0.711164480468843, 0.00394203362859574),
        Point::new(1.0, 0.0),
    ],
    [
        Point::new(-1.0, 0.0),
        Point::new(-0.707183721193905, 0.00108263364450203),
        Point::new(-0.483784802307194, -0.278675576139177),
        Point::new(-0.276928949597787, 0.142419327760986),
        Point::new(-0.193170452053892, 0.312925871385917),
        Point::new(-0.451215340488792, 0.477259970702323),
        Point::new(-0.47460300367851, 0.643765731024187),
        Point::new(-0.494031809431451, 0.782086864170215),
        Point::new(-0.236790915210626, 0.959374429536679),
        Point::new(0.0132927154237516, 0.955639549881874),
        Point::new(0.267150847268955, 0.951848299853113),
        Point::new(0.394360682972295, 0.847565361471232),
        Point::new(0.378470732344786, 0.601630247482969),
        Point::new(0.354536849929646, 0.231195987620713),
        Point::new(0.0517827835992971, 0.214030018332778),
        Point::new(0.131796334571256, 0.0912722226051247),
        Point::new(0.336621017220957, -0.222972380306016),
        Point::new(0.703679022364791, -0.00331356185794636),
        Point::new(1.0, 0.0),
    ],
    [
        Point::new(-1.0, 0.0),
        Point::new(-0.71248840208346, -0.000315316402810925),
        Point::new(-0.335615004340797, -0.24819255482402),
        Point::new(-0.131187942697538, 0.164054053482729),
        Point::new(-0.0493962500017139, 0.3289947791894),
        Point::new(-0.419381248020232, 0.390159881019368),
        Point::new(-0.441651048160997, 0.558451191050566),
        Point::new(-0.455822752006908, 0.665545758156122),
        Point::new(-0.233491027161151, 0.962685238392525),
        Point::new(0.0133445688612305, 0.95860585518251),
        Point::new(0.262151404887793, 0.954493893837471),
        Point::new(0.353774477399895, 0.909561597589476),
        Point::new(0.33709535778317, 0.660905314411181),
        Point::new(0.31704981166686, 0.362061544110332),
        Point::new(0.105412252277536, 0.191206346512902),
        Point::new(0.186218651070473, 0.0649153599195794),
        Point::new(0.398293919310497, -0.266533575537957),
        Point::new(0.704071013216639, 0.00309631694609307),
        Point::new(1.0, 0.0),
    ],
    [
        Point::new(-1.0, 0.0),
        Point::new(-0.705056079463317, 0.00448211481221729),
        Point::new(-0.436957920272407, -0.370262236529651),
        Point::new(-0.229712063674328, 0.0431705143488563),
        Point::new(-0.148227797168837, 0.205722687925072),
        Point::new(-0.393257971601542, 0.424195267916701),
        Point::new(-0.413510880163265, 0.589027317989955),
        Point::new(-0.431898814144998, 0.738680926783159),
        Point::new(-0.283603628196569, 0.915912313032585),
        Point::new(-0.0357952161759055, 0.912250885919817),
        Point::new(0.219122757016883, 0.908484413381742),
        Point::new(0.443769349276008, 0.835076661704473),
        Point::new(0.426106787792343, 0.583529647320461),
        Point::new(0.400589787646949, 0.220121134430258),
        Point::new(0.160593774137044, 0.15625323679053),
        Point::new(0.245514983733696, 0.0314675787386357),
        Point::new(0.452432214072397, -0.272582526914925),
        Point::new(0.707859045957901, -0.00364987569003833),
        Point::new(1.0, 0.0),
    ],
    [
        Point::new(-1.0, 0.0),
        Point::new(-0.707920686483174, 0.00318900911649754),
        Point::new(-0.434372174464315, -0.307446433658587),
        Point::new(-0.22207624254243, 0.109425261995917),
        Point::new(-0.137453117820789, 0.275594180895755),
        Point::new(-0.340508174095858, 0.364631782467402),
        Point::new(-0.369080584284576, 0.527714098008385),
        Point::new(-0.383671882476694, 0.610996631060469),
        Point::new(-0.233753076988816, 0.939761357928644),
        Point::new(0.0204626018463874, 0.936196353095824),
        Point::new(0.268226367774715, 0.932721826949446),
        Point::new(0.500766516589953, 0.908734435247741),
        Point::new(0.488915515020803, 0.659928459184412),
        Point::new(0.468202989215343, 0.225079120105809),
        Point::new(0.106186153956061, 0.298643666003939),
        Point::new(0.184680334657865, 0.170455849778656),
        Point::new(0.39345790442032, -0.1704960590812),
        Point::new(0.713223372514099, -0.000707944210808817),
        Point::new(1.0, 0.0),
    ],
];

/// POSIX `mrand48`-compatible 48-bit linear congruential PRNG step.
#[inline]
fn next_mrand48_u32(state: &mut u64) -> u32 {
    const MULT: u64 = 0x5DEEC_E66D;
    const ADD: u64 = 0xB;
    const MASK: u64 = (1_u64 << 48) - 1;
    *state = (state.wrapping_mul(MULT).wrapping_add(ADD)) & MASK;
    (*state >> 16) as u32
}

/// Generates a randomized jigsaw Bezier curve for `i_pts_nbr == 7` using a caller-provided seed.
pub fn puzzle_rand_bezier_with_seed(i_pts_nbr: u8, seed: u64) -> VlcResult<Vec<Point>> {
    if i_pts_nbr != PUZZLE_BEZIER_PTS_NBR {
        return Err(VlcError::InvalidArg(format!(
            "puzzle_rand_bezier requires i_pts_nbr == {PUZZLE_BEZIER_PTS_NBR}, got {i_pts_nbr}"
        )));
    }

    let mut state = (seed ^ 0x5DEEC_E66D) & ((1_u64 << 48) - 1);
    let i_last_pt = PUZZLE_BEZIER_CTRL_PTS;
    let i_item = usize::from(next_mrand48_u32(&mut state) as u16) % PUZZLE_BEZIER_PRIM_COUNT;
    let template = &PUZZLE_BEZIER_PRIMITIVES[i_item];

    let mut ps_new_pt: Vec<Point> = if (next_mrand48_u32(&mut state) & 1) == 1 {
        template.to_vec()
    } else {
        template.iter().copied().rev().collect()
    };

    let f_current_scale =
        0.7_f32 + ((next_mrand48_u32(&mut state) % 1001) as f32 / 1000.0_f32) * 0.3_f32;
    for (i_p, pt) in ps_new_pt.iter_mut().enumerate() {
        if i_p != 0 && i_p != 1 && i_p != i_last_pt - 2 && i_p != i_last_pt - 1 {
            pt.f_x *= f_current_scale;
        }
        pt.f_y *= f_current_scale;
    }

    let f_offset =
        (((next_mrand48_u32(&mut state) % 1001) as f32 / 1000.0_f32) - 0.5_f32) * 0.2_f32;
    for i in 1..usize::from(i_pts_nbr - 1) {
        ps_new_pt[i * 3 - 1].f_x += f_offset;
        ps_new_pt[i * 3].f_x += f_offset;
        ps_new_pt[i * 3 + 1].f_x += f_offset;
    }

    Ok(ps_new_pt)
}

/// Generates a randomized jigsaw Bezier curve (`i_pts_nbr == 7`).
pub fn puzzle_rand_bezier(i_pts_nbr: u8) -> VlcResult<Vec<Point>> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64;
    let seq = BEZIER_RNG_COUNTER.fetch_add(1, Ordering::Relaxed);
    let seed = nanos ^ seq.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    puzzle_rand_bezier_with_seed(i_pts_nbr, seed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bezier_val_evaluates_endpoints_and_midpoint() {
        let pts = [
            Point::new(0.0, 0.0),
            Point::new(0.0, 1.0),
            Point::new(1.0, 1.0),
            Point::new(1.0, 0.0),
        ];
        let p0 = bezier_val(&pts, 0.0, 0).expect("t=0");
        let p1 = bezier_val(&pts, 1.0, 0).expect("t=1");
        let mid_x = bezier_val_x(&pts, 0.5, 0).expect("mid x");
        let mid_y = bezier_val_y(&pts, 0.5, 0).expect("mid y");

        assert!((p0.f_x - 0.0).abs() < 1e-6 && (p0.f_y - 0.0).abs() < 1e-6);
        assert!((p1.f_x - 1.0).abs() < 1e-6 && (p1.f_y - 0.0).abs() < 1e-6);
        assert!((mid_x - 0.5).abs() < 1e-6);
        assert!((mid_y - 0.75).abs() < 1e-6);
    }

    #[test]
    fn curve_transforms_swap_and_negate_axes() {
        let h = PUZZLE_BEZIER_PRIMITIVES[0];
        let v = puzzle_curve_H_2_V(PUZZLE_BEZIER_PTS_NBR, &h).expect("H->V");
        let h_neg = puzzle_curve_H_2_negative(PUZZLE_BEZIER_PTS_NBR, &h).expect("H->neg");
        let v_neg = puzzle_curve_V_2_negative(PUZZLE_BEZIER_PTS_NBR, &v).expect("V->neg");

        assert_eq!(v.len(), PUZZLE_BEZIER_CTRL_PTS);
        for i in 0..PUZZLE_BEZIER_CTRL_PTS {
            assert_eq!(v[i], Point::new(h[i].f_y, h[i].f_x));
            assert_eq!(h_neg[i], Point::new(h[i].f_x, -h[i].f_y));
            assert_eq!(v_neg[i], Point::new(-v[i].f_x, v[i].f_y));
        }
    }

    #[test]
    fn scale_curve_h_and_v_fit_within_sector() {
        let base = &PUZZLE_BEZIER_PRIMITIVES[0];
        let scaled_h =
            puzzle_scale_curve_H(120, 80, PUZZLE_BEZIER_PTS_NBR, base, 100).expect("scale H");
        assert_eq!(scaled_h.len(), PUZZLE_BEZIER_CTRL_PTS);
        assert!((scaled_h[0].f_x - 0.0).abs() < 1e-5);
        assert!((scaled_h[PUZZLE_BEZIER_CTRL_PTS - 1].f_x - 120.0).abs() < 1e-5);

        let scaled_v =
            puzzle_H_2_scale_curve_V(120, 80, PUZZLE_BEZIER_PTS_NBR, base, 100).expect("scale V");
        assert_eq!(scaled_v.len(), PUZZLE_BEZIER_CTRL_PTS);
        assert!((scaled_v[0].f_y - 0.0).abs() < 1e-5);
        assert!((scaled_v[PUZZLE_BEZIER_CTRL_PTS - 1].f_y - 80.0).abs() < 1e-5);
    }

    #[test]
    fn rand_bezier_validates_anchor_count_and_endpoints() {
        assert!(puzzle_rand_bezier_with_seed(6, 42).is_err());

        let curve = puzzle_rand_bezier_with_seed(PUZZLE_BEZIER_PTS_NBR, 0x1234_5678).expect("seed");
        assert_eq!(curve.len(), PUZZLE_BEZIER_CTRL_PTS);
        assert!((curve[0].f_x.abs() - 1.0).abs() < 1e-5);
        assert!((curve[PUZZLE_BEZIER_CTRL_PTS - 1].f_x.abs() - 1.0).abs() < 1e-5);
    }
}
