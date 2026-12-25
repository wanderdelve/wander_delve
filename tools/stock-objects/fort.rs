//! A fort's things: a battlement and a portcullis, a cannon and its shot, a ballista, an arrow
//! barrel, a rack of arms, supply crates and a sack wall, a banner pole, a brazier and a
//! watchfire burning and a brazier gone cold, an archery target and a training dummy. Each keeps
//! its old size and how it blocks.

use crate::kit::*;
use crate::street::{crate_box, spoked_wheel};
use serde_json::json;
use std::f64::consts::{PI, TAU};
use wanderdelve_render::objects::tubes::Tube;

const IRON: Paint = Paint::Fixed("#4a4c50");
const TIMBER: Paint = Paint::Fixed("#7a5e40");
const DARK: Paint = Paint::Fixed("#4e3a28");
const BLUE: Paint = Paint::Fixed("#2a4a8a");
const GOLD: Paint = Paint::Fixed("#d8b048");
const FACE: Paint = Paint::Fixed("#e8e0cc");
const STONE: Paint = Paint::Fixed("#8c8a84");
const COPING: Paint = Paint::Fixed("#7c7a74");
const SACKING: Paint = Paint::Fixed("#c4ae86");
const ASH: Paint = Paint::Fixed("#8a8580");
const CHARCOAL: Paint = Paint::Fixed("#2b2623");

pub fn build() -> Vec<Made> {
    vec![
        archery_target(),
        arrow_barrel(),
        ballista().see_through(),
        banner_pole().see_through(),
        battlement(),
        brazier(),
        cannon(),
        cannonball_pile(),
        cold_brazier(),
        portcullis().see_through(),
        sack_wall(),
        supply_crates(),
        training_dummy(),
        watchfire(),
        weapon_rack().see_through(),
    ]
}

/// A ring `r` round through `at`, in the plane of `u` and `v`.
fn ring_in(at: [f64; 3], r: f64, t: f64, u: [f64; 3], v: [f64; 3]) -> Tube {
    tube(
        (0..=16)
            .map(|i| {
                let (s, c) = (i as f64 * TAU / 16.).sin_cos();
                [
                    at[0] + (u[0] * c + v[0] * s) * r,
                    at[1] + (u[1] * c + v[1] * s) * r,
                    at[2] + (u[2] * c + v[2] * s) * r,
                    t,
                ]
            })
            .collect(),
    )
}

/// A level ring `r` round at `at`.
fn hoop(at: [f64; 3], r: f64, t: f64) -> Tube {
    ring_in(at, r, t, [1., 0., 0.], [0., 0., 1.])
}

/// Embers rising from a fire.
fn sparks(size: [f64; 3], at: [f64; 3], count: u32) -> Piece {
    Piece::new("cloud", size, at, Paint::Fixed("#ff8a1e"))
        .with("puff", json!("ember"))
        .with("count", json!(count))
        .with("cycle", json!(3))
        .with("motion", json!("rise"))
        .with("sizes", json!([0.15, 0.05]))
        .with("opacity", json!(1))
        .with("glow", json!(1))
}

/// An archery target: a boss of bound straw on a leaning stand, painted rings and a gold heart,
/// three arrows stuck in it.
fn archery_target() -> Made {
    let red = Paint::Fixed("#b83a2a");
    let c = [0., 3.2, 0.];
    let lean = 15f64.to_radians();
    let out = [0., lean.sin(), lean.cos()];
    let up = [0., lean.cos(), -lean.sin()];
    let face = |x: f64, y: f64, o: f64| {
        [
            c[0] + x,
            c[1] + up[1] * y + out[1] * o,
            c[2] + up[2] * y + out[2] * o,
        ]
    };
    let mut arrows = vec![];
    let mut fletches = vec![];
    for [x, y] in [[0.3, 0.2], [-0.8, -0.5], [0.9, 0.95]] {
        let a = face(x, y, 0.2);
        let b = face(x + 0.05, y - 0.1, 1.5);
        let f = face(x + 0.05, y - 0.1, 1.2);
        arrows.push(tube(vec![[a[0], a[1], a[2], 0.05], [b[0], b[1], b[2], 0.05]]));
        fletches.push(tube(vec![[f[0], f[1], f[2], 0.1], [b[0], b[1], b[2], 0.07]]));
    }
    let disc = |d: f64, thick: f64, paint: Paint| {
        Piece::new("cylinder", [d, thick, d], c, paint).turned([0., 75., 0.])
    };
    made(
        "archery target",
        vec![
            disc(4., 0.6, FACE).wearing(Material::Thatch, 0.6),
            disc(3., 0.62, red),
            disc(2., 0.64, FACE),
            disc(1., 0.66, GOLD),
            tubes(
                &[
                    ring_in(face(0., 0., 0.15), 2.0, 0.07, [1., 0., 0.], up),
                    ring_in(face(0., 0., -0.15), 2.0, 0.07, [1., 0., 0.], up),
                ],
                Paint::Rope,
                Section::POLE,
            ),
            cuboid([0.3, 5., 0.3], [-1.4, 2.4, -0.4], TIMBER)
                .turned([0., -15., 0.])
                .wearing(Material::Grain, 0.8),
            cuboid([0.3, 5., 0.3], [1.4, 2.4, -0.4], TIMBER)
                .turned([0., -15., 0.])
                .wearing(Material::Grain, 0.8),
            cuboid([0.3, 4.6, 0.3], [0., 2.1, -1.5], TIMBER).turned([0., 30., 0.]),
            cuboid([3.2, 0.25, 0.25], [0., 1.2, -0.08], DARK),
            tubes(&arrows, Paint::Wood, Section::POLE),
            tubes(&fletches, Paint::Cloth, Section::POLE),
        ],
    )
    .first(&[FACE, red, TIMBER, GOLD])
}

/// An arrow barrel: a bellied barrel of planked staves in iron hoops, a sheaf of arrows standing
/// in it, fanned and fletched.
fn arrow_barrel() -> Made {
    let mut pieces = vec![
        post(1.6, 2.6, [0., 1.3, 0.], TIMBER).wearing(Material::Planks, 0.4),
        post(1.72, 1.2, [0., 1.3, 0.], TIMBER).wearing(Material::Planks, 0.4),
        post(1.4, 0.1, [0., 2.58, 0.], DARK),
    ];
    for (y, d) in [(0.3, 1.66), (0.75, 1.76), (1.85, 1.76), (2.4, 1.66)] {
        pieces.push(post(d, 0.14, [0., y, 0.], IRON));
    }
    let mut shafts = vec![];
    let spots = [
        [0., 0.],
        [0.4, 0.2],
        [-0.4, 0.1],
        [0.2, -0.4],
        [-0.2, 0.4],
        [0.35, -0.3],
        [-0.35, -0.3],
    ];
    for (k, [x, z]) in spots.into_iter().enumerate() {
        let (tx, tz) = (x * 1.35, z * 1.35);
        shafts.push(tube(vec![[x * 0.6, 1.6, z * 0.6, 0.05], [tx, 4.3, tz, 0.05]]));
        let fletch = if k % 3 == 0 { Paint::Red } else { FACE };
        pieces.push(sphere([0.22, 0.6, 0.22], [tx * 1.02, 4.6, tz * 1.02], fletch));
    }
    pieces.push(tubes(&shafts, Paint::Wood, Section::POLE));
    made("arrow barrel", pieces).first(&[TIMBER, IRON, FACE])
}

/// A ballista: a planked base and turntable carrying a grooved stock, its iron-bound bow arms
/// sprung from rope torsion bundles, the string drawn back to the trigger, a bolt laid ready.
fn ballista() -> Made {
    let string = Paint::Fixed("#d8d0b8");
    let tilt = 8f64.to_radians();
    let along = |t: f64| [tilt.cos() * t, 3.2 + tilt.sin() * t + 0.38];
    let mut arms = vec![];
    let mut bands = vec![];
    for s in [-1., 1.] {
        arms.push(tube(vec![
            [2.2, 3.62, s * 0.5, 0.2],
            [2.45, 3.68, s * 1.8, 0.16],
            [2.9, 3.72, s * 3.0, 0.12],
            [3.3, 3.75, s * 3.7, 0.09],
        ]));
        for z in [1.2, 2.6] {
            let x = 2.3 + z * 0.16;
            bands.push(tube(vec![
                [x, 3.67, s * z, 0.19],
                [x + 0.03, 3.68, s * (z + 0.14), 0.19],
            ]));
        }
    }
    let [bx, by] = along(-1.4);
    let [tx, ty] = along(3.4);
    let [hx, hy] = along(4.3);
    made(
        "ballista",
        vec![
            cuboid([2., 1., 2.], [0., 0.5, 0.], TIMBER).wearing(Material::Planks, 0.6),
            post(2.4, 0.2, [0., 1.1, 0.], DARK),
            post(0.6, 2., [0., 2., 0.], TIMBER).wearing(Material::Grain, 0.6),
            post(1.0, 0.3, [0., 2.9, 0.], IRON),
            cuboid([6., 0.6, 0.8], [0., 3.2, 0.], TIMBER)
                .turned([0., 0., 8.])
                .wearing(Material::Grain, 1.),
            cuboid([5.6, 0.1, 0.25], [0., 3.52, 0.], DARK).turned([0., 0., 8.]),
            cuboid([0.6, 0.8, 1.4], [2.2, 3.62, 0.], IRON),
            Piece::new("cylinder", [0.75, 1.0, 0.75], [2.2, 3.62, -0.85], Paint::Rope).turned([0., 90., 0.]),
            Piece::new("cylinder", [0.75, 1.0, 0.75], [2.2, 3.62, 0.85], Paint::Rope).turned([0., 90., 0.]),
            tubes(&arms, TIMBER, Section::POLE),
            tubes(&bands, IRON, Section::POLE),
            tubes(
                &[tube(vec![
                    [3.3, 3.75, -3.7, 0.04],
                    [-1.6, 3.55, 0., 0.04],
                    [3.3, 3.75, 3.7, 0.04],
                ])],
                string,
                Section::POLE,
            ),
            cuboid([0.3, 0.4, 0.3], [-1.75, 3.15, 0.], IRON),
            tubes(
                &[tube(vec![[bx, by, 0., 0.1], [tx, ty, 0., 0.1]])],
                Paint::Wood,
                Section::POLE,
            ),
            tubes(
                &[tube(vec![[tx, ty, 0., 0.2], [hx, hy, 0., 0.02]])],
                IRON,
                Section::POLE,
            ),
            sphere([0.6, 0.12, 0.35], [bx + 0.3, by + 0.1, 0.], FACE),
        ],
    )
    .first(&[TIMBER, IRON, string])
}

/// A banner pole: a grained pole on an iron-shod foot with a gilt ball atop, a crossbar the
/// banner hangs from by loops, gold edging down its sides, a gold lozenge on it, a swallowtail
/// foot, tasselled cords from the bar's ends.
fn banner_pole() -> Made {
    let loops: Vec<_> = (0..5)
        .map(|i| {
            let x = -1.6 + i as f64 * 0.8;
            tube(
                (0..=8)
                    .map(|j| {
                        let a = PI * j as f64 / 8. - PI / 2.;
                        [x, 15. + a.sin() * 0.2, a.cos() * 0.25 + 0.05, 0.05]
                    })
                    .collect(),
            )
        })
        .collect();
    let cords = [-1., 1.].map(|s: f64| tube(vec![[s * 2.15, 14.9, 0., 0.04], [s * 2.1, 12.8, 0.12, 0.04]]));
    made(
        "banner pole",
        vec![
            post(0.4, 16., [0., 8., 0.], DARK).wearing(Material::Grain, 1.),
            post(0.5, 0.6, [0., 0.3, 0.], IRON),
            rod(0.25, 4.4, [0., 15., 0.], DARK, 0., 0.),
            sphere([0.7, 0.7, 0.7], [0., 16.3, 0.], GOLD),
            post(0.45, 0.2, [0., 15.95, 0.], GOLD),
            cuboid([4., 6.4, 0.1], [0., 11.6, 0.25], BLUE).wearing(Material::Burlap, 1.2),
            cuboid([4.1, 0.4, 0.12], [0., 14.6, 0.25], GOLD),
            cuboid([0.2, 6.4, 0.12], [-1.95, 11.6, 0.26], GOLD),
            cuboid([0.2, 6.4, 0.12], [1.95, 11.6, 0.26], GOLD),
            pyramid([2., 1.4, 0.1], [-1., 7.75, 0.25], BLUE).turned([0., 0., 180.]),
            pyramid([2., 1.4, 0.1], [1., 7.75, 0.25], BLUE).turned([0., 0., 180.]),
            cuboid([1.4, 1.4, 0.12], [0., 11.6, 0.26], GOLD).turned([0., 0., 45.]),
            cuboid([0.8, 0.8, 0.12], [0., 11.6, 0.3], BLUE).turned([0., 0., 45.]),
            tubes(&loops, BLUE, Section::POLE),
            tubes(&cords, GOLD, Section::POLE),
            cone([0.25, 0.6, 0.25], [-2.1, 12.5, 0.12], GOLD),
            cone([0.25, 0.6, 0.25], [2.1, 12.5, 0.12], GOLD),
        ],
    )
    .first(&[BLUE, GOLD, DARK])
}

/// A battlement: a stretch of ashlar wall with a string course along it, two merlons capped with
/// coping and pierced by arrow slits, a sill across the embrasure between them.
fn battlement() -> Made {
    let mut pieces = vec![
        cuboid([8., 2., 2.], [0., 1., 0.], STONE).wearing(Material::Stone, 2.),
        cuboid([8.1, 0.25, 2.1], [0., 1.85, 0.], COPING),
        cuboid([2.8, 0.2, 2.1], [0., 2.05, 0.], COPING),
    ];
    for x in [-2.7, 2.7] {
        pieces.extend([
            cuboid([2.6, 2.15, 2.], [x, 3.075, 0.], STONE).wearing(Material::Stone, 2.),
            cuboid([2.8, 0.25, 2.2], [x, 4.275, 0.], COPING),
            cuboid([0.22, 1.2, 2.04], [x, 3.0, 0.], CHARCOAL),
        ]);
    }
    made("battlement", pieces).first(&[STONE])
}

/// A tripod of scrolled iron legs braced by a ring, curled at their feet, rising to `top`.
fn tripod(top: f64) -> Piece {
    let mut legs = vec![];
    for k in 0..3 {
        let a = (k as f64 * 120.).to_radians();
        let at = |r: f64, y: f64, t: f64| [a.cos() * r, y, a.sin() * r, t];
        legs.push(tube(vec![
            at(1.0, 0.35, 0.08),
            at(1.25, 0.12, 0.09),
            at(1.05, 0.05, 0.1),
            at(0.95, 0.3, 0.1),
            at(0.8, top * 0.5, 0.1),
            at(0.65, top, 0.1),
        ]));
    }
    legs.push(hoop([0., top * 0.45, 0.], 0.83, 0.06));
    tubes(&legs, IRON, Section::POLE)
}

/// A brazier: a tripod of scrolled legs holding an iron bowl with a rolled rim, a fire roaring in
/// it and sparks rising.
fn brazier() -> Made {
    made(
        "brazier",
        vec![
            tripod(3.2),
            sphere([2.6, 1.4, 2.6], [0., 3.6, 0.], IRON),
            Piece::new("cylinder", [2.6, 1., 2.6], [0., 4.4, 0.], IRON).hole(),
            tubes(&[hoop([0., 3.88, 0.], 1.28, 0.08)], IRON, Section::POLE),
            post(2.5, 0.14, [0., 3.3, 0.], Paint::Rusty),
            flame(
                [2.16, 1.75, 2.01],
                [0., 4.7, 0.],
                "#c22a08",
                2,
                0.14,
                1.845161290322581,
                &BRAZIER_0,
            ),
            flame(
                [1.45, 2.2, 1.42],
                [0., 5., 0.],
                "#ff8a1e",
                4,
                0.14,
                1.845161290322581,
                &BRAZIER_1,
            ),
            flame(
                [0.87, 2.57, 0.82],
                [0., 5.2, 0.],
                "#ffc23a",
                3,
                0.14,
                1.845161290322581,
                &BRAZIER_2,
            ),
            sparks([1.9, 4.16, 1.9], [0., 7.12, 0.], 6),
        ],
    )
    .first(&[IRON])
    .with(
        "light",
        json!({"color": "#ff9447", "motion": "flicker", "radius": 40, "strength": 1.3, "at": [0, 4.9, 0]}),
    )
}

/// An ember all but out, a dull red glowing faintly.
const DULL_EMBER: Paint = Paint::Shining("#5a1a10", 30);

/// A brazier gone cold: the same bowl on its tripod heaped with grey ash, charred sticks and a
/// few dull embers in it.
fn cold_brazier() -> Made {
    made(
        "cold brazier",
        vec![
            tripod(3.2),
            sphere([2.6, 1.4, 2.6], [0., 3.6, 0.], IRON),
            tubes(&[hoop([0., 3.95, 0.], 1.12, 0.08)], IRON, Section::POLE),
            post(2.5, 0.14, [0., 3.3, 0.], Paint::Rusty),
            sphere([2.3, 0.9, 2.3], [0., 4.25, 0.], ASH),
            Piece::new("cylinder", [0.25, 1.4, 0.25], [0.3, 4.6, 0.2], CHARCOAL).turned([0., 30., 80.]),
            Piece::new("cylinder", [0.2, 1.1, 0.2], [-0.4, 4.55, -0.2], CHARCOAL).turned([0., 110., 75.]),
            Piece::new("cylinder", [0.18, 0.9, 0.18], [0.1, 4.6, -0.5], CHARCOAL).turned([0., 160., 82.]),
            sphere([0.2, 0.14, 0.2], [-0.2, 4.68, 0.35], DULL_EMBER),
            sphere([0.16, 0.12, 0.16], [0.45, 4.66, -0.2], DULL_EMBER),
        ],
    )
    .first(&[IRON, ASH, CHARCOAL])
}

/// A cannon on a field carriage: a banded iron barrel with a swelled muzzle and a knobbed breech,
/// its trunnions in stepped cheeks, two spoked wheels on an axle, a trail with a quoin under the
/// breech.
fn cannon() -> Made {
    let a = 84f64.to_radians();
    let at = |t: f64, r: f64| [0.8 + a.sin() * t, 2.8 + a.cos() * t, 0., r];
    let barrel = tube(vec![
        at(-3.45, 0.8),
        at(-3.1, 0.84),
        at(-2.9, 0.8),
        at(-1.2, 0.76),
        at(-1.0, 0.8),
        at(-0.8, 0.74),
        at(2.6, 0.62),
        at(3.0, 0.7),
        at(3.5, 0.66),
    ]);
    let mut pieces = vec![
        tubes(&[barrel], IRON, Section::POLE),
        sphere([1.5, 1.5, 1.5], [-2.55, 2.45, 0.], IRON),
        sphere([0.5, 0.5, 0.5], [-3.35, 2.37, 0.], IRON),
        Piece::new("cylinder", [0.7, 1., 0.7], [4.3, 3.15, 0.], IRON)
            .turned([0., 0., 96.])
            .hole(),
        zrod(0.45, 2.3, [0.3, 2.55, 0.], IRON),
        cuboid([5., 0.9, 0.4], [-0.6, 1.65, -1.], TIMBER).wearing(Material::Grain, 1.),
        cuboid([5., 0.9, 0.4], [-0.6, 1.65, 1.], TIMBER).wearing(Material::Grain, 1.),
        cuboid([2.4, 0.5, 0.4], [0.5, 2.3, -1.], TIMBER),
        cuboid([2.4, 0.5, 0.4], [0.5, 2.3, 1.], TIMBER),
        cuboid([2., 0.5, 2.4], [-2.8, 0.25, 0.], TIMBER).wearing(Material::Grain, 1.),
        wedge([1.0, 0.4, 1.4], [-2.2, 1.95, 0.], DARK),
        zrod(0.3, 3.2, [0.6, 1.3, 0.], IRON),
    ];
    pieces.extend(spoked_wheel(2.6, 0.3, [0.6, 1.3, -1.4], false, 8));
    pieces.extend(spoked_wheel(2.6, 0.3, [0.6, 1.3, 1.4], false, 8));
    made("cannon", pieces).first(&[IRON, TIMBER, DARK])
}

/// A pile of cannonballs: a pyramid of shot on a square frame of timbers.
fn cannonball_pile() -> Made {
    let d = 0.85;
    let step = d * 2f64.sqrt() / 2.;
    let mut pieces = vec![];
    for (layer, n) in [3usize, 2, 1].into_iter().enumerate() {
        let y = d / 2. + layer as f64 * step;
        for i in 0..n {
            for j in 0..n {
                let x = (i as f64 - (n - 1) as f64 / 2.) * d;
                let z = (j as f64 - (n - 1) as f64 / 2.) * d;
                pieces.push(sphere([d, d, d], [x, y, z], IRON));
            }
        }
    }
    for s in [-1., 1.] {
        pieces.push(cuboid([3.1, 0.3, 0.3], [0., 0.15, s * 1.42], TIMBER).wearing(Material::Grain, 0.6));
        pieces.push(cuboid([0.3, 0.3, 3.1], [s * 1.42, 0.15, 0.], TIMBER).wearing(Material::Grain, 0.6));
    }
    made("cannonball pile", pieces).first(&[IRON])
}

/// A portcullis: a lattice of iron-shod bars spiked at their feet, riveted where the bars cross,
/// lifting rings along its top.
fn portcullis() -> Made {
    let mut pieces = vec![];
    let mut rivets = vec![];
    let xs = [-3.5, -2.1, -0.7, 0.7, 2.1, 3.5];
    for x in xs {
        pieces.push(cuboid([0.35, 10., 0.35], [x, 6., 0.], IRON).wearing(Material::Grain, 0.8));
        pieces.push(cone([0.35, 1., 0.35], [x, 0.5, 0.], IRON).turned([0., 180., 0.]));
    }
    for y in [2.5, 5., 7.5, 10.] {
        pieces.push(cuboid([7.6, 0.35, 0.3], [0., y, 0.1], IRON));
        for x in xs {
            rivets.push(tube(vec![[x, y, 0.22, 0.09], [x, y, 0.32, 0.07]]));
        }
    }
    for x in [-2.8, 2.8] {
        rivets.push(ring_in([x, 10.45, 0.1], 0.25, 0.05, [1., 0., 0.], [0., 1., 0.]));
    }
    pieces.push(tubes(&rivets, Paint::Worn, Section::POLE));
    made("portcullis", pieces).first(&[IRON])
}

/// A sack wall: sandbags of coarse sacking laid in courses, each tied off at one end.
fn sack_wall() -> Made {
    let rows: [(f64, &[f64]); 3] = [
        (0.8, &[-3., -1.5, 0., 1.5, 3.]),
        (1.9, &[-2.25, -0.75, 0.75, 2.25]),
        (3., &[-1.5, 0., 1.5]),
    ];
    let mut pieces = vec![];
    let mut ties = vec![];
    for (k, (y, xs)) in rows.iter().enumerate() {
        for (i, &x) in xs.iter().enumerate() {
            let lean = [3., -4., 2., -2., 4.][(i + k) % 5];
            pieces.push(
                sphere([1.28, 1.6, 1.12], [x, *y, 0.], SACKING)
                    .turned([lean, 0., 90.])
                    .wearing(Material::Burlap, 0.5),
            );
            ties.push(tube(vec![
                [x + 0.62, *y, 0., 0.12],
                [x + 0.74, *y + 0.05, 0.05, 0.1],
            ]));
        }
    }
    pieces.push(tubes(&ties, Paint::Fixed("#8a7a5a"), Section::POLE));
    made("sack wall", pieces).first(&[SACKING])
}

/// Supply crates: two crates side by side with a third on top askew, a blue diamond marked on
/// the lower ones, a rope lashed round the top one.
fn supply_crates() -> Made {
    let mut pieces = crate_box([2.6, 2.6, 2.6], [-1.4, 1.3, 0.], [0., 0., 0.]);
    pieces.extend(crate_box([2.6, 2.6, 2.6], [1.4, 1.3, 0.], [0., 0., 0.]));
    pieces.extend(crate_box([2.6, 2.6, 2.6], [0., 3.9, 0.], [8., 0., 0.]));
    for x in [-1.4, 1.4] {
        pieces.push(cuboid([1.2, 1.2, 0.1], [x, 1.3, 1.32], BLUE).turned([0., 0., 45.]));
        pieces.push(cuboid([0.5, 0.5, 0.1], [x, 1.3, 1.36], Paint::Cloth).turned([0., 0., 45.]));
    }
    pieces.push(cuboid([0.2, 2.68, 2.68], [0., 3.9, 0.], Paint::Rope).turned([8., 0., 0.]));
    made("supply crates", pieces).first(&[Paint::LightWood, Paint::DarkWood, BLUE])
}

/// A training dummy: a straw body bound with rope on a post with crossed feet, straw arms with
/// tufts at their ends, a sack head tied at the neck and painted with a red cross.
fn training_dummy() -> Made {
    let mut bands: Vec<_> = [3.6, 4.6, 5.5]
        .into_iter()
        .map(|y: f64| hoop([0., y, 0.], 0.82 - (y - 3.2) * 0.07, 0.06))
        .collect();
    bands.push(hoop([0., 6.06, 0.], 0.3, 0.06));
    let mut pieces = vec![
        post(0.4, 7., [0., 3.5, 0.], TIMBER).wearing(Material::Grain, 0.8),
        cuboid([2.2, 0.3, 0.35], [0., 0.15, 0.], TIMBER),
        cuboid([0.35, 0.3, 1.7], [0., 0.15, 0.], TIMBER),
        post(1.6, 2.6, [0., 4.5, 0.], SACKING)
            .tapered(0.8)
            .wearing(Material::Thatch, 0.5),
        rod(0.5, 3.3, [0., 5.2, 0.], SACKING, 0., 0.).wearing(Material::Thatch, 0.5),
        sphere([1.1, 1.2, 1.1], [0., 6.6, 0.], SACKING).wearing(Material::Burlap, 0.4),
        cuboid([0.6, 0.12, 0.1], [0., 6.65, 0.53], Paint::Red).turned([0., 0., 45.]),
        cuboid([0.6, 0.12, 0.1], [0., 6.65, 0.53], Paint::Red).turned([0., 0., -45.]),
        tubes(&bands, Paint::Rope, Section::POLE),
    ];
    for s in [-1., 1.] {
        for (dy, dz) in [(0.15, 0.1), (-0.12, -0.1), (0.0, 0.18)] {
            pieces.push(
                cone([0.2, 0.5, 0.2], [s * 1.8, 5.2 + dy, dz], Paint::Straw).turned([0., 0., -s * 90.]),
            );
        }
    }
    made("training dummy", pieces).first(&[SACKING, TIMBER])
}

/// A watchfire: a drum of fitted stone capped with a ring of coping stones, logs stacked crossways
/// in it, a tall fire roaring up from them with sparks rising.
fn watchfire() -> Made {
    let mut pieces = vec![
        post(4., 4., [0., 2., 0.], STONE)
            .tapered(0.85)
            .wearing(Material::Stone, 1.5),
        post(3.8, 0.4, [0., 4.2, 0.], STONE),
    ];
    for k in 0..7 {
        let deg = k as f64 * 360. / 7.;
        let a = deg.to_radians();
        pieces.push(
            dodecahedron([0.9, 0.5, 0.8], [a.cos() * 1.7, 4.45, a.sin() * 1.7], COPING)
                .turned([-deg, 0., 0.]),
        );
    }
    for yaw in [0., 60., 120.] {
        pieces.push(
            Piece::new("cylinder", [0.52, 3.38, 0.52], [0., 4.73, 0.], DARK)
                .turned([yaw, 0., 90.])
                .wearing(Material::Grain, 0.5),
        );
    }
    pieces.extend([
        post(1.6, 0.2, [0., 4.5, 0.], Paint::Coals),
        flame(
            [1.95, 2.44, 2.25],
            [0., 5.955, 0.],
            "#c22a08",
            3,
            0.16,
            2.398709677419355,
            &WATCHFIRE_0,
        ),
        flame(
            [1.52, 2.99, 1.47],
            [0., 6.255000000000001, 0.],
            "#ff8a1e",
            5,
            0.16,
            2.398709677419355,
            &WATCHFIRE_1,
        ),
        flame(
            [0.9, 3.45, 0.89],
            [0., 6.555, 0.],
            "#ffc23a",
            4,
            0.16,
            2.398709677419355,
            &WATCHFIRE_2,
        ),
        sparks([1.95, 5.41, 1.95], [0., 8.91, 0.], 8),
    ]);
    made("watchfire", pieces).first(&[STONE, DARK]).with(
        "light",
        json!({"color": "#ff9447", "motion": "flicker", "radius": 55, "strength": 1.5, "at": [0, 6.1, 0]}),
    )
}

/// A weapon rack: a planked base and posts carrying a slotted rail, five swords hung point down
/// in it by their guards, two round shields leant against its foot.
fn weapon_rack() -> Made {
    let steel = Paint::Fixed("#8a8c90");
    let mut pieces = vec![
        cuboid([6., 0.4, 1.2], [0., 0.2, 0.], TIMBER).wearing(Material::Planks, 0.6),
        cuboid([0.4, 5., 0.4], [-2.8, 2.5, 0.], TIMBER).wearing(Material::Grain, 0.8),
        cuboid([0.4, 5., 0.4], [2.8, 2.5, 0.], TIMBER).wearing(Material::Grain, 0.8),
        cuboid([6., 0.3, 0.6], [0., 3.6, 0.], TIMBER).wearing(Material::Grain, 0.8),
    ];
    for x in [-2., -1., 0., 1., 2.] {
        pieces.extend([
            cuboid([0.26, 3.4, 0.1], [x, 2.6, 0.3], steel),
            cuboid([1., 0.18, 0.25], [x, 4.4, 0.3], DARK),
            post(0.16, 0.6, [x, 4.8, 0.3], Paint::Leather),
            sphere([0.24, 0.24, 0.24], [x, 5.08, 0.3], GOLD),
        ]);
    }
    let lean = 15f64.to_radians();
    for x in [-1.4, 1.4] {
        pieces.push(Piece::new("cylinder", [2.6, 0.2, 2.6], [x, 1.5, 0.9], BLUE).turned([0., 75., 0.]));
    }
    pieces.push(tubes(
        &[-1.4, 1.4].map(|x| {
            ring_in(
                [x, 1.5, 0.93],
                1.28,
                0.07,
                [1., 0., 0.],
                [0., lean.cos(), -lean.sin()],
            )
        }),
        steel,
        Section::POLE,
    ));
    made("weapon rack", pieces).first(&[TIMBER, steel, BLUE])
}
const BRAZIER_0: [&str; 7] = [
    "AAgHf5gBAhgHf7gBAlgGf-gBAggFgAgAAUgFgDgAAPgEgFgAAJgFgHgAAA",
    "AAgEf5gGAhgEf8gFAlgDf-gFAggDgBgEAUgDgEgDAPgDgGgDAJgDgJgDAA",
    "AAf8f5gHAhf9f8gGAlf9f-gFAgf-gBgEAUf-gDgEAPf-gGgEAJf-gIgEAA",
    "AAf4f5gBAhf5f7gBAlf6f-gBAgf7gAgAAUf7gDgAAPf8gFgAAJf7gHgAAA",
    "AAf7f5f6Ahf8f8f6Alf9f-f7Agf-gBf7AUf-gDf8APf-gGf8AJf_gIf8AA",
    "AAgCf5f5AhgCf7f6AlgCf-f6AggCgAf7AUgCgDf8APgCgFf8AJgCgIf8AA",
    "AAgHf5f8AhgGf8f9AlgFf-f-AggFgBf-AUgEgDf-APgEgGf_AJgEgJf_AA",
];
const BRAZIER_1: [&str; 5] = [
    "AAgEf2gAAfgEf5gAAkgDf9gAAegDgAgAATgDgDgAAPgDgGf_AJgEgKf_AA",
    "AAgAf2gEAfgAf5gEAkgAf8gDAegAf_gDATgBgDgDAPgBgGgDAJgBgJgEAA",
    "AAf8f2gCAff9f5gCAkf9f9gCAef9gAgCATf9gDgCAPf9gGgCAJf9gKgCAA",
    "AAf9f2f9Aff-f5f9Akf-f9f9Aef-gAf-ATf-gDf-APf-gHf9AJf-gKf9AA",
    "AAgDf2f9AfgDf6f-AkgDf9f-AegCgBf-ATgCgEf-APgDgIf-AJgDgLf-AA",
];
const BRAZIER_2: [&str; 3] = [
    "AAgCf0gAAbgBf4gAAfgBf8gAAagBgAgAARgCgEgAANgCgJgAAIgDgNgAAA",
    "AAf_f0gBAbf_f4gBAff_f8gBAaf_gBgBARf_gFgBANf_gJgCAIf-gNgCAA",
    "AAgAf0f_AbgAf4f_AfgAf8f_AagAgAf_ARgAgEf-ANgAgIf-AIgAgMf9AA",
];
const WATCHFIRE_0: [&str; 7] = [
    "AAgGf1gEAigFf5gEAmgFf9gEAhgEgAgDAVgDgEgDAQgDgIgDAKgDgMgDAA",
    "AAgCf1gIAigBf4gHAmgBf7gGAhgBf9gFAVgBgAgFAQgAgDgEAKgAgGgFAA",
    "AAf9f1gHAif-f4gGAmf-f8gGAhf_f_gFAVf_gCgFAQf_gFgEAKgAgJgFAA",
    "AAf5f1gDAif6f4gDAmf7f8gDAhf7f_gCAVf8gDgCAQf8gGgCAKf8gKgDAA",
    "AAf7f1f6Aif7f5f7Amf8f8f8Ahf9gAf8AVf9gEf8AQf9gIf9AKf9gLf8AA",
    "AAf_f1f4Aif_f5f5AmgAf8f6AhgAgAf7AVgAgDf7AQgAgHf7AKgAgKf7AA",
    "AAgGf1f6AigFf4f7AmgEf8f7AhgDf_f8AVgDgCf8AQgCgFf8AKgCgJf8AA",
];
const WATCHFIRE_1: [&str; 5] = [
    "AAgEfygAAggEf3gBAkgDf7gBAfgDgAgBAUgDgFgBAPgDgJgBAJgEgOgBAA",
    "AAgAfygEAggAf3gEAkgAf7gDAfgAgAgDAUgAgEgDAPgAgJgDAJgAgOgEAA",
    "AAf8fygBAgf8f3gBAkf9f8gBAff9gAgBAUf9gFgBAPf9gKgBAJf8gPgBAA",
    "AAf-fyf8Agf-f3f9Akf-f7f9Aff-gAf9AUf-gFf9APf-gJf9AJf-gOf9AA",
    "AAgDfyf8AggCf3f9AkgCf7f9AfgCgAf9AUgCgEf-APgCgJf9AJgCgNf9AA",
];
const WATCHFIRE_2: [&str; 3] = [
    "AAgCfvgAAcgBf1gAAggBf6gAAbgBgAgAARgCgGgAANgCgLgAAIgDgRgAAA",
    "AAf_fvgBAcf_f0gBAgf_f5gBAbf_f-gBARf_gDgBANf-gIgBAIf9gNgCAA",
    "AAgAfvf-AcgAf0f_AggAf6f_AbgAf_f_ARgAgFf-ANgAgKf-AIgAgQf9AA",
];
