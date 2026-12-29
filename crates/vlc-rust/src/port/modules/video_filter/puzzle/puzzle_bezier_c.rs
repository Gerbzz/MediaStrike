//! Pure-Rust port of `videolan/vlc` `modules/video_filter/puzzle/puzzle_bezier.c`
//! (and its accompanying declarations/macros in `puzzle_bezier.h`).
//!
//! Upstream provenance:
//! - Original file: `modules/video_filter/puzzle/puzzle_bezier.c`
//! - Copyright (C) 2013 Vianney Boyer
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// 2D floating-point Bezier control/sample point (`point_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Point {
    pub f_x: f32,
    pub f_y: f32,
}

impl Point {
    /// Construct a new [`Point`].
    pub const fn new(f_x: f32, f_y: f32) -> Self {
        Self { f_x, f_y }
    }
}

/// Number of built-in jigsaw Bezier curve primitives (`NB_PRIM`).
pub const NB_PRIM: usize = 13;

/// Number of control points in each built-in 7-anchor cubic Bezier primitive (`3 * (7 - 1) + 1`).
pub const PRIM_POINTS: usize = 19;

const fn pt(f_x: f32, f_y: f32) -> Point {
    Point { f_x, f_y }
}

/// Built-in jigsaw puzzle piece Bezier curve prototypes (`ps_pt[NB_PRIM][19]`).
pub const PUZZLE_BEZIER_PRIMITIVES: [[Point; PRIM_POINTS]; NB_PRIM] = [
    [
        pt(-1.0, 0.0),
        pt(-0.708333333333333, 0.0),
        pt(-0.375, -0.333333333333333),
        pt(-0.166666666666667, 0.0833333333333333),
        pt(-0.0833333333333334, 0.208333333333333),
        pt(-0.375, 0.416666666666667),
        pt(-0.4, 0.583333333333333),
        pt(-0.416666666666667, 0.833333333333333),
        pt(-0.25, 1.0),
        pt(0.0, 1.0),
        pt(0.25, 1.0),
        pt(0.416666666666667, 0.833333333333333),
        pt(0.4, 0.583333333333333),
        pt(0.375, 0.416666666666667),
        pt(0.0833333333333334, 0.208333333333333),
        pt(0.166666666666667, 0.0833333333333333),
        pt(0.375, -0.333333333333333),
        pt(0.708333333333333, 0.0),
        pt(1.0, 0.0),
    ],
    [
        pt(-1.0, 0.0),
        pt(-0.708231074018077, 0.00464090724581488),
        pt(-0.323236452068492, -0.372786060362316),
        pt(-0.116455168200171, 0.044302770499351),
        pt(-0.0335691043909019, 0.211488362938889),
        pt(-0.437927544463254, 0.38719460194857),
        pt(-0.465325829944998, 0.551293871552922),
        pt(-0.483454564038933, 0.65987409733561),
        pt(-0.190232837055291, 0.93567381392124),
        pt(0.0642797691187335, 0.936855546259066),
        pt(0.313367868665637, 0.938012091966671),
        pt(0.487146524283283, 0.816195130161918),
        pt(0.469545566313243, 0.564387421486367),
        pt(0.446892478470506, 0.24030153060388),
        pt(0.207135456718658, 0.246041323358689),
        pt(0.287851875888374, 0.122157561245575),
        pt(0.492785457693622, -0.19237501290106),
        pt(0.707786879710212, 0.000871347032899226),
        pt(1.0, 0.0),
    ],
    [
        pt(-1.0, 0.0),
        pt(-0.704537606957651, 0.00470344095405053),
        pt(-0.435930692234854, -0.352359270526667),
        pt(-0.228149843936683, 0.0679948519756222),
        pt(-0.146863413857337, 0.232442568245956),
        pt(-0.400774053301818, 0.353459760810654),
        pt(-0.422294600163745, 0.522585095895632),
        pt(-0.436816721748459, 0.636711316521778),
        pt(-0.139151386987432, 1.08020929564109),
        pt(0.110882572064929, 1.08261729027387),
        pt(0.36153850539327, 1.08503127493587),
        pt(0.34588115345217, 0.865990116291394),
        pt(0.329903557511847, 0.612892723601664),
        pt(0.308148644342904, 0.26827818823501),
        pt(0.127493141873546, 0.13002329074962),
        pt(0.214157995034913, 0.0010516930680228),
        pt(0.419298604696494, -0.304231373969182),
        pt(0.710915592189813, -0.00442574861414977),
        pt(1.0, 0.0),
    ],
    [
        pt(-1.0, 0.0),
        pt(-0.712310641244798, -0.00176730760415818),
        pt(-0.493540738434648, -0.309260977632173),
        pt(-0.285884861158849, 0.102814242456153),
        pt(-0.204387117876255, 0.264539501285563),
        pt(-0.420693738052021, 0.397849004532357),
        pt(-0.441431505287778, 0.562611714939519),
        pt(-0.461628378308195, 0.723076990818189),
        pt(-0.237390284827422, 0.937205665156549),
        pt(0.012635296180645, 0.941029970697368),
        pt(0.262998571390198, 0.94485944149288),
        pt(0.388416614305901, 0.85661645417048),
        pt(0.371248440058972, 0.611257540385605),
        pt(0.345208629600827, 0.239109662732447),
        pt(0.0581354739284663, 0.176880217503811),
        pt(0.136998743377185, 0.0517079719473858),
        pt(0.348267592311711, -0.283619188873049),
        pt(0.708090161530147, 0.000345266964160967),
        pt(1.0, 0.0),
    ],
    [
        pt(-1.0, 0.0),
        pt(-0.711243094744545, -0.00459592941542872),
        pt(-0.344045254972826, -0.249350550360079),
        pt(-0.133712969208732, 0.170729185550043),
        pt(-0.0464161071620253, 0.345080177938788),
        pt(-0.422103631801675, 0.334575981154338),
        pt(-0.450380528566562, 0.498555760394576),
        pt(-0.467099640727027, 0.595511106801977),
        pt(-0.207078052226595, 0.975846125373965),
        pt(0.042159574981007, 0.973462055639965),
        pt(0.287191021206139, 0.971118219914322),
        pt(0.330852515542335, 0.808592956913444),
        pt(0.310390322812144, 0.55585802623889),
        pt(0.283433878730578, 0.222910569628582),
        pt(0.164262943948071, 0.173598366742734),
        pt(0.251741291720702, 0.049453960261478),
        pt(0.457341230249114, -0.24232203906962),
        pt(0.708383662881845, 0.00453591968074395),
        pt(1.0, 0.0),
    ],
    [
        pt(-1.0, 0.0),
        pt(-0.709563566764519, 0.000504612933340335),
        pt(-0.401784990268149, -0.401999124062464),
        pt(-0.193592021826356, 0.0146187796927396),
        pt(-0.111906932669809, 0.178079970851903),
        pt(-0.31875772800715, 0.350308507939804),
        pt(-0.348317101378293, 0.519642874263023),
        pt(-0.364751907373417, 0.613791604139223),
        pt(-0.261109769059908, 0.917602975781519),
        pt(-0.0140971269841824, 0.920487199482641),
        pt(0.239116574515885, 0.923443829366756),
        pt(0.464370661288271, 0.826483978760365),
        pt(0.447638420230199, 0.579781906213412),
        pt(0.422345781938457, 0.206864359478527),
        pt(0.125463036793575, 0.196073913812856),
        pt(0.210079852894537, 0.0665488867084866),
        pt(0.418467910269307, -0.25243580242811),
        pt(0.703900021885974, 0.00330911444674605),
        pt(1.0, 0.0),
    ],
    [
        pt(-1.0, 0.0),
        pt(-0.705550924110721, 0.00312677407583926),
        pt(-0.415041079490389, -0.256262603613135),
        pt(-0.206251758814373, 0.165228519752475),
        pt(-0.127460686840124, 0.324287121648782),
        pt(-0.353486555975517, 0.448219649272319),
        pt(-0.374301593332884, 0.615673871700604),
        pt(-0.394013085772568, 0.774250221227079),
        pt(-0.28341474824943, 1.03226208905838),
        pt(-0.0332682368974526, 1.03258310507818),
        pt(0.21500235815775, 1.03290171371209),
        pt(0.359673321091526, 0.870921326239785),
        pt(0.339932613238046, 0.624982013252291),
        pt(0.312186121753393, 0.279302764858672),
        pt(0.115889225615101, 0.23413749518865),
        pt(0.199563649684811, 0.112671061164123),
        pt(0.404949947429742, -0.185479078044395),
        pt(0.711077310890697, -0.00496397607736578),
        pt(1.0, 0.0),
    ],
    [
        pt(-1.0, 0.0),
        pt(-0.703393023950601, 0.00477096251262726),
        pt(-0.397655885794691, -0.396549402674607),
        pt(-0.188941722741602, 0.0154382717692692),
        pt(-0.108388702754651, 0.174444497740687),
        pt(-0.373390092271521, 0.482883861046198),
        pt(-0.40085845720332, 0.649893787354158),
        pt(-0.415216707820891, 0.73719313638733),
        pt(-0.207371750103189, 0.945376369116883),
        pt(0.0450859051405016, 0.945770549381538),
        pt(0.295681992651987, 0.946161823046823),
        pt(0.436428045351514, 0.895032817250379),
        pt(0.416214840162102, 0.640148265397975),
        pt(0.392784984133714, 0.344702377534045),
        pt(0.112552686103251, 0.228040049100136),
        pt(0.197835182813393, 0.100734153702732),
        pt(0.405083123585628, -0.208636299638369),
        pt(0.710532321943806, 0.00118461271792703),
        pt(1.0, 0.0),
    ],
    [
        pt(-1.0, 0.0),
        pt(-0.708545258498605, -0.00125649641636185),
        pt(-0.337498620726249, -0.244893936731276),
        pt(-0.124910631945282, 0.17201407250253),
        pt(-0.0378099534640198, 0.342827911406433),
        pt(-0.388593443990334, 0.484174318751186),
        pt(-0.418161094500799, 0.649198946145559),
        pt(-0.437373248647437, 0.756426897124284),
        pt(-0.189109020838902, 0.919750563663455),
        pt(0.0617320119458061, 0.92141119323056),
        pt(0.31608889374516, 0.923095098586168),
        pt(0.498311890876136, 0.848907293614162),
        pt(0.486010157001842, 0.596632149071449),
        pt(0.461260133020122, 0.0890763897591911),
        pt(0.075676233826577, 0.15314863012444),
        pt(0.155893607369245, 0.0261168678327565),
        pt(0.366248653274704, -0.307000149194794),
        pt(0.711164480468843, 0.00394203362859574),
        pt(1.0, 0.0),
    ],
    [
        pt(-1.0, 0.0),
        pt(-0.707183721193905, 0.00108263364450203),
        pt(-0.483784802307194, -0.278675576139177),
        pt(-0.276928949597787, 0.142419327760986),
        pt(-0.193170452053892, 0.312925871385917),
        pt(-0.451215340488792, 0.477259970702323),
        pt(-0.47460300367851, 0.643765731024187),
        pt(-0.494031809431451, 0.782086864170215),
        pt(-0.236790915210626, 0.959374429536679),
        pt(0.0132927154237516, 0.955639549881874),
        pt(0.267150847268955, 0.951848299853113),
        pt(0.394360682972295, 0.847565361471232),
        pt(0.378470732344786, 0.601630247482969),
        pt(0.354536849929646, 0.231195987620713),
        pt(0.0517827835992971, 0.214030018332778),
        pt(0.131796334571256, 0.0912722226051247),
        pt(0.336621017220957, -0.222972380306016),
        pt(0.703679022364791, -0.00331356185794636),
        pt(1.0, 0.0),
    ],
    [
        pt(-1.0, 0.0),
        pt(-0.71248840208346, -0.000315316402810925),
        pt(-0.335615004340797, -0.24819255482402),
        pt(-0.131187942697538, 0.164054053482729),
        pt(-0.0493962500017139, 0.3289947791894),
        pt(-0.419381248020232, 0.390159881019368),
        pt(-0.441651048160997, 0.558451191050566),
        pt(-0.455822752006908, 0.665545758156122),
        pt(-0.233491027161151, 0.962685238392525),
        pt(0.0133445688612305, 0.95860585518251),
        pt(0.262151404887793, 0.954493893837471),
        pt(0.353774477399895, 0.909561597589476),
        pt(0.33709535778317, 0.660905314411181),
        pt(0.31704981166686, 0.362061544110332),
        pt(0.105412252277536, 0.191206346512902),
        pt(0.186218651070473, 0.0649153599195794),
        pt(0.398293919310497, -0.266533575537957),
        pt(0.704071013216639, 0.00309631694609307),
        pt(1.0, 0.0),
    ],
    [
        pt(-1.0, 0.0),
        pt(-0.705056079463317, 0.00448211481221729),
        pt(-0.436957920272407, -0.370262236529651),
        pt(-0.229712063674328, 0.0431705143488563),
        pt(-0.148227797168837, 0.205722687925072),
        pt(-0.393257971601542, 0.424195267916701),
        pt(-0.413510880163265, 0.589027317989955),
        pt(-0.431898814144998, 0.738680926783159),
        pt(-0.283603628196569, 0.915912313032585),
        pt(-0.0357952161759055, 0.912250885919817),
        pt(0.219122757016883, 0.908484413381742),
        pt(0.443769349276008, 0.835076661704473),
        pt(0.426106787792343, 0.583529647320461),
        pt(0.400589787646949, 0.220121134430258),
        pt(0.160593774137044, 0.15625323679053),
        pt(0.245514983733696, 0.0314675787386357),
        pt(0.452432214072397, -0.272582526914925),
        pt(0.707859045957901, -0.00364987569003833),
        pt(1.0, 0.0),
    ],
    [
        pt(-1.0, 0.0),
        pt(-0.707920686483174, 0.00318900911649754),
        pt(-0.434372174464315, -0.307446433658587),
        pt(-0.22207624254243, 0.109425261995917),
        pt(-0.137453117820789, 0.275594180895755),
        pt(-0.340508174095858, 0.364631782467402),
        pt(-0.369080584284576, 0.527714098008385),
        pt(-0.383671882476694, 0.610996631060469),
        pt(-0.233753076988816, 0.939761357928644),
        pt(0.0204626018463874, 0.936196353095824),
        pt(0.268226367774715, 0.932721826949446),
        pt(0.500766516589953, 0.908734435247741),
        pt(0.488915515020803, 0.659928459184412),
        pt(0.468202989215343, 0.225079120105809),
        pt(0.106186153956061, 0.298643666003939),
        pt(0.184680334657865, 0.170455849778656),
        pt(0.39345790442032, -0.1704960590812),
        pt(0.713223372514099, -0.000707944210808817),
        pt(1.0, 0.0),
    ],
];

/// Evaluate a cubic Bezier segment (`bezier_val` macro from `puzzle_bezier.h`).
///
/// Computes `(1-t)^3 * P[3*i] + 3*t*(1-t)^2 * P[3*i+1] + 3*t^2*(1-t) * P[3*i+2] + t^3 * P[3*i+3]`
/// for both axes.
#[inline]
pub fn bezier_val(ps_pt: &[Point], f_sub_t: f32, i_main_t: usize) -> Point {
    let base = 3 * i_main_t;
    let p0 = ps_pt[base];
    let p1 = ps_pt[base + 1];
    let p2 = ps_pt[base + 2];
    let p3 = ps_pt[base + 3];

    let omt = 1.0 - f_sub_t;
    let omt2 = omt * omt;
    let t2 = f_sub_t * f_sub_t;

    let b0 = omt2 * omt;
    let b1 = 3.0 * f_sub_t * omt2;
    let b2 = 3.0 * t2 * omt;
    let b3 = t2 * f_sub_t;

    Point {
        f_x: b0 * p0.f_x + b1 * p1.f_x + b2 * p2.f_x + b3 * p3.f_x,
        f_y: b0 * p0.f_y + b1 * p1.f_y + b2 * p2.f_y + b3 * p3.f_y,
    }
}

/// Evaluate only the X coordinate of a cubic Bezier segment (`bezier_val(..., x)`).
#[inline]
pub fn bezier_val_x(ps_pt: &[Point], f_sub_t: f32, i_main_t: usize) -> f32 {
    bezier_val(ps_pt, f_sub_t, i_main_t).f_x
}

/// Evaluate only the Y coordinate of a cubic Bezier segment (`bezier_val(..., y)`).
#[inline]
pub fn bezier_val_y(ps_pt: &[Point], f_sub_t: f32, i_main_t: usize) -> f32 {
    bezier_val(ps_pt, f_sub_t, i_main_t).f_y
}

#[inline]
fn curve_point_count(i_pts_nbr: u8) -> Option<usize> {
    if i_pts_nbr < 1 {
        return None;
    }
    Some(3 * (i_pts_nbr as usize - 1) + 1)
}

#[inline]
fn scale_points_into(
    ps_pt: &[Point],
    ps_new_pt: &mut [Point],
    f_x_ratio: f32,
    f_y_ratio: f32,
    f_x_offset: f32,
    f_y_offset: f32,
    f_current_scale: f32,
) {
    let i_last_pt = ps_new_pt.len();
    for i_p in 0..i_last_pt {
        if i_p <= 1 || i_p >= i_last_pt - 2 {
            ps_new_pt[i_p].f_x = ps_pt[i_p].f_x * f_x_ratio + f_x_offset;
        } else {
            ps_new_pt[i_p].f_x = ps_pt[i_p].f_x * f_x_ratio * f_current_scale + f_x_offset;
        }
        ps_new_pt[i_p].f_y = ps_pt[i_p].f_y * f_y_ratio * f_current_scale + f_y_offset;
    }
}

#[inline]
fn transform_curve(
    i_pts_nbr: u8,
    ps_pt: &[Point],
    map_point: impl Fn(Point) -> Point,
) -> Option<Vec<Point>> {
    let count = curve_point_count(i_pts_nbr)?;
    if ps_pt.len() < count {
        return None;
    }
    Some(ps_pt[..count].iter().copied().map(map_point).collect())
}

/// Scale a horizontal Bezier curve so that it fits into a piece sector without overlapping
/// (`puzzle_scale_curve_H`).
pub fn puzzle_scale_curve_h(
    i_width: i32,
    i_lines: i32,
    i_pts_nbr: u8,
    ps_pt: &[Point],
    i_shape_size: i32,
) -> Option<Vec<Point>> {
    if i_pts_nbr < 2 {
        return None;
    }
    let i_last_pt = 3 * (i_pts_nbr as usize - 1) + 1;
    if ps_pt.len() < i_last_pt {
        return None;
    }

    let f_x_ratio = (i_width as f32) / 2.0;
    let f_y_ratio = (i_lines as f32) / 2.0;
    let f_x_offset = (i_width as f32) / 2.0;
    let f_y_offset = 0.0_f32;

    let mut f_current_scale = 1.0_f32;
    let mut ps_new_pt = vec![Point::default(); i_last_pt];
    let mut b_fit;

    let max_t = (i_pts_nbr - 1) as f32;
    let half_width = (i_width as f32) / 2.0;
    let slope_limit = 0.9_f32 * (i_lines as f32) / (i_width as f32);

    // Check if the curve fits within available space.
    loop {
        b_fit = true;

        scale_points_into(
            ps_pt,
            &mut ps_new_pt,
            f_x_ratio,
            f_y_ratio,
            f_x_offset,
            f_y_offset,
            f_current_scale,
        );

        let mut f_t = 0.0_f32;
        while f_t <= max_t {
            let mut i_main_t = f_t.floor() as usize;
            if i_main_t >= (i_pts_nbr as usize - 1) {
                i_main_t = i_pts_nbr as usize - 2;
            }
            let f_sub_t = f_t - (i_main_t as f32);

            let bez = bezier_val(&ps_new_pt, f_sub_t, i_main_t);

            if bez.f_x < half_width {
                if bez.f_y.abs() > bez.f_x * slope_limit {
                    b_fit = false;
                }
            } else if bez.f_y.abs() > ((i_width as f32) - bez.f_x) * slope_limit {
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
        return None;
    }

    // Apply global shape-size scale factor.
    f_current_scale *= 0.5_f32 + 0.5_f32 * (i_shape_size as f32) / 100.0_f32;
    scale_points_into(
        ps_pt,
        &mut ps_new_pt,
        f_x_ratio,
        f_y_ratio,
        f_x_offset,
        f_y_offset,
        f_current_scale,
    );

    Some(ps_new_pt)
}

/// Compute scaled vertical Bezier curve data from horizontal control points
/// (`puzzle_H_2_scale_curve_V`).
pub fn puzzle_h_2_scale_curve_v(
    i_width: i32,
    i_lines: i32,
    i_pts_nbr: u8,
    ps_pt: &[Point],
    i_shape_size: i32,
) -> Option<Vec<Point>> {
    let ps_bezier_scale_h = puzzle_scale_curve_h(i_lines, i_width, i_pts_nbr, ps_pt, i_shape_size)?;
    puzzle_curve_h_2_v(i_pts_nbr, &ps_bezier_scale_h)
}

/// Convert horizontal Bezier curve points to vertical orientation by swapping X and Y
/// (`puzzle_curve_H_2_V`).
pub fn puzzle_curve_h_2_v(i_pts_nbr: u8, ps_pt: &[Point]) -> Option<Vec<Point>> {
    transform_curve(i_pts_nbr, ps_pt, |p| Point {
        f_x: p.f_y,
        f_y: p.f_x,
    })
}

/// Negate the vertical (Y) coordinates of a horizontal Bezier curve
/// (`puzzle_curve_H_2_negative`).
pub fn puzzle_curve_h_2_negative(i_pts_nbr: u8, ps_pt: &[Point]) -> Option<Vec<Point>> {
    transform_curve(i_pts_nbr, ps_pt, |p| Point {
        f_x: p.f_x,
        f_y: -p.f_y,
    })
}

/// Negate the horizontal (X) coordinates of a vertical Bezier curve
/// (`puzzle_curve_V_2_negative`).
pub fn puzzle_curve_v_2_negative(i_pts_nbr: u8, ps_pt: &[Point]) -> Option<Vec<Point>> {
    transform_curve(i_pts_nbr, ps_pt, |p| Point {
        f_x: -p.f_x,
        f_y: p.f_y,
    })
}

static RNG_COUNTER: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);

#[inline]
fn next_u32(state: &mut u64) -> u32 {
    // SplitMix64 step providing well-distributed 32-bit pseudo-random outputs.
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 32) as u32
}

fn default_seed() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x517C_C1B7_2722_0A95);
    let seq = RNG_COUNTER.fetch_add(1, Ordering::Relaxed);
    nanos ^ seq.wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

/// Generate randomized jigsaw Bezier control points from a deterministic seed.
///
/// Mirrors `puzzle_rand_bezier` while allowing reproducible generation in pure Rust.
/// Returns `None` if `i_pts_nbr != 7`.
pub fn puzzle_rand_bezier_with_seed(i_pts_nbr: u8, seed: u64) -> Option<Vec<Point>> {
    if i_pts_nbr != 7 {
        return None;
    }

    let mut state = seed;
    let i_last_pt = 3 * (i_pts_nbr as usize - 1) + 1;
    let i_item = ((next_u32(&mut state) & 0xFFFF) as usize) % NB_PRIM;

    let mut ps_new_pt = vec![Point::default(); i_last_pt];

    if (next_u32(&mut state) & 1) == 1 {
        ps_new_pt.copy_from_slice(&PUZZLE_BEZIER_PRIMITIVES[i_item]);
    } else {
        for i in 0..i_last_pt {
            ps_new_pt[i] = PUZZLE_BEZIER_PRIMITIVES[i_item][i_last_pt - 1 - i];
        }
    }

    // Random shape size in [0.7, 1.0].
    let f_current_scale = 0.7_f32 + ((next_u32(&mut state) % 1001) as f32 / 1000.0_f32) * 0.3_f32;
    for i_p in 0..i_last_pt {
        if i_p > 1 && i_p < i_last_pt - 2 {
            ps_new_pt[i_p].f_x *= f_current_scale;
        }
        ps_new_pt[i_p].f_y *= f_current_scale;
    }

    // Random shape shift in [-0.1, 0.1].
    let f_offset = (((next_u32(&mut state) % 1001) as f32 / 1000.0_f32) - 0.5_f32) * 0.2_f32;
    for i in 1..(i_pts_nbr as usize - 1) {
        ps_new_pt[i * 3 - 1].f_x += f_offset;
        ps_new_pt[i * 3].f_x += f_offset;
        ps_new_pt[i * 3 + 1].f_x += f_offset;
    }

    Some(ps_new_pt)
}

/// Generate randomized jigsaw Bezier control points (`puzzle_rand_bezier`).
///
/// Returns `None` if `i_pts_nbr != 7`.
pub fn puzzle_rand_bezier(i_pts_nbr: u8) -> Option<Vec<Point>> {
    puzzle_rand_bezier_with_seed(i_pts_nbr, default_seed())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bezier_val_evaluates_endpoints_and_midpoint() {
        let seg = [
            Point::new(0.0, 0.0),
            Point::new(0.0, 1.0),
            Point::new(1.0, 1.0),
            Point::new(1.0, 0.0),
        ];

        let p0 = bezier_val(&seg, 0.0, 0);
        let p1 = bezier_val(&seg, 1.0, 0);
        let p_mid = bezier_val(&seg, 0.5, 0);

        assert!((p0.f_x - 0.0).abs() < 1e-6 && (p0.f_y - 0.0).abs() < 1e-6);
        assert!((p1.f_x - 1.0).abs() < 1e-6 && (p1.f_y - 0.0).abs() < 1e-6);
        assert!((p_mid.f_x - 0.5).abs() < 1e-6);
        assert!((p_mid.f_y - 0.75).abs() < 1e-6);
        assert!((bezier_val_x(&seg, 0.5, 0) - 0.5).abs() < 1e-6);
        assert!((bezier_val_y(&seg, 0.5, 0) - 0.75).abs() < 1e-6);
    }

    #[test]
    fn curve_orientation_and_negation_transforms() {
        let pts = &PUZZLE_BEZIER_PRIMITIVES[0];
        let v = puzzle_curve_h_2_v(7, pts).expect("valid H->V transform");
        assert_eq!(v.len(), PRIM_POINTS);
        assert_eq!(v[0], Point::new(0.0, -1.0));
        assert_eq!(v[9], Point::new(1.0, 0.0));

        let neg_h = puzzle_curve_h_2_negative(7, pts).expect("valid H->neg");
        assert_eq!(neg_h[9], Point::new(0.0, -1.0));

        let neg_v = puzzle_curve_v_2_negative(7, &v).expect("valid V->neg");
        assert_eq!(neg_v[9], Point::new(-1.0, 0.0));

        assert!(puzzle_curve_h_2_v(0, pts).is_none());
        assert!(puzzle_curve_h_2_v(7, &pts[..5]).is_none());
    }

    #[test]
    fn rand_bezier_requires_7_points_and_preserves_endpoints() {
        assert!(puzzle_rand_bezier_with_seed(6, 42).is_none());
        assert!(puzzle_rand_bezier_with_seed(8, 42).is_none());

        let curve = puzzle_rand_bezier_with_seed(7, 0x1234_5678_9ABC_DEF0)
            .expect("7-point random bezier should succeed");
        assert_eq!(curve.len(), PRIM_POINTS);
        assert_eq!(curve[0].f_x, -1.0);
        assert_eq!(curve[0].f_y, 0.0);
        assert_eq!(curve[18].f_x, 1.0);
        assert_eq!(curve[18].f_y, 0.0);

        let curve_same = puzzle_rand_bezier_with_seed(7, 0x1234_5678_9ABC_DEF0).unwrap();
        assert_eq!(curve, curve_same);
    }

    #[test]
    fn scale_curve_h_and_v_fit_within_sector_bounds() {
        let base = &PUZZLE_BEZIER_PRIMITIVES[0];
        let scaled_h = puzzle_scale_curve_h(100, 80, 7, base, 50)
            .expect("primitive 0 should fit 100x80");
        assert_eq!(scaled_h.len(), PRIM_POINTS);
        assert!((scaled_h[0].f_x - 0.0).abs() < 1e-5);
        assert!((scaled_h[18].f_x - 100.0).abs() < 1e-5);
        assert!(scaled_h[9].f_y > 0.0 && scaled_h[9].f_y <= 40.0);

        let scaled_v = puzzle_h_2_scale_curve_v(100, 80, 7, base, 50)
            .expect("H_2_scale_curve_V should succeed");
        assert_eq!(scaled_v.len(), PRIM_POINTS);
        assert!((scaled_v[0].f_y - 0.0).abs() < 1e-5);
        assert!((scaled_v[18].f_y - 80.0).abs() < 1e-5);
    }
}
