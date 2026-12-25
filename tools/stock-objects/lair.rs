//! What dresses a dragon's lair or a great beast's den: a clutch of scaled eggs in a hollow of
//! scorched stones, a dragon's whole skeleton laid out on the floor, a nest of heaped boulders and
//! charred branches, gold spilled across the floor with goblets, a crown, a shield and swords half
//! sunk in it, bitten and crushed armour, a heap of burnt shields and broken spears, shed scales,
//! rock raked by great claws, a fallen horn, a chain anchor with its chain snapped, and a puddle
//! of gold melted and cooled again.
//!
//! The eggs and scales put scale and scale light first, so a placement can give its dragon
//! another colour.

use crate::kit::*;
use crate::remains::{bone, skull};
use std::f64::consts::{PI, TAU};
use wanderdelve_render::objects::tubes::Tube;

const NAME: &str = "lair";

/// The dark of an eye socket or a nostril.
const SOCKET: Paint = Paint::Fixed("#3a2e26");
/// A ruby set in a crown.
const RUBY: Paint = Paint::Fixed("#c83a50");

pub fn build() -> Vec<Made> {
    let mut all = vec![];
    for m in set(NAME, "egg clutch", 3, egg_clutch) {
        all.push(
            m.first(&[Paint::Scale, Paint::ScaleLight, Paint::Rock])
                .tagged(&["egg", "nest", "dragon", "lair"]),
        );
    }
    all.push(
        dragon_skeleton()
            .see_through()
            .tagged(&["bones", "skeleton", "remains", "dragon", "lair"]),
    );
    for m in set(NAME, "stone nest", 2, stone_nest) {
        all.push(
            m.first(&[Paint::Rock, Paint::Char, Paint::Ash])
                .low_blocking()
                .tagged(&["nest", "rock", "dragon", "lair"]),
        );
    }
    for (k, m) in set(NAME, "hoard spill", 3, hoard_spill).into_iter().enumerate() {
        let m = m
            .first(&[Paint::Gold, Paint::Bronze, Paint::Steel])
            .tagged(&["treasure", "gold", "hoard", "dragon", "lair"]);
        all.push(if k < 2 {
            m.walk_through().see_through()
        } else {
            m.low_blocking()
        });
    }
    for m in set(NAME, "gnawed armour", 2, gnawed_armour) {
        all.push(
            m.first(&[Paint::Steel, Paint::Worn, Paint::Bone])
                .walk_through()
                .see_through()
                .tagged(&["armour", "bones", "remains", "lair"]),
        );
    }
    all.push(
        scorched_shields()
            .low_blocking()
            .tagged(&["shields", "spears", "burnt", "dragon", "lair"]),
    );
    for m in set(NAME, "shed scales", 2, shed_scales) {
        all.push(
            m.first(&[Paint::Scale, Paint::ScaleLight])
                .walk_through()
                .see_through()
                .tagged(&["scales", "dragon", "lair"]),
        );
    }
    let raked = set(NAME, "claw-raked rock", 2, claw_raked_rock);
    for (k, m) in raked.into_iter().enumerate() {
        // Fresh-cut stone first: a hole's cut faces take the palette's first colour, so the
        // gouges show pale against the weathered rock.
        let m = m.first(&[Paint::LightStone, Paint::Rock]);
        all.push(if k == 0 {
            m.tagged(&["rock", "claw marks", "boulder", "lair"])
        } else {
            m.tagged(&["rock", "claw marks", "wall", "built-in", "lair"])
        });
    }
    all.push(
        great_horn()
            .low_blocking()
            .tagged(&["horn", "bones", "remains", "lair"]),
    );
    all.push(chain_anchor().tagged(&["chain", "iron", "stone", "built-in", "lair"]));
    all.push(
        melted_gold()
            .walk_through()
            .see_through()
            .tagged(&["gold", "treasure", "burnt", "floor", "dragon", "lair"]),
    );
    all
}

/// The top half of a sphere, its flat floor at the bottom of its box.
fn dome(size: [f64; 3], at: [f64; 3], paint: Paint) -> Piece {
    Piece::new("dome", size, at, paint)
}

/// A point `r` from the middle at angle `a` degrees.
fn round(r: f64, a: f64) -> [f64; 2] {
    let a = a.to_radians();
    [r * a.cos(), r * a.sin()]
}

fn norm([x, y, z]: [f64; 3]) -> [f64; 3] {
    let l = (x * x + y * y + z * z).sqrt().max(1e-9);
    [x / l, y / l, z / l]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The roll that tips an upright piece's axis to point along `[dx, dy]` in the x-y plane.
fn roll_to(dx: f64, dy: f64) -> f64 {
    (-dx).atan2(dy).to_degrees()
}

/// The clutches: how many eggs each holds.
const CLUTCHES: [usize; 3] = [3, 5, 8];

/// Dragon eggs in a hollow of scorched stones: each egg a smooth shell with faceted scales
/// standing out of it, leaning out a little, on a bed of ash in a ring of blackened rock. The
/// biggest clutch has one egg hatched, its bottom half full of the wet of it, its top lying by.
fn egg_clutch(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = CLUTCHES[k - 1];
    let hollow = [1.9, 2.6, 3.4][k - 1];
    let mut pieces = vec![
        post(hollow * 2. + 3., 0.1, [0., 0.05, 0.], Paint::Char),
        post(hollow * 2., 0.1, [0., 0.1, 0.], Paint::Ash),
    ];
    let stones = [7, 9, 9][k - 1];
    for i in 0..stones {
        let a = i as f64 / stones as f64 * 360. + s.next(-12., 12.);
        let [x, z] = round(hollow + 0.7 + s.next(-0.2, 0.3), a);
        let w = s.next(1.5, 2.3);
        let h = w * s.next(0.55, 0.8);
        pieces.push(
            dodecahedron([w, h, w * s.next(0.75, 1.)], [x, h * 0.35, z], Paint::Rock).turned([
                s.next(0., 360.),
                s.next(-10., 10.),
                s.next(-10., 10.),
            ]),
        );
    }
    let ring = [0.8, 1.45, 2.15][k - 1];
    for i in 0..n {
        let middle = n >= 5 && i == 0;
        let on_ring = if n >= 5 { n - 1 } else { n };
        let a = i as f64 / on_ring as f64 * 360. + s.next(-10., 10.) + 20.;
        let [x, z] = if middle { [0., 0.] } else { round(ring, a) };
        let h = s.next(2.5, 3.1) * if middle { 1.1 } else { 1. };
        let w = h * 0.68;
        let lean = if middle { 0. } else { s.next(6., 14.) };
        if k == 3 && i == n - 1 {
            pieces.extend(hatched_egg(s, [x, z], w, h, a));
            continue;
        }
        let at = [x, h * 0.47 + 0.1, z];
        let turn = [-a, 0., -lean];
        pieces.push(sphere([w, h, w], at, Paint::Scale).turned(turn));
        pieces.push(
            dodecahedron([w * 1.05, h * 0.9, w * 1.05], at, Paint::ScaleLight).turned([
                s.next(0., 360.),
                0.,
                -lean,
            ]),
        );
    }
    pieces
}

/// A hatched egg at `[x, z]`, `w` wide and `h` tall: its bottom half upturned and full of the
/// wet left in it, shards of shell standing round its rim, its top lying beside it.
fn hatched_egg(s: &mut Steady, [x, z]: [f64; 2], w: f64, h: f64, a: f64) -> Vec<Piece> {
    let low = h * 0.45;
    let mut pieces = vec![
        dome([w, low, w], [x, low / 2. + 0.1, z], Paint::Scale).turned([0., 0., 180.]),
        dome([w * 0.8, 0.2, w * 0.8], [x, low + 0.1, z], Paint::Sac),
    ];
    for i in 0..3 {
        let b = i as f64 * 120. + s.next(-20., 20.);
        let [dx, dz] = round(w * 0.42, b);
        pieces.push(
            pyramid([0.5, 0.8, 0.2], [x + dx, low + 0.4, z + dz], Paint::ScaleLight).turned([
                -b + 90.,
                0.,
                s.next(-12., 12.),
            ]),
        );
    }
    let [ox, oz] = round(w * 0.95, a + 70.);
    pieces.push(dome([w, h * 0.5, w], [x + ox, w / 2. + 0.1, z + oz], Paint::Scale).turned([-a, 0., 100.]));
    pieces
}

/// The spine's line, head at +x: [x, y, z, radius], from the tail's tip to the back of the skull.
const SPINE: [[f64; 4]; 10] = [
    [-22., 0.2, 6.5, 0.1],
    [-18., 0.3, 4.6, 0.22],
    [-13., 0.45, 1.8, 0.35],
    [-8., 0.6, 0.2, 0.45],
    [-3., 0.75, 0., 0.5],
    [3., 0.8, 0., 0.55],
    [9., 0.8, 0., 0.55],
    [12., 0.9, 0.8, 0.48],
    [14.5, 1.2, -0.4, 0.42],
    [16.4, 1.5, -0.8, 0.38],
];

/// Where the spine runs at `x`, and how thick it is there.
fn spine_at(x: f64) -> [f64; 4] {
    for pair in SPINE.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if x <= b[0] {
            let f = ((x - a[0]) / (b[0] - a[0])).clamp(0., 1.);
            return [0, 1, 2, 3].map(|i| a[i] + (b[i] - a[i]) * f);
        }
    }
    SPINE[SPINE.len() - 1]
}

/// A dragon's skeleton lying on its back, about 40 ft from snout to tail: a long skull with horns
/// sweeping back and its jaw dropped, a spine knobbed with vertebrae curving into a whip of a
/// tail, ribs arching up over the chest, the pelvis, legs flung out with their claws, and the long
/// bones of both wings spread on the floor like fans.
fn dragon_skeleton() -> Made {
    let mut pieces = vec![tubes(&[tube(SPINE.to_vec())], Paint::Bone, Section::POLE)];
    for k in 0..9 {
        let x = -16. + k as f64 * 3.4;
        let [_, y, z, r] = spine_at(x);
        let d = (r * 2.4).max(0.5);
        pieces.push(
            dodecahedron([d * 0.9, d * 1.1, d * 1.3], [x, y + r * 0.3, z], Paint::Bone).turned([
                0.,
                0.,
                wob(k as f64) * 10.,
            ]),
        );
    }
    let mut ribs = vec![];
    for (k, high) in [5., 6.2, 7., 7.2, 6.6, 5.4, 4.].into_iter().enumerate() {
        let x = -1. + k as f64 * 1.7;
        let w = high * 0.5;
        for side in [-1., 1.] {
            ribs.push(tube(vec![
                [x, 0.9, side * 0.4, 0.26],
                [x - 0.2, high * 0.4, side * w * 1.05, 0.24],
                [x - 0.4, high * 0.8, side * w * 0.85, 0.2],
                [x - 0.5, high - 0.15, side * w * 0.4, 0.14],
            ]));
        }
    }
    pieces.push(tubes(&ribs, Paint::Bone, Section::POLE));
    pieces.push(dodecahedron([3.4, 1.4, 4.4], [-5., 0.6, 0.], Paint::Bone).turned([8., 0., 0.]));
    for side in [-1., 1.] {
        pieces.push(wedge([2.8, 0.5, 1.8], [10., 0.3, side * 2.6], Paint::Bone).turned([side * 20., 0., 0.]));
    }
    // Legs: hip or shoulder, knee or elbow, foot; three claws off each foot.
    let mut legs = vec![];
    for side in [-1., 1.] {
        for [hx, kx, kz, fx, fz, r] in [
            [10., 12.5, 5., 14.5, 6.5, 0.32],
            [-5., -2.5, 5.8, -6.5, 7.5, 0.38],
        ] {
            let foot = [fx, 0.25, side * fz, r * 0.7];
            legs.push(tube(vec![
                [hx, 0.6, side * 2., r],
                [kx, 0.35, side * kz, r * 0.85],
                foot,
            ]));
            for c in [-1., 0., 1.] {
                let [dx, dz] = round(1.4, c * 30. + if fx > kx { 20. } else { 160. });
                legs.push(tube(vec![
                    foot,
                    [fx + dx * 0.6, 0.25, side * (fz + dz * 0.6), 0.14],
                    [fx + dx, 0.12, side * (fz + dz), 0.05],
                ]));
            }
        }
    }
    pieces.push(tubes(&legs, Paint::Bone, Section::POLE));
    // Wings: the arm out to the elbow, forward to the wrist, four long fingers fanning back.
    let mut wings = vec![];
    for side in [-1., 1.] {
        let wrist = [11.5, 0.3, side * 12., 0.24];
        wings.push(tube(vec![
            [9.5, 0.7, side * 2.6, 0.4],
            [6., 0.4, side * 7.5, 0.34],
            wrist,
        ]));
        for [x, z] in [[6., 19.], [1., 18.5], [-3.5, 15.5], [-6., 10.5]] {
            let mid = [
                (wrist[0] + x) / 2.,
                0.25,
                side * (12. + z) / 2. + side * 0.6,
                0.16,
            ];
            wings.push(tube(vec![wrist, mid, [x, 0.12, side * z, 0.07]]));
        }
        wings.push(tube(vec![wrist, [13.2, 0.2, side * 12.4, 0.06]]));
    }
    pieces.push(tubes(&wings, Paint::Bone, Section::POLE));
    // The skull, its snout to +x, lying on its jaw.
    pieces.extend([
        sphere([3.8, 2.6, 3.2], [18.2, 1.4, -0.8], Paint::Bone),
        sphere([5., 1.5, 2.3], [21., 1.1, -0.8], Paint::Bone).turned([0., 0., -6.]),
        cuboid([4.8, 0.5, 2.2], [20.4, 0.25, -0.6], Paint::Bone).turned([-8., 0., 0.]),
        sphere([1.2, 0.9, 0.5], [19.2, 1.9, 0.6], SOCKET),
        sphere([1.2, 0.9, 0.5], [19.2, 1.9, -2.2], SOCKET),
        sphere([0.5, 0.35, 0.9], [23.2, 1.45, -0.8], SOCKET),
    ]);
    let mut horns = vec![];
    for side in [-1., 1.] {
        let z = -0.8 + side * 1.1;
        horns.push(tube(vec![
            [17.4, 2.4, z, 0.45],
            [15.6, 3.3, z + side * 0.7, 0.36],
            [13.8, 3.7, z + side * 1.3, 0.22],
            [12.4, 3.5, z + side * 1.5, 0.06],
        ]));
    }
    let mut teeth = vec![];
    for i in 0..5 {
        let x = 19.6 + i as f64 * 0.75;
        for side in [-1., 1.] {
            let z = -0.8 + side * (0.95 - i as f64 * 0.08);
            teeth.push(tube(vec![[x, 0.95, z, 0.14], [x + 0.05, 0.45, z, 0.03]]));
        }
    }
    horns.extend(teeth);
    pieces.push(tubes(&horns, Paint::Antler, Section::POLE));
    made("dragon skeleton", pieces).first(&[Paint::Bone, Paint::Antler])
}

/// A nest of heaped boulders and charred branches `d` across: blackened ground and ash inside,
/// a ring of rocks with more heaped on them, burnt branches laid round it, a few bones left in it.
fn stone_nest(s: &mut Steady, k: usize) -> Vec<Piece> {
    let d = [12., 20.][k - 1];
    let r = d / 2. - 1.4;
    let big = [2.6, 3.6][k - 1];
    let mut pieces = vec![
        post(d + 1., 0.1, [0., 0.05, 0.], Paint::Char),
        post(d * 0.65, 0.1, [0., 0.1, 0.], Paint::Ash),
    ];
    let n = [9, 14][k - 1];
    for i in 0..n {
        let a = i as f64 / n as f64 * 360. + s.next(-8., 8.);
        let [x, z] = round(r + s.next(-0.4, 0.4), a);
        let w = big * s.next(0.75, 1.15);
        let h = w * s.next(0.6, 0.8);
        pieces.push(
            dodecahedron([w, h, w * s.next(0.8, 1.)], [x, h * 0.38, z], Paint::Rock)
                .turned([s.next(0., 360.), s.next(-10., 10.), s.next(-10., 10.)])
                .wearing(Material::Rock, 3.),
        );
    }
    for i in 0..[3, 5][k - 1] {
        let a = (i as f64 + 0.5) / [3., 5.][k - 1] * 360. + s.next(-15., 15.);
        let [x, z] = round(r + s.next(-0.2, 0.3), a);
        let w = big * s.next(0.6, 0.85);
        pieces.push(
            dodecahedron([w, w * 0.7, w], [x, big * 0.55 + w * 0.2, z], Paint::Rock).turned([
                s.next(0., 360.),
                s.next(-15., 15.),
                0.,
            ]),
        );
    }
    let mut branches = vec![];
    for i in 0..[8usize, 12][k - 1] {
        let a = i as f64 / [8., 12.][k - 1] * 360. + s.next(-15., 15.);
        let sweep = s.next(30., 55.) * 12. / d;
        let rr = r + s.next(-1.2, 0.8);
        let y0 = s.next(0.5, big * 0.6);
        let y1 = s.next(0.3, big * 0.75);
        let [x0, z0] = round(rr, a);
        let [x1, z1] = round(rr + s.next(-1., 1.), a + sweep);
        let t = s.next(0.16, 0.26);
        branches.push(tube(wavering(
            [x0, y0, z0],
            [x1, y1, z1],
            3,
            0.3,
            t,
            i as f64 * 7.,
        )));
        if i.is_multiple_of(3) {
            let [mx, mz] = round(rr, a + sweep * 0.5);
            let [ex, ez] = round(rr + 1.4, a + sweep * 0.7);
            branches.push(tube(vec![
                [mx, (y0 + y1) / 2., mz, t * 0.7],
                [ex, y1 + 0.4, ez, t * 0.4],
            ]));
        }
    }
    pieces.push(tubes(&branches, Paint::Char, Section::POLE));
    for i in 0..2 {
        let [x, z] = round(s.next(0.8, r * 0.5), s.next(0., 360.));
        pieces.extend(bone(
            s.next(1.8, 2.8),
            0.24,
            [x, 0.25, z],
            s.next(0., 180.) + i as f64,
        ));
    }
    pieces
}

/// A coin lying `tilt` degrees off flat at `at`, turned `yaw`.
fn coin(at: [f64; 3], yaw: f64, tilt: f64, paint: Paint) -> Piece {
    post(0.45, 0.1, at, paint).turned([yaw, 0., tilt])
}

/// A goblet standing at `[x, y, z]`, `y` the foot: its foot, stem and flared cup.
fn goblet([x, y, z]: [f64; 3], paint: Paint) -> Vec<Piece> {
    vec![
        post(0.5, 0.1, [x, y + 0.05, z], paint),
        post(0.14, 0.45, [x, y + 0.3, z], paint),
        post(0.45, 0.55, [x, y + 0.8, z], paint).tapered(1.4),
    ]
}

/// A sword stuck in at `[x, y, z]`, `y` where it goes in, leaning `roll` degrees: blade, guard,
/// grip and pommel, a third of its blade under.
fn stuck_sword([x, y, z]: [f64; 3], roll: f64) -> Vec<Piece> {
    let (s, c) = roll.to_radians().sin_cos();
    let along = |d: f64| [x - s * d, y + c * d, z];
    vec![
        cuboid([0.28, 3.2, 0.1], along(0.6), Paint::Steel).turned([0., 0., roll]),
        cuboid([0.16, 0.16, 1.0], along(2.25), Paint::Worn).turned([0., 0., roll]),
        post(0.14, 0.7, along(2.65), Paint::Leather).turned([0., 0., roll]),
        sphere([0.24, 0.22, 0.24], along(3.05), Paint::Gold),
    ]
}

/// The spills: how far each spreads.
const SPILLS: [f64; 3] = [6., 10., 16.];

/// Gold spilled across the floor `d` across: a low drift of coins with lumps heaped on it, coins
/// lying loose on its slopes and round its edge, a goblet sunk in it, and in the bigger ones a
/// crown, a painted shield and swords half sunk.
fn hoard_spill(s: &mut Steady, k: usize) -> Vec<Piece> {
    let d = SPILLS[k - 1];
    let h = [0.9, 1.4, 2.2][k - 1];
    let depth = d * 0.8;
    let mut pieces = vec![sphere([d, h, depth], [0., 0., 0.], Paint::Gold)];
    let surface = |x: f64, z: f64| {
        let f = (2. * x / d).powi(2) + (2. * z / depth).powi(2);
        h / 2. * (1. - f).max(0.).sqrt()
    };
    if k >= 2 {
        pieces.push(sphere(
            [d * 0.45, h * 0.9, d * 0.38],
            [d * 0.12, h * 0.25, -d * 0.08],
            Paint::Gold,
        ));
    }
    if k == 3 {
        pieces.push(sphere(
            [d * 0.3, h * 0.7, d * 0.28],
            [-d * 0.22, h * 0.15, d * 0.12],
            Paint::Gold,
        ));
    }
    let coins: usize = [8, 9, 8][k - 1];
    for i in 0..coins {
        let a = s.next(0., TAU);
        let f = s.next(0.3, 1.15);
        let [x, z] = [a.cos() * f * d / 2., a.sin() * f * depth / 2.];
        let y = surface(x, z) + 0.05;
        let paint = if i.is_multiple_of(3) {
            Paint::Bronze
        } else {
            Paint::Gold
        };
        pieces.push(coin([x, y, z], s.next(0., 360.), s.next(0., 25.), paint));
    }
    let gx = -d * 0.18;
    pieces.extend(goblet([gx, surface(gx, d * 0.1) - 0.25, d * 0.1], Paint::Gold));
    if k >= 2 {
        let [cx, cz] = [d * 0.2, d * 0.18];
        let y = surface(cx, cz) - 0.12;
        pieces.push(post(1., 0.35, [cx, y + 0.17, cz], Paint::Gold));
        let points = (0..6)
            .map(|i| {
                let (sn, c) = (i as f64 * TAU / 6.).sin_cos();
                tube(vec![
                    [cx + c * 0.45, y + 0.3, cz + sn * 0.45, 0.12],
                    [cx + c * 0.48, y + 0.75, cz + sn * 0.48, 0.04],
                ])
            })
            .collect::<Vec<_>>();
        pieces.push(tubes(&points, Paint::Gold, Section::POLE));
        pieces.push(sphere([0.22, 0.2, 0.14], [cx - 0.5, y + 0.18, cz], RUBY));
        // A painted shield half sunk, leaning back: its face, an iron rim behind, a boss.
        let sx = -d * 0.05;
        let sz = -depth * 0.3;
        let y = surface(sx, sz) + 0.3;
        let roll = 62.;
        pieces.push(post(2.4, 0.18, [sx, y, sz], Paint::Red).turned([0., 0., roll]));
        pieces.push(post(2.65, 0.1, [sx, y, sz], Paint::Worn).turned([0., 0., roll]));
        pieces.push(sphere([0.6, 0.6, 0.6], [sx, y, sz], Paint::Steel));
    }
    let swords: &[[f64; 3]] = match k {
        1 => &[[d * 0.22, -d * 0.12, -24.]],
        2 => &[[-d * 0.3, -d * 0.05, 18.]],
        _ => &[[-d * 0.32, -d * 0.1, 20.], [d * 0.3, d * 0.02, -28.]],
    };
    for &[x, z, roll] in swords {
        pieces.extend(stuck_sword([x, surface(x, z), z], roll));
    }
    pieces
}

/// A notch bitten out of an edge, a hole as big as a tooth.
fn bite(at: [f64; 3]) -> Piece {
    cuboid([0.35, 1.2, 0.35], at, Paint::Steel)
        .turned([45., 0., 0.])
        .hole()
}

/// A helmet lying on its side at `[x, z]`, crushed flatter, its face to `yaw`: the bowl, a rim,
/// and the dark slot of its visor.
fn crushed_helmet([x, z]: [f64; 2], yaw: f64) -> Vec<Piece> {
    let (s, c) = yaw.to_radians().sin_cos();
    vec![
        Piece::new("cylinder", [1.15, 1.2, 0.85], [x, 0.5, z], Paint::Steel)
            .tapered(0.75)
            .turned([yaw, 0., 85.]),
        post(1.25, 0.16, [x + c * 0.55, 0.52, z - s * 0.55], Paint::Worn).turned([yaw, 0., 85.]),
        cuboid(
            [0.2, 0.12, 0.7],
            [x + c * 0.1, 0.92, z - s * 0.1],
            Paint::Stitching,
        )
        .turned([yaw, 0., 0.]),
    ]
}

/// Bitten plate armour: 1, a breastplate crushed and holed by teeth beside its fallen helmet and
/// a couple of bones; 2, a whole knight crumpled where it fell, limbs bent wrong, one leg bitten
/// off at the knee, its broken sword by it.
fn gnawed_armour(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut pieces = vec![
        dome([1.9, 0.75, 2.1], [0., 0.38, 0.], Paint::Steel).turned([10., 8., 12.]),
        cuboid([1.7, 0.22, 0.5], [-1.15, 0.12, 0.1], Paint::Worn).turned([12., 0., 6.]),
    ];
    if k == 1 {
        pieces.extend([
            Piece::new("cylinder", [2.8, 0.1, 2.2], [0.2, 0.03, 0.3], Paint::Blood),
            dome([1.1, 0.5, 1.0], [0.4, 0.25, -1.5], Paint::Worn).turned([30., 0., 14.]),
            bite([0.75, 0.45, -0.55]),
            bite([0.7, 0.45, 0.5]),
            sphere([0.2, 0.14, 0.2], [0.2, 0.74, 0.3], Paint::Stitching),
            sphere([0.2, 0.14, 0.2], [-0.25, 0.7, -0.35], Paint::Stitching),
        ]);
        pieces.extend(crushed_helmet([1.9, 1.2], 200.));
        pieces.extend(bone(1.6, 0.16, [-1.3, 0.1, 1.3], 35.));
        pieces.extend(bone(1.2, 0.14, [-0.6, 0.1, -1.7], 110. + s.next(-10., 10.)));
        return pieces;
    }
    pieces.extend([
        Piece::new("cylinder", [4.2, 0.1, 3.], [-0.6, 0.03, 0.3], Paint::Blood),
        bite([0.72, 0.45, -0.6]),
        sphere([0.2, 0.14, 0.2], [0.1, 0.75, 0.4], Paint::Stitching),
        sphere([0.2, 0.14, 0.2], [-0.3, 0.72, -0.3], Paint::Stitching),
    ]);
    pieces.extend(skull(0.7, [1.35, 0.4, 0.1], -80.));
    pieces.extend(crushed_helmet([2.5, 1.6], 150.));
    let shoulder_r = [0.7, 0.45, 0.95];
    let shoulder_l = [0.75, 0.45, -0.95];
    let elbow_r = [0.3, 0.3, 2.1];
    let elbow_l = [1.7, 0.4, -1.9];
    let hand_r = [-0.9, 0.25, 2.5];
    let hand_l = [0.8, 0.25, -2.7];
    let hip_r = [-1.4, 0.35, 0.5];
    let knee_r = [-3., 0.35, 1.2];
    let foot_r = [-4.6, 0.3, 0.7];
    let hip_l = [-1.4, 0.35, -0.5];
    let knee_l = [-2.8, 0.35, -1.2];
    let with_r = |p: [f64; 3], r: f64| [p[0], p[1], p[2], r];
    let limbs = vec![
        tube(vec![
            with_r(shoulder_r, 0.28),
            with_r(elbow_r, 0.26),
            with_r(hand_r, 0.22),
        ]),
        tube(vec![
            with_r(shoulder_l, 0.28),
            with_r(elbow_l, 0.26),
            with_r(hand_l, 0.22),
        ]),
        tube(vec![
            with_r(hip_r, 0.34),
            with_r(knee_r, 0.32),
            with_r(foot_r, 0.26),
        ]),
        tube(vec![with_r(hip_l, 0.34), with_r(knee_l, 0.3)]),
    ];
    pieces.push(tubes(&limbs, Paint::Steel, Section::POLE));
    for p in [elbow_r, elbow_l, knee_r] {
        pieces.push(sphere([0.6, 0.55, 0.6], p, Paint::Worn));
    }
    for p in [hand_r, hand_l] {
        pieces.push(sphere([0.5, 0.4, 0.55], p, Paint::Worn));
    }
    pieces.push(cuboid([0.9, 0.5, 0.5], [-4.95, 0.25, 0.65], Paint::Worn).turned([-15., 0., 0.]));
    // The bitten-off leg: bone out of the knee, its greave lying apart.
    pieces.extend(bone(1.3, 0.17, [-3.45, 0.32, -1.5], 25.));
    pieces.push(rod(0.6, 1.6, [-4.4, 0.3, -2.8], Paint::Steel, -40., 0.));
    // The broken sword: the hilt end with its stub of blade, and the tip lying apart.
    pieces.extend([
        cuboid([1.4, 0.1, 0.26], [-0.4, 0.06, -2.9], Paint::Steel).turned([20., 0., 0.]),
        cuboid([0.16, 0.14, 0.95], [0.35, 0.08, -3.15], Paint::Worn).turned([20., 0., 0.]),
        cuboid([1.2, 0.1, 0.24], [-2.4, 0.06, -3.6], Paint::Steel).turned([-10., 0., 0.]),
    ]);
    pieces
}

/// A heap of burnt shields and broken spears: round shields leaning on each other, their faces
/// charred black and their rims scorched, two melted and slumped over the rest with their metal
/// run in a puddle at the foot, spear shafts burnt through and two heads still on.
fn scorched_shields() -> Made {
    let s = &mut Steady::named("lair/scorched shields");
    let mut pieces = vec![post(7., 0.1, [0., 0.05, 0.], Paint::Ash)];
    for i in 0..7 {
        let a = i as f64 / 6. * 360. + s.next(-15., 15.);
        let flat = i >= 5;
        let [x, z] = if flat { round(1.8, a) } else { round(1.1, a) };
        let d = s.next(2.4, 3.0);
        let (y, tilt) = if flat {
            (0.18, s.next(0., 8.))
        } else {
            (d * 0.45, s.next(50., 72.))
        };
        let turn = [-a + 90., 0., tilt];
        pieces.push(post(d, 0.16, [x, y, z], Paint::Char).turned(turn));
        pieces.push(post(d + 0.25, 0.1, [x, y, z], Paint::Rusty).turned(turn));
        pieces.push(sphere([0.5, 0.5, 0.5], [x, y, z], Paint::Worn));
    }
    pieces.extend([
        sphere([3., 0.4, 2.4], [0.2, 2.2, 0.3], Paint::Char).turned([30., 0., 18.]),
        sphere([2.6, 0.35, 2.2], [-0.6, 1.6, -0.8], Paint::Char).turned([-40., 10., -24.]),
        dome([1.6, 0.14, 1.2], [1.9, 0.12, -1.6], Paint::Worn),
    ]);
    let spears = [
        ([-3.2, 0.1, 0.9], [2.4, 3.4, 0.9], true),
        ([3.4, 0.1, -0.4], [-1.6, 3.0, -0.4], true),
        ([-2.4, 0.1, -1.8], [0.6, 2.2, -1.8], false),
        ([2.6, 0.1, 2.2], [0.2, 1.6, 2.2], false),
    ];
    let mut shafts = vec![];
    for (from, to, headed) in spears {
        shafts.push(tube(wavering(from, to, 2, 0.05, 0.1, from[0])));
        if headed {
            let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
            let l = dx.hypot(dy);
            let at = [to[0] + dx / l * 0.45, to[1] + dy / l * 0.45, to[2]];
            pieces.push(cone([0.32, 0.9, 0.2], at, Paint::Worn).turned([0., 0., roll_to(dx, dy)]));
        }
    }
    pieces.push(tubes(&shafts, Paint::Char, Section::POLE));
    made("scorched shields", pieces).first(&[Paint::Char, Paint::Rusty, Paint::Worn])
}

/// Big scales shed on the floor: curved plates as broad as a shield, each with a lighter keel
/// down it, scattered and overlapping, and in the bigger scatter one on edge against another.
fn shed_scales(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [6, 11][k - 1];
    let reach = [3., 5.][k - 1];
    let mut pieces = vec![];
    for i in 0..n {
        let a = s.next(0., TAU);
        let out = reach * s.next(0.1, 1.).sqrt();
        let [x, z] = [a.cos() * out, a.sin() * out];
        let w = s.next(1.4, 2.4);
        let yaw = s.next(0., 360.);
        let y = 0.02 + (i % 3) as f64 * 0.04;
        if k == 2 && i == n - 1 {
            pieces.push(dome([w, 0.32, w * 0.8], [x, w * 0.4, z], Paint::Scale).turned([yaw, 0., 65.]));
            continue;
        }
        pieces.push(dome([w, 0.3, w * 0.8], [x, y + 0.15, z], Paint::Scale).turned([yaw, 0., 0.]));
        pieces.push(cuboid([w * 0.75, 0.12, 0.2], [x, y + 0.27, z], Paint::ScaleLight).turned([yaw, 0., 0.]));
    }
    pieces
}

/// A gouge raked across rock: a long thin hole.
fn gouge(size: [f64; 3], at: [f64; 3], pitch: f64) -> Piece {
    cuboid(size, at, Paint::LightStone).turned([0., pitch, 0.]).hole()
}

/// Rock raked by great claws, four deep gouges side by side: 1, a boulder gouged on its west
/// face; 2, a slab of wall face standing out from the wall at x = 0, gouged across its front.
/// Fresh chips lie at the foot of both.
fn claw_raked_rock(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    if k == 1 {
        pieces.push(dodecahedron([7., 5.6, 6.4], [0., 2.5, 0.], Paint::Rock).wearing(Material::Rock, 3.));
        pieces.push(
            dodecahedron([3., 2.2, 2.8], [1.6, 0.8, 3.], Paint::Rock)
                .turned([30., 0., 0.])
                .wearing(Material::Rock, 3.),
        );
        for i in 0..4 {
            let z = -1.5 + i as f64 * 0.95;
            pieces.push(gouge([1.6, 4.2, 0.45], [-3.3, 2.7 + i as f64 * 0.15, z], 28.));
        }
        for i in 0..4 {
            let [x, z] = [-4. - s.next(0., 1.2), s.next(-2., 2.) + i as f64 * 0.2];
            let w = s.next(0.4, 0.8);
            pieces.push(
                dodecahedron([w, w * 0.6, w], [x, w * 0.25, z], Paint::LightStone).turned([
                    s.next(0., 360.),
                    0.,
                    0.,
                ]),
            );
        }
        return pieces;
    }
    pieces.push(cuboid([2., 11., 12.], [1., 5.5, 0.], Paint::Rock).wearing(Material::Rock, 4.));
    for [z, y, w, h] in [[-4.8, 2., 3.4, 4.], [4.6, 8.2, 3.6, 5.], [4.2, 1.6, 3., 3.2]] {
        pieces.push(
            dodecahedron([2.6, h, w], [1.6, y, z], Paint::Rock)
                .turned([s.next(0., 360.), 0., 0.])
                .wearing(Material::Rock, 3.),
        );
    }
    pieces.push(cuboid([2.4, 0.6, 12.4], [1.2, 11.2, 0.], Paint::Rock).turned([0., 2., 3.]));
    for i in 0..4 {
        let z = -1.8 + i as f64 * 1.0;
        pieces.push(gouge([1.2, 6.5, 0.6], [2.1, 6.2 - i as f64 * 0.2, z], -24.));
    }
    for i in 0..5 {
        let [x, z] = [2.6 + s.next(0., 1.6), s.next(-2.5, 1.5) + i as f64 * 0.3];
        let w = s.next(0.4, 0.9);
        pieces.push(
            dodecahedron([w, w * 0.6, w], [x, w * 0.25, z], Paint::LightStone).turned([
                s.next(0., 360.),
                0.,
                0.,
            ]),
        );
    }
    pieces
}

/// A great horn lying on the floor, about 10 ft along its curve: a thick broken root, the horn
/// tapering and curling, its tip lifted off the floor, ridged rings round its thick end.
fn great_horn() -> Made {
    let n = 10;
    let bend = 6.;
    let radius = |t: f64| 0.85 * (1. - t) + 0.06;
    let point = |t: f64| {
        let a = t * 100f64.to_radians();
        let r = radius(t);
        [
            bend * a.sin() - 3.,
            r + t.powi(3) * 1.4,
            bend * (1. - a.cos()) - 2.5,
            r,
        ]
    };
    let line: Vec<[f64; 4]> = (0..=n).map(|i| point(i as f64 / n as f64)).collect();
    let mut rings = vec![];
    for i in 0..6usize {
        let t = 0.06 + i as f64 * 0.085;
        let [x0, y0, z0, r0] = point(t);
        let [x1, y1, z1, _] = point(t + 0.025);
        rings.push(tube(vec![[x0, y0, z0, r0 + 0.08], [x1, y1, z1, r0 + 0.06]]));
    }
    let [rx, ry, rz, rr] = point(0.);
    let pieces = vec![
        tubes(&[tube(line)], Paint::Antler, Section::POLE),
        tubes(&rings, Paint::Bone, Section::POLE),
        dodecahedron([rr * 1.8, rr * 2.1, rr * 2.2], [rx - 0.2, ry, rz], Paint::Bone).turned([0., 0., 15.]),
        sphere([rr * 1.2, rr * 1.2, rr * 1.4], [rx - 0.75, ry, rz], SOCKET),
        dodecahedron([0.5, 0.3, 0.5], [rx - 1.1, 0.15, rz + 0.9], Paint::Bone),
        dodecahedron([0.4, 0.25, 0.4], [rx - 0.6, 0.12, rz - 1.1], Paint::Bone),
    ];
    made("great horn", pieces).first(&[Paint::Antler, Paint::Bone])
}

/// A chain link `long` long centred at `at`, running along `dir`, lying flat or standing on
/// edge; open, only part of it drawn, when broken.
fn link(at: [f64; 3], dir: [f64; 3], long: f64, upright: bool, t: f64, broken: bool) -> Tube {
    let u = norm(dir);
    let flat = norm(cross([0., 1., 0.], u));
    let v = if upright { norm(cross(u, flat)) } else { flat };
    let n = 12;
    let reach = if broken { PI * 1.15 } else { TAU };
    tube(
        (0..=n)
            .map(|i| {
                let a = i as f64 / n as f64 * reach + if broken { 0.3 } else { 0. };
                let (s, c) = a.sin_cos();
                [
                    at[0] + u[0] * c * long / 2. + v[0] * s * long * 0.3,
                    at[1] + u[1] * c * long / 2. + v[1] * s * long * 0.3,
                    at[2] + u[2] * c * long / 2. + v[2] * s * long * 0.3,
                    t,
                ]
            })
            .collect(),
    )
}

/// A chain anchor: a block of dressed stone on a stepped base with a lighter coping, an iron plate
/// bolted on its top and a massive staple through it, a chain of huge links trailing off it over
/// its edge and along the floor, its last link snapped open.
fn chain_anchor() -> Made {
    let mut pieces = vec![
        cuboid([5.4, 0.6, 5.4], [0., 0.3, 0.], Paint::Stone).wearing(Material::Blocks, 2.5),
        cuboid([4.5, 2.2, 4.5], [0., 1.7, 0.], Paint::Stone).wearing(Material::Blocks, 2.5),
        cuboid([4.9, 0.35, 4.9], [0., 2.97, 0.], Paint::LightStone),
    ];
    pieces.push(cuboid([2.4, 0.2, 2.], [-0.4, 3.24, 0.], Paint::Worn));
    for [x, z] in [[-1.35, -0.75], [0.55, -0.75], [-1.35, 0.75], [0.55, 0.75]] {
        pieces.push(sphere([0.3, 0.22, 0.3], [x, 3.36, z], Paint::Iron));
    }
    pieces.push(tubes(
        &[tube(vec![
            [-0.4, 3.2, -0.75, 0.3],
            [-0.4, 4.3, -0.7, 0.3],
            [-0.4, 4.9, 0., 0.3],
            [-0.4, 4.3, 0.7, 0.3],
            [-0.4, 3.2, 0.75, 0.3],
        ])],
        Paint::Worn,
        Section::POLE,
    ));
    // The chain's path: off the staple, over the coping and its edge, down and along the floor.
    let path: [[f64; 3]; 7] = [
        [-0.4, 4.4, 0.],
        [1.2, 3.5, 0.1],
        [2.6, 2.5, 0.2],
        [3.1, 0.9, 0.4],
        [4.4, 0., 0.7],
        [8.5, 0., -0.6],
        [13., 0., 0.5],
    ];
    let long = 1.9;
    let t = 0.24;
    let step = long * 0.78;
    let mut along = 0.6;
    let mut links = vec![];
    let mut i = 0;
    'walk: for pair in path.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        while along < l {
            let f = along / l;
            let upright = i % 2 == 1;
            let mut at = [a[0] + d[0] * f, a[1] + d[1] * f, a[2] + d[2] * f];
            if at[1] < 0.5 {
                at[1] = t + if upright { long * 0.3 } else { 0. };
            }
            let last = i == 9;
            links.push(link(at, d, long, upright, t, last));
            i += 1;
            along += step;
            if last {
                break 'walk;
            }
        }
        along -= l;
    }
    // The snapped half of the last link, lying apart.
    links.push(link([14.2, t, 1.1], [1., 0., 0.6], long, false, t, true));
    pieces.push(tubes(&links, Paint::Rusty, Section::POLE));
    made("chain anchor", pieces).first(&[Paint::Stone, Paint::Rusty, Paint::Worn])
}

/// Gold melted by fire and run over the floor, cooled again: low pools run together on a
/// scorched patch, runnels reaching out from them ending in drops, coins and a goblet stuck in it.
fn melted_gold() -> Made {
    let s = &mut Steady::named("lair/melted gold");
    let mut pieces = vec![post(9., 0.1, [0., 0.05, 0.], Paint::Char)];
    for [x, z, w, d] in [
        [0., 0., 4.2, 3.4],
        [1.6, -0.9, 2.6, 2.],
        [-1.7, 0.8, 2.4, 2.2],
        [0.6, 1.5, 1.8, 1.4],
        [-0.9, -1.4, 1.6, 1.3],
    ] {
        pieces.push(dome([w, 0.24, d], [x, 0.12 + 0.04, z], Paint::Gold).turned([s.next(0., 360.), 0., 0.]));
    }
    let mut runs = vec![];
    for i in 0..6usize {
        let a = i as f64 * 60. + s.next(-20., 20.);
        let [x0, z0] = round(1.6, a);
        let [x1, z1] = round(s.next(3., 4.2), a + s.next(-15., 15.));
        runs.push(tube(wavering(
            [x0, 0.08, z0],
            [x1, 0.06, z1],
            3,
            0.4,
            0.16,
            i as f64 * 5.,
        )));
        if i.is_multiple_of(2) {
            pieces.push(dome([0.5, 0.16, 0.45], [x1, 0.13, z1], Paint::Gold));
        }
    }
    pieces.push(tubes(&runs, Paint::Gold, Section::POLE));
    for i in 0..6usize {
        let [x, z] = round(s.next(0.3, 2.2), i as f64 * 61. + s.next(-15., 15.));
        let paint = if i.is_multiple_of(3) {
            Paint::Bronze
        } else {
            Paint::Gold
        };
        pieces.push(coin([x, 0.26, z], s.next(0., 360.), s.next(20., 50.), paint));
    }
    pieces.push(
        post(0.5, 0.7, [-0.8, 0.3, -0.2], Paint::Bronze)
            .tapered(1.4)
            .turned([40., 0., 75.]),
    );
    made("melted gold", pieces).first(&[Paint::Gold, Paint::Bronze, Paint::Char])
}
