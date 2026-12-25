//! A harbour and its ships' gear: boats, piers, bollards and cranes, rope, nets and pots, fish
//! and shells, masts, sails and rigging, and the lighthouse lamps. Each keeps its old size and
//! how it blocks.

use crate::kit::*;
use serde_json::json;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use wanderdelve_render::objects::tubes::Tube;

const NAME: &str = "harbour";

pub fn build() -> Vec<Made> {
    let mut all = vec![
        anchor(),
        bollard(),
        bowsprit().walk_through().see_through(),
        buoy(),
        capstan(),
        clam_totem(),
        dock_crane(),
        fishing_boat(),
        gangplank().see_through(),
        giant_conch(),
        glass_floats().walk_through().see_through(),
        great_lighthouse_lamp(),
        gutting_table(),
        hammock().see_through(),
        hanging_net().see_through(),
        lighthouse_lamp().see_through(),
        lobster_pot(),
        lobster_pot_stack(),
        mast_section().see_through(),
        mast_top(),
        mooring_post(),
        net_pile().see_through(),
        pair_of_oars().walk_through().see_through(),
        pier_section(),
        rope_coil().walk_through().see_through(),
        rowboat(),
        figurehead(),
        ships_mast(),
        ships_wheel().see_through(),
        shrouds().walk_through().see_through(),
        square_sail().walk_through().see_through(),
        steering_oar().see_through(),
        thwart(),
        treasure_map_table(),
        upturned_boat(),
        wrecked_hull(),
    ];
    for m in set(NAME, "buoys", 3, |r, k| {
        let h = [2.76, 2.78, 3.13][k - 1];
        let band = r.next(0.4, 0.5);
        vec![
            cone([1.8, h, 1.8], [0., 0.6 + h / 2., 0.], Paint::Red),
            post(1.7, 0.6, [0., 0.3, 0.], Paint::Cloth),
            post(1.8, 0.12, [0., 0.62, 0.], Paint::Red),
            post(
                1.8 * (1. - band) + 0.06,
                0.3,
                [0., 0.6 + h * band, 0.],
                Paint::Cloth,
            ),
            post(0.12, 0.3, [0., 0.6 + h + 0.05, 0.], Paint::Iron),
            tubes(
                &[ring([0., 0.6 + h + 0.3, 0.], 0.2, 0.06, true)],
                Paint::Iron,
                Section::POLE,
            ),
        ]
    }) {
        all.push(m.first(&[Paint::Red, Paint::Cloth, Paint::Iron]));
    }
    for m in set(NAME, "coiled rope", 3, |r, k| {
        let layers = [6, 6, 3][k - 1];
        vec![coil(r, layers, 2.2, 0.15, [0., 0., 0.])]
    }) {
        all.push(m.first(&[Paint::Rope]).walk_through().see_through());
    }
    for m in set(NAME, "fish barrels", 3, |r, _| {
        let mut pieces = keg([0., 0., 0.], 2.6);
        for _ in 0..5 {
            let [x, z] = [r.next(-0.6, 0.6), r.next(-0.6, 0.6)];
            pieces.push(sphere([1., 0.2, 0.3], [x, 2.65, z], Paint::Fish).turned([
                r.next(0., 180.),
                0.,
                r.next(-12., 12.),
            ]));
        }
        pieces
    }) {
        all.push(m.first(&[Paint::Wood, Paint::Iron, Paint::Fish]));
    }
    for m in set(NAME, "shell piles", 3, |r, k| {
        let n = [6, 5, 8][k - 1];
        let mut pieces = vec![];
        for i in 0..n {
            let [x, z] = [r.next(-1.4, 1.4), r.next(-1.4, 1.4)];
            let s = r.next(0.55, 1.05);
            let paint = if i % 2 == 0 { Paint::Shell } else { Paint::Coral };
            pieces.push(sphere([s, s * 0.45, s * 0.85], [x, 0.15, z], paint).turned([
                r.next(0., 180.),
                0.,
                0.,
            ]));
            if i % 3 == 0 {
                pieces.push(
                    cone([s * 0.3, s * 0.4, s * 0.3], [x + 0.2, 0.14, z], Paint::Shell).turned([0., 0., 80.]),
                );
            }
        }
        pieces
    }) {
        all.push(
            m.first(&[Paint::Shell, Paint::Coral])
                .walk_through()
                .see_through(),
        );
    }
    all
}

/// A ring of rope or iron `r` round, its strand `t` thick, at `at`, standing up along x or
/// lying flat.
pub(crate) fn ring([x, y, z]: [f64; 3], r: f64, t: f64, upright: bool) -> Tube {
    tube(
        (0..=16)
            .map(|i| {
                let (s, c) = (i as f64 * TAU / 16.).sin_cos();
                if upright {
                    [x + c * r, y + s * r, z, t]
                } else {
                    [x + c * r, y, z + s * r, t]
                }
            })
            .collect(),
    )
}

/// A coil of rope `layers` turns high, `d` across at its foot and narrowing, its strand `t`
/// thick, a loose end trailing.
pub(crate) fn coil(r: &mut Steady, layers: usize, d: f64, t: f64, [x, y, z]: [f64; 3]) -> Piece {
    let start = r.next(0., TAU);
    let steps = layers * 14;
    let mut points: Vec<[f64; 4]> = (0..=steps)
        .map(|i| {
            let f = i as f64 / steps as f64;
            let a = start + f * layers as f64 * TAU;
            let rad = d / 2. - t - f * (layers as f64 - 1.) * 0.075;
            [
                x + a.cos() * rad,
                y + t + f * (layers as f64 - 1.) * 2. * t * 0.74,
                z + a.sin() * rad,
                t,
            ]
        })
        .collect();
    let [px, py, pz, _] = points[0];
    points.insert(0, [x + (px - x) * 1.5, py.min(t), z + (pz - z) * 1.5 + 0.3, t]);
    tubes(&[tube(points)], Paint::Rope, Section::POLE)
}

/// A keg `h` tall standing at `at`: bellied staves, two iron hoops, a head.
pub(crate) fn keg([x, y, z]: [f64; 3], h: f64) -> Vec<Piece> {
    vec![
        post(2., h, [x, y + h / 2., z], Paint::Wood).wearing(Material::Grain, 0.6),
        post(2.15, h * 0.5, [x, y + h / 2., z], Paint::Wood).wearing(Material::Grain, 0.6),
        post(2.05, 0.15, [x, y + h * 0.22, z], Paint::Iron),
        post(2.05, 0.15, [x, y + h * 0.8, z], Paint::Iron),
        post(1.8, 0.1, [x, y + h - 0.02, z], Paint::LightWood),
    ]
}

/// A clinker hull's strakes: `n` overlapping planks a side from keel to gunwale, `long` long,
/// `beam` wide and `deep` deep at its waist, rising `sheer` at its ends, its keel at `y`, or
/// turned over with its keel `y` up.
pub(crate) fn strakes(
    long: f64,
    beam: f64,
    deep: f64,
    sheer: f64,
    n: usize,
    y: f64,
    over: bool,
) -> Vec<Tube> {
    let r = deep / n as f64 * 0.8;
    let lift = |h: f64| if over { y - h } else { y + h };
    let mut out = vec![];
    for side in [-1., 1.] {
        for j in 1..=n {
            out.push(strake(
                [long, beam, deep, sheer],
                j as f64 / n as f64,
                side,
                r,
                &lift,
            ));
        }
    }
    let k = r * 1.2;
    out.push(tube(vec![
        [-long / 2., lift(deep + sheer), 0., k],
        [-long / 2. * 0.97, lift(0.25), 0., k],
        [-long / 3., lift(0.), 0., k],
        [long / 3., lift(0.), 0., k],
        [long / 2. * 0.97, lift(0.25), 0., k],
        [long / 2., lift(deep + sheer), 0., k],
    ]));
    out
}

/// One strake of a hull `[long, beam, deep, sheer]`, a fraction `f` of the way from keel to
/// gunwale on `side`, `r` thick, its heights placed by `lift`.
pub(crate) fn strake(
    [long, beam, deep, sheer]: [f64; 4],
    f: f64,
    side: f64,
    r: f64,
    lift: &dyn Fn(f64) -> f64,
) -> Tube {
    let theta = f * FRAC_PI_2;
    tube(
        (0..=14)
            .map(|i| {
                let t = i as f64 / 7. - 1.;
                let s = (1. - t * t).max(0.).powf(0.6);
                let mid = deep * (1. - theta.cos());
                let h = mid + (deep * f - mid) * t * t + sheer * t * t * f;
                [t * long / 2., lift(h), side * beam / 2. * theta.sin() * s, r]
            })
            .collect(),
    )
}

/// A hull's painted gunwale strakes, both sides, `r` thick.
pub(crate) fn gunwale(hull: [f64; 4], y: f64, r: f64) -> Vec<Tube> {
    let lift = |h: f64| y + h;
    vec![strake(hull, 1., -1., r, &lift), strake(hull, 1., 1., r, &lift)]
}

/// An iron anchor standing on its crown: shank, stock and ring, curved arms ending in flukes.
fn anchor() -> Made {
    let arm = |side: f64| {
        tube(
            (0..=8)
                .map(|i| {
                    let a = PI + side * (i as f64 / 8. * 1.05 + 0.05);
                    [-a.sin() * 3.3, 3.6 + a.cos() * 3.3, 0., 0.25]
                })
                .collect(),
        )
    };
    let fluke =
        |side: f64| cone([1.2, 1.4, 0.3], [side * 2.85, 2.25, 0.], Paint::Iron).turned([0., 0., -side * 35.]);
    made(
        "anchor",
        vec![
            post(0.5, 6.6, [0., 3.7, 0.], Paint::Iron).tapered(0.8),
            tubes(&[arm(-1.), arm(1.)], Paint::Iron, Section::POLE),
            fluke(-1.),
            fluke(1.),
            sphere([0.8, 0.6, 0.6], [0., 0.35, 0.], Paint::Iron),
            rod(0.4, 3.6, [0., 6.1, 0.], Paint::Iron, 0., 0.),
            sphere([0.5, 0.5, 0.5], [1.8, 6.1, 0.], Paint::Iron),
            sphere([0.5, 0.5, 0.5], [-1.8, 6.1, 0.], Paint::Iron),
            tubes(
                &[ring([0., 7.25, 0.], 0.45, 0.1, true)],
                Paint::Rusty,
                Section::POLE,
            ),
        ],
    )
    .first(&[Paint::Iron, Paint::Rusty])
}

/// An iron bollard: a waisted post with a domed cap, a mooring rope round its neck.
fn bollard() -> Made {
    let mut r = Steady::named("harbour/bollard");
    made(
        "bollard",
        vec![
            post(1.3, 0.3, [0., 0.15, 0.], Paint::Iron),
            post(1.2, 1.7, [0., 1.15, 0.], Paint::Iron).tapered(0.75),
            sphere([1.5, 0.6, 1.5], [0., 2.0, 0.], Paint::Iron),
            post(1.2, 0.12, [0., 1.75, 0.], Paint::Rusty),
            coil(&mut r, 2, 1.3, 0.12, [0., 1.45, 0.]),
        ],
    )
    .first(&[Paint::Iron, Paint::Rope, Paint::Rusty])
}

/// A bowsprit spar raking up from the bow, iron bands along it, its stay running down.
fn bowsprit() -> Made {
    let mut pieces = vec![
        post(1.4, 30., [14.1, 5.1, 0.], Paint::DarkWood)
            .turned([0., 0., 110.])
            .tapered(0.6)
            .wearing(Material::Grain, 2.),
    ];
    for f in [-0.7, -0.3, 0.2] {
        let along = 14.1 - f * 15. * 0.94;
        let up = 5.1 - f * 15. * 0.342;
        pieces.push(post(1.5 - (f + 1.) * 0.2, 0.3, [along, up, 0.], Paint::Iron).turned([0., 0., 110.]));
    }
    pieces.push(tubes(
        &[tube(vec![
            [28., 10.2, 0., 0.1],
            [27.6, 5., 0., 0.1],
            [27.2, 0.1, 0., 0.1],
        ])],
        Paint::Rope,
        Section::POLE,
    ));
    made("bowsprit", pieces).first(&[Paint::DarkWood, Paint::Rope, Paint::Iron])
}

/// A floating buoy: a red ball with a white band, a post and knob on top.
fn buoy() -> Made {
    made(
        "buoy",
        vec![
            sphere([2.4, 2.4, 2.4], [0., 1.2, 0.], Paint::Red),
            post(2.42, 0.4, [0., 1.2, 0.], Paint::Cloth),
            post(0.3, 1.2, [0., 2.8, 0.], Paint::Iron),
            sphere([0.5, 0.5, 0.5], [0., 3.5, 0.], Paint::Red),
            tubes(
                &[ring([0., 0.25, 0.], 0.3, 0.07, true)],
                Paint::Iron,
                Section::POLE,
            ),
        ],
    )
    .first(&[Paint::Red, Paint::Cloth, Paint::Iron])
}

/// A capstan: a waisted drum with whelps, a head with four bars through it, on an iron foot.
fn capstan() -> Made {
    let mut pieces = vec![
        post(3.4, 0.6, [0., 0.3, 0.], Paint::Iron),
        post(2.6, 3., [0., 2.1, 0.], Paint::DarkWood)
            .tapered(0.8)
            .wearing(Material::Grain, 0.8),
        post(3.6, 0.6, [0., 3.9, 0.], Paint::Wood),
        post(3.7, 0.12, [0., 3.62, 0.], Paint::Iron),
        rod(0.3, 9., [0., 3.9, 0.], Paint::Wood, 0., 0.),
        zrod(0.3, 9., [0., 3.9, 0.], Paint::Wood),
    ];
    for k in 0..6 {
        let (s, c) = (k as f64 * TAU / 6.).sin_cos();
        pieces.push(
            cuboid([0.3, 2.6, 0.3], [c * 1.25, 2.1, s * 1.25], Paint::Wood).turned([
                -(k as f64) * 60.,
                0.,
                0.,
            ]),
        );
    }
    made("capstan", pieces).first(&[Paint::DarkWood, Paint::Wood, Paint::Iron])
}

/// A totem pole hung with great clam shells, ribbed, with a fan shell on top.
fn clam_totem() -> Made {
    let mut pieces = vec![post(0.45, 9., [0., 4.5, 0.], Paint::DarkWood).wearing(Material::Grain, 1.)];
    for (w, y, paint) in [
        (2.2, 3., Paint::Shell),
        (1.8, 5., Paint::Coral),
        (1.4, 7., Paint::Shell),
    ] {
        pieces.push(sphere([w, 0.8, w * 0.82], [0., y, 0.], paint));
        pieces.push(sphere([w * 0.9, 0.3, w * 0.75], [0., y + 0.35, 0.], paint));
        pieces.push(post(w * 1.02, 0.1, [0., y, 0.], Paint::Bone));
    }
    pieces.push(sphere([1.4, 1.4, 0.4], [0., 9.4, 0.], Paint::Shell));
    for k in 0..5 {
        let a = -60. + k as f64 * 30.;
        pieces.push(
            cuboid(
                [0.12, 0.7, 0.42],
                [a.to_radians().sin() * 0.4, 9.4 + a.to_radians().cos() * 0.35, 0.],
                Paint::Coral,
            )
            .turned([0., 0., -a]),
        );
    }
    made("clam totem", pieces).first(&[Paint::DarkWood, Paint::Shell, Paint::Coral])
}

/// A dock crane: a mast on a footing with a winch, a jib raking out on a strut, a pulley at its
/// tip and a rope down to a hook and its load.
fn dock_crane() -> Made {
    made(
        "dock crane",
        vec![
            cuboid([5., 1., 5.], [0., 0.5, 0.], Paint::DarkWood).wearing(Material::Planks, 1.5),
            post(1., 13., [0., 7.5, 0.], Paint::Wood).wearing(Material::Grain, 2.),
            post(0.7, 13., [3.6, 13.4, 0.], Paint::Wood).turned([0., 0., 115.]),
            post(0.45, 6., [1.6, 10.2, 0.], Paint::DarkWood).turned([0., 0., 135.]),
            cuboid([1.2, 2., 1.6], [-1.4, 2., 0.], Paint::Iron),
            zrod(1., 1.8, [-1.4, 3.3, 0.], Paint::Rope),
            cuboid([0.2, 0.9, 0.2], [-1.4, 3.3, 1.], Paint::Iron),
            zrod(0.7, 0.4, [9.4, 16.0, 0.], Paint::Iron),
            post(0.12, 7.8, [9.4, 12.0, 0.], Paint::Rope),
            tubes(
                &[tube(vec![
                    [9.0, 16.1, 0., 0.06],
                    [4., 14., 0., 0.06],
                    [-1.4, 3.8, 0., 0.06],
                ])],
                Paint::Rope,
                Section::POLE,
            ),
            tubes(
                &[ring([9.4, 7.9, 0.], 0.3, 0.08, true)],
                Paint::Iron,
                Section::POLE,
            ),
            cuboid([1.2, 0.8, 1.2], [9.4, 7.2, 0.], Paint::LightWood),
        ],
    )
    .first(&[Paint::Wood, Paint::Iron, Paint::Rope])
}

/// A fishing boat: a clinker hull with its thwarts, a mast with a gaff sail on its boom, stays
/// to bow and stern.
fn fishing_boat() -> Made {
    made(
        "fishing boat",
        vec![
            tubes(
                &strakes(18., 6., 2.8, 0.6, 6, 0.35, false),
                Paint::Weathered,
                Section::POLE,
            ),
            tubes(
                &gunwale([18., 6.1, 2.8, 0.6], 0.35, 0.4),
                Paint::Blue,
                Section::POLE,
            ),
            sphere([14., 0.3, 3.6], [0., 1.0, 0.], Paint::DarkWood),
            cuboid([0.7, 0.14, 4.8], [1.44, 2.4, 0.], Paint::Wood),
            cuboid([0.7, 0.14, 4.8], [-2.88, 2.4, 0.], Paint::Wood),
            post(0.5, 15., [1., 9.5, 0.], Paint::Wood),
            rod(0.3, 8., [5., 4.6, 0.], Paint::Wood, 0., 8.),
            wedge([7., 8., 0.1], [4.75, 9.2, 0.], Paint::Cloth).turned([180., 0., 0.]),
            tubes(
                &[
                    tube(vec![[1., 16.8, 0., 0.06], [9., 3.6, 0., 0.06]]),
                    tube(vec![[1., 16.8, 0., 0.06], [-8.6, 3.4, 0., 0.06]]),
                ],
                Paint::Rope,
                Section::POLE,
            ),
        ],
    )
    .first(&[Paint::Weathered, Paint::Wood, Paint::Cloth, Paint::Blue])
}

/// A gangplank sloping up: planks with cleats across them, a rope rail on stanchions.
fn gangplank() -> Made {
    let slope = [0., 22., 0.];
    let mut pieces = vec![
        cuboid([2.6, 0.2, 12.], [0., 2.5, 0.], Paint::Weathered)
            .turned(slope)
            .wearing(Material::Planks, 0.8),
    ];
    for k in 0..5 {
        let z = -3.68 + k as f64 * 1.84;
        pieces.push(cuboid([2.6, 0.2, 0.25], [0., 2.5 - z * 0.435 + 0.15, z], Paint::DarkWood).turned(slope));
    }
    for x in [-1.25, 1.25] {
        pieces.push(cuboid([0.2, 0.35, 12.], [x, 2.6, 0.], Paint::DarkWood).turned(slope));
    }
    made("gangplank", pieces).first(&[Paint::Weathered, Paint::DarkWood])
}

/// A giant conch: its swelling whorls, a tapered spire, a flared coral lip and ridges.
fn giant_conch() -> Made {
    let mut pieces = vec![
        sphere([4.4, 3.4, 3.4], [0., 1.6, 0.], Paint::Shell),
        sphere([3., 2.6, 2.6], [2., 1.8, 0.2], Paint::Shell),
        sphere([1.8, 1.8, 1.8], [3.4, 2., 0.3], Paint::Shell),
        post(1.2, 2.6, [4.6, 2.2, 0.3], Paint::Shell)
            .turned([0., 0., 80.])
            .tapered(0.1),
        sphere([2.6, 2.6, 0.7], [-1.4, 1.8, 1.3], Paint::Coral),
        sphere([2., 2.1, 0.4], [-1.5, 1.8, 1.5], Paint::Bone),
    ];
    for k in 0..4 {
        let x = -0.9 + k as f64 * 1.1;
        pieces.push(cone(
            [0.4, 0.5, 0.4],
            [x, 3.2 - (x - 0.5).abs() * 0.35, -0.2],
            Paint::Shell,
        ));
    }
    made("giant conch", pieces).first(&[Paint::Shell, Paint::Coral])
}

/// Sea-glass fishing floats, each in a rope net.
fn glass_floats() -> Made {
    let mut pieces = vec![];
    let mut nets = vec![];
    for (d, x, z) in [
        (0.96, 0., 0.),
        (0.8, 0.8, 0.3),
        (0.72, -0.7, 0.4),
        (0.8, 0.1, -0.8),
    ] {
        pieces.push(sphere([d, d, d], [x, d / 2., z], Paint::Teal));
        nets.push(ring([x, d / 2., z], d / 2. + 0.01, 0.03, false));
        nets.push(ring([x, d / 2., z], d / 2. + 0.01, 0.03, true));
    }
    pieces.push(tubes(&nets, Paint::Rope, Section::POLE));
    made("glass floats", pieces).first(&[Paint::Teal, Paint::Rope])
}

/// The great lighthouse lamp: a glowing lantern behind iron mullions, on a gallery base, under a
/// domed roof with a finial.
fn great_lighthouse_lamp() -> Made {
    let mut pieces = vec![
        post(6., 1.2, [0., 0.6, 0.], Paint::Bronze),
        post(6.3, 0.2, [0., 1.25, 0.], Paint::Iron),
        post(4.6, 6., [0., 4.2, 0.], Paint::Glow),
        post(2., 2.4, [0., 4.2, 0.], Paint::Shining("#fff4c8", 90)),
        post(5.6, 0.6, [0., 7.5, 0.], Paint::Bronze),
        cone([5.4, 2.6, 5.4], [0., 9.1, 0.], Paint::Iron),
        sphere([0.8, 0.8, 0.8], [0., 10.6, 0.], Paint::Bronze),
    ];
    for k in 0..8 {
        let (s, c) = (k as f64 * TAU / 8.).sin_cos();
        pieces.push(post(0.3, 6., [c * 2.5, 4.2, s * 2.5], Paint::Iron));
    }
    let rail = vec![ring([0., 2.3, 0.], 3.0, 0.08, false)];
    pieces.push(tubes(&rail, Paint::Iron, Section::POLE));
    for k in 0..8 {
        let (s, c) = (k as f64 * TAU / 8. + 0.4).sin_cos();
        pieces.push(post(0.12, 1.1, [c * 3., 1.75, s * 3.], Paint::Iron));
    }
    made("great lighthouse lamp", pieces)
        .first(&[Paint::Iron, Paint::Glow, Paint::Bronze])
        .with(
            "light",
            json!({"color": "#ffb86b", "motion": "steady", "night": true, "radius": 120, "strength": 2.5, "at": [0, 4.2, 0]}),
        )
}

/// A gutting table: a scrubbed plank top on legs, fish and a knife on it, a bucket of guts.
fn gutting_table() -> Made {
    let mut pieces =
        vec![cuboid([5., 0.25, 2.6], [0., 2.67, 0.], Paint::Weathered).wearing(Material::Planks, 0.8)];
    for [x, z] in [[-2.25, -1.05], [2.25, -1.05], [-2.25, 1.05], [2.25, 1.05]] {
        pieces.push(cuboid([0.3, 2.55, 0.3], [x, 1.27, z], Paint::DarkWood));
    }
    pieces.extend([
        cuboid([4.5, 0.2, 0.2], [0., 0.6, -1.05], Paint::DarkWood),
        sphere([1.4, 0.24, 0.45], [-0.8, 2.92, 0.2], Paint::Fish).turned([25., 0., 0.]),
        cone([0.45, 0.4, 0.12], [-1.6, 2.9, 0.55], Paint::Fish).turned([25., 0., 90.]),
        sphere([1.2, 0.2, 0.4], [0.8, 2.9, -0.3], Paint::Fish).turned([-15., 0., 0.]),
        cone([0.4, 0.35, 0.12], [1.5, 2.9, -0.48], Paint::Fish).turned([-15., 0., -90.]),
        cuboid([0.8, 0.1, 0.2], [0.2, 2.84, 0.7], Paint::Steel).turned([40., 0., 0.]),
        cuboid([0.5, 0.14, 0.18], [-0.35, 2.86, 0.37], Paint::DarkWood).turned([40., 0., 0.]),
        sphere([1.2, 0.1, 0.6], [0.3, 2.81, -0.6], Paint::Blood),
        post(1.2, 1.1, [1.3, 0.55, 1.6], Paint::Wood).tapered(0.85),
        post(1.05, 0.1, [1.3, 1.05, 1.6], Paint::Meat),
    ]);
    made("gutting table", pieces).first(&[Paint::Weathered, Paint::Fish, Paint::Steel])
}

/// A canvas hammock sagging between two hooks, spreader bars at each end.
fn hammock() -> Made {
    made(
        "hammock",
        vec![
            cuboid([3.6, 0.12, 2.4], [-1.75, 3.25, 0.], Paint::Canvas)
                .turned([0., 0., -8.])
                .wearing(Material::Burlap, 1.),
            cuboid([3.6, 0.12, 2.4], [1.75, 3.25, 0.], Paint::Canvas)
                .turned([0., 0., 8.])
                .wearing(Material::Burlap, 1.),
            zrod(0.12, 2.5, [-3.55, 3.55, 0.], Paint::Wood),
            zrod(0.12, 2.5, [3.55, 3.55, 0.], Paint::Wood),
            tubes(
                &[-1., 1.]
                    .into_iter()
                    .flat_map(|x: f64| {
                        [-1.1, 0., 1.1]
                            .map(|z| tube(vec![[x * 3.55, 3.55, z, 0.04], [x * 3.95, 5.4, 0., 0.04]]))
                    })
                    .collect::<Vec<_>>(),
                Paint::Rope,
                Section::POLE,
            ),
            tubes(
                &[
                    ring([-3.95, 5.4, 0.], 0.1, 0.05, true),
                    ring([3.95, 5.4, 0.], 0.1, 0.05, true),
                ],
                Paint::Iron,
                Section::POLE,
            ),
        ],
    )
    .first(&[Paint::Canvas, Paint::Rope])
}

/// A net hung to dry from a pole between two posts, its mesh of crossing cords and a few corks.
fn hanging_net() -> Made {
    let mut mesh = vec![];
    for k in 0..8 {
        let x = -3.5 + k as f64;
        mesh.push(tube(vec![
            [x, 7.5, 0., 0.04],
            [x + 0.5, 4.8, 0.05, 0.04],
            [x + 0.3, 2.1, 0., 0.04],
        ]));
    }
    for k in 0..6 {
        let y = 2.4 + k as f64 * 1.0;
        let sag = 0.3 - k as f64 * 0.05;
        mesh.push(tube(vec![
            [-3.5, y, 0., 0.04],
            [0., y - sag, 0.08, 0.04],
            [3.5, y, 0., 0.04],
        ]));
    }
    let mut pieces = vec![
        post(0.4, 8., [-4., 4., 0.], Paint::DarkWood).wearing(Material::Grain, 1.5),
        post(0.4, 8., [4., 4., 0.], Paint::DarkWood).wearing(Material::Grain, 1.5),
        rod(0.25, 8.4, [0., 7.6, 0.], Paint::Wood, 0., 0.),
        tubes(&mesh, Paint::Ash, Section::POLE),
    ];
    for x in [-2.6, -0.4, 1.8, 3.] {
        pieces.push(sphere([0.3, 0.3, 0.3], [x, 2.15, 0.], Paint::Gourd));
    }
    made("hanging net", pieces).first(&[Paint::DarkWood, Paint::Wood, Paint::Gourd])
}

/// A lighthouse lamp: a glowing lantern behind iron bars, on a base under a conical cap.
fn lighthouse_lamp() -> Made {
    let mut pieces = vec![
        post(3., 0.5, [0., 0.25, 0.], Paint::Iron),
        post(2.2, 3.4, [0., 2.2, 0.], Paint::Glow),
        post(1., 1.4, [0., 2.2, 0.], Paint::Shining("#fff4c8", 90)),
        post(2.6, 0.2, [0., 3.95, 0.], Paint::Bronze),
        cone([3., 1.6, 3.], [0., 4.7, 0.], Paint::Iron),
        sphere([0.4, 0.4, 0.4], [0., 5.4, 0.], Paint::Bronze),
    ];
    for k in 0..6 {
        let (s, c) = (k as f64 * TAU / 6.).sin_cos();
        pieces.push(post(0.12, 3.4, [c * 1.2, 2.2, s * 1.2], Paint::Iron));
    }
    made("lighthouse lamp", pieces)
        .first(&[Paint::Iron, Paint::Glow, Paint::Bronze])
        .with(
            "light",
            json!({"color": "#ffb86b", "motion": "steady", "night": true, "radius": 80, "strength": 2, "at": [0, 2.2, 0]}),
        )
}

/// A lobster pot: a netted dome over a plank base, a hoop handle, a buoy rope.
fn lobster_pot() -> Made {
    let hoops: Vec<_> = [-0.9, 0., 0.9]
        .into_iter()
        .map(|x| {
            tube(
                (0..=8)
                    .map(|i| {
                        let a = i as f64 * PI / 8.;
                        [x, 0.1 + a.sin() * 1.15, a.cos() * 0.75, 0.05]
                    })
                    .collect(),
            )
        })
        .collect();
    let mut r = Steady::named("harbour/lobster pot");
    made(
        "lobster pot",
        vec![
            cuboid([2.6, 0.1, 1.6], [0., 0.05, 0.], Paint::Weathered).wearing(Material::Planks, 0.5),
            sphere([2.4, 2.4, 1.5], [0., 0.1, 0.], Paint::Ash),
            tubes(&hoops, Paint::DarkWood, Section::POLE),
            rod(0.1, 2.6, [0., 1.33, 0.], Paint::DarkWood, 0., 0.),
            coil(&mut r, 2, 0.9, 0.06, [1.6, 0., 0.6]),
        ],
    )
    .first(&[Paint::Weathered, Paint::Ash, Paint::DarkWood])
}

/// Wicker pots stacked three high, their mouths and hoops showing.
fn lobster_pot_stack() -> Made {
    let mut pieces = vec![];
    for [x, y] in [[-1.5, 1.], [1.5, 1.], [0., 3.]] {
        pieces.push(
            post(2.4, 2., [x, y, 0.], Paint::Straw)
                .tapered(0.8)
                .wearing(Material::Thatch, 0.6),
        );
        pieces.push(post(2.45, 0.15, [x, y - 0.6, 0.], Paint::OldStraw));
        pieces.push(post(2.2, 0.15, [x, y + 0.5, 0.], Paint::OldStraw));
        pieces.push(post(0.9, 0.12, [x, y + 1.0, 0.], Paint::DarkWood));
    }
    made("lobster pot stack", pieces).first(&[Paint::Straw, Paint::OldStraw])
}

/// A broken mast lying on the ground: its spar with a snapped end, a yard across it, rope
/// tangled over it.
fn mast_section() -> Made {
    let mut r = Steady::named("harbour/mast section");
    made(
        "mast section",
        vec![
            rod(1., 17., [0.5, 0.5, 0.], Paint::DarkWood, 0., 0.).wearing(Material::Grain, 2.),
            cone([1., 1., 1.], [-8.4, 0.5, 0.], Paint::PaleWood).turned([0., 0., 90.]),
            post(1.1, 0.25, [5.5, 0.5, 0.], Paint::Iron).turned([0., 0., 90.]),
            rod(0.4, 7., [2., 0.6, 1.], Paint::Wood, 70., 0.),
            coil(&mut r, 2, 2., 0.12, [-3., 0., 1.6]),
            coil(&mut r, 1, 1.6, 0.12, [0., 0., 1.7]),
            tubes(
                &[wavering_rope([3., 0.15, 0.8], [7., 0.1, 2.6])],
                Paint::Rope,
                Section::POLE,
            ),
        ],
    )
    .first(&[Paint::DarkWood, Paint::Rope])
}

/// A rope trailing from `from` to `to` along the ground.
fn wavering_rope(from: [f64; 3], to: [f64; 3]) -> Tube {
    tube(wavering(from, to, 8, 0.4, 0.1, 3.))
}

/// A ship's fighting top set down on the quay: its planked platform on crosstrees, rails on
/// posts round it.
fn mast_top() -> Made {
    let mut pieces = vec![
        cuboid([12., 0.5, 10.], [0., 0.25, 0.], Paint::Wood).wearing(Material::Planks, 1.5),
        cuboid([16., 0.5, 0.8], [0., -0.35 + 0.3, 3.], Paint::DarkWood),
        cuboid([16., 0.5, 0.8], [0., -0.35 + 0.3, -3.], Paint::DarkWood),
        cuboid([2.4, 0.55, 2.4], [0., 0.28, 0.], Paint::DarkWood),
    ];
    for [x, z] in [
        [-5.85, -4.85],
        [5.85, -4.85],
        [-5.85, 4.85],
        [5.85, 4.85],
        [0., -4.85],
        [0., 4.85],
    ] {
        pieces.push(cuboid([0.3, 3., 0.3], [x, 1.5, z], Paint::DarkWood));
    }
    pieces.push(cuboid([12., 0.2, 0.2], [0., 2.9, -4.85], Paint::DarkWood));
    pieces.push(cuboid([12., 0.2, 0.2], [0., 2.9, 4.85], Paint::DarkWood));
    pieces.push(cuboid([12., 0.15, 0.15], [0., 1.6, -4.85], Paint::Rope));
    pieces.push(cuboid([12., 0.15, 0.15], [0., 1.6, 4.85], Paint::Rope));
    made("mast top", pieces).first(&[Paint::DarkWood, Paint::Wood])
}

/// A mooring post: a tarred pile with a rope looped twice round it.
fn mooring_post() -> Made {
    let mut r = Steady::named("harbour/mooring post");
    made(
        "mooring post",
        vec![
            post(1., 5.8, [0., 2.9, 0.], Paint::DarkWood).wearing(Material::Grain, 1.5),
            sphere([1., 0.4, 1.], [0., 5.8, 0.], Paint::DarkWood),
            coil(&mut r, 3, 1.25, 0.14, [0., 3.9, 0.]),
            post(1.08, 0.1, [0., 1.2, 0.], Paint::Moss),
        ],
    )
    .first(&[Paint::DarkWood, Paint::Rope])
}

/// A heap of net with its corks and glass floats.
fn net_pile() -> Made {
    let mut pieces = vec![
        sphere([4., 1.4, 3.4], [0., 0.3, 0.], Paint::Ash).wearing(Material::Burlap, 0.4),
        sphere([2.2, 0.9, 1.8], [0.9, 0.5, -0.4], Paint::Ash).wearing(Material::Burlap, 0.4),
    ];
    for (k, [x, z]) in [[-1., 0.8], [1.1, 0.5], [0.2, -1.], [-1.4, -0.4]]
        .into_iter()
        .enumerate()
    {
        let paint = if k % 2 == 0 { Paint::Teal } else { Paint::Gourd };
        pieces.push(sphere([0.4, 0.4, 0.4], [x, 0.78, z], paint));
    }
    made("net pile", pieces).first(&[Paint::Ash, Paint::Teal, Paint::Gourd])
}

/// A pair of oars laid side by side: looms, blades and grips.
fn pair_of_oars() -> Made {
    let mut pieces = vec![];
    for (z, yaw) in [(-0.45, 2.), (0.45, -3.)] {
        pieces.push(rod(0.22, 7.2, [-0.8, 0.13, z], Paint::LightWood, yaw, 0.));
        pieces.push(cuboid([2.4, 0.1, 0.6], [3.6, 0.1, z], Paint::LightWood).turned([yaw, 0., 0.]));
        pieces.push(rod(0.25, 1.1, [-4., 0.13, z], Paint::DarkWood, yaw, 0.));
    }
    made("pair of oars", pieces).first(&[Paint::LightWood, Paint::DarkWood])
}

/// A pier section: a plank deck on stringers over six piles, bracing between them.
fn pier_section() -> Made {
    let mut pieces = vec![
        cuboid([8., 0.4, 16.], [0., 5.8, 0.], Paint::Weathered).wearing(Material::Planks, 1.),
        cuboid([0.5, 0.5, 16.], [-3.6, 5.35, 0.], Paint::DarkWood),
        cuboid([0.5, 0.5, 16.], [3.6, 5.35, 0.], Paint::DarkWood),
    ];
    for x in [-3.6, 3.6] {
        for z in [-7., 0., 7.] {
            pieces.push(post(0.9, 7., [x, 3.5, z], Paint::DarkWood).wearing(Material::Grain, 1.5));
            pieces.push(post(0.95, 1.2, [x, 0.6, z], Paint::Moss));
        }
        pieces.push(cuboid([0.25, 0.4, 9.2], [x, 3.3, -3.5], Paint::DarkWood).turned([0., 35., 0.]));
        pieces.push(cuboid([0.25, 0.4, 9.2], [x, 3.3, 3.5], Paint::DarkWood).turned([0., -35., 0.]));
    }
    made("pier section", pieces).first(&[Paint::Weathered, Paint::DarkWood])
}

/// A neat coil of rope, flat on the ground, its end tucked.
fn rope_coil() -> Made {
    let mut r = Steady::named("harbour/rope coil");
    made("rope coil", vec![coil(&mut r, 4, 2.4, 0.13, [0., 0., 0.])]).first(&[Paint::Rope])
}

/// A rowboat: a clinker hull painted at the gunwale, its floorboards and thwarts, oars shipped
/// in the rowlocks.
fn rowboat() -> Made {
    made(
        "rowboat",
        vec![
            tubes(
                &strakes(10., 3.6, 1.5, 0.35, 5, 0.25, false),
                Paint::Weathered,
                Section::POLE,
            ),
            tubes(
                &gunwale([10., 3.7, 1.5, 0.35], 0.25, 0.26),
                Paint::Blue,
                Section::POLE,
            ),
            sphere([7., 0.2, 2.], [0., 0.45, 0.], Paint::DarkWood),
            cuboid([0.7, 0.14, 3.2], [0.8, 1.35, 0.], Paint::Wood),
            cuboid([0.7, 0.14, 3.], [-1.6, 1.35, 0.], Paint::Wood),
            cuboid([1.6, 0.14, 2.6], [-3.6, 1.45, 0.], Paint::Wood),
            rod(0.15, 7., [0., 1.8, 1.4], Paint::LightWood, -18., -6.),
            rod(0.15, 7., [0., 1.8, -1.4], Paint::LightWood, 18., -6.),
            cuboid([1.8, 0.1, 0.5], [3.3, 1.45, 2.45], Paint::LightWood).turned([-18., 0., -6.]),
            cuboid([1.8, 0.1, 0.5], [3.3, 1.45, -2.45], Paint::LightWood).turned([18., 0., -6.]),
        ],
    )
    .first(&[Paint::Weathered, Paint::Wood, Paint::Blue])
}

/// A carved figurehead: a robed maiden leaning forward from her block, gilt in her hair and at
/// her hem.
fn figurehead() -> Made {
    made(
        "ship's figurehead",
        vec![
            wedge([1.8, 1., 1.], [0., 0.5, -0.6], Paint::DarkWood),
            post(1.4, 3.2, [0., 2., 0.2], Paint::PaleWood)
                .turned([0., 25., 0.])
                .tapered(0.65)
                .wearing(Material::Grain, 0.6),
            sphere([1.5, 0.9, 1.1], [0., 3.3, 0.55], Paint::PaleWood),
            sphere([0.9, 1.1, 0.9], [0., 4.4, 0.8], Paint::PaleWood),
            sphere([1., 0.9, 1.], [0., 4.6, 0.65], Paint::Gold),
            post(1.5, 0.2, [0., 1.15, -0.05], Paint::Gold).turned([0., 25., 0.]),
            cuboid([0.3, 1.8, 0.3], [0.65, 2.9, 0.5], Paint::PaleWood).turned([0., 30., 10.]),
            cuboid([0.3, 1.8, 0.3], [-0.65, 2.9, 0.5], Paint::PaleWood).turned([0., 30., -10.]),
        ],
    )
    .first(&[Paint::PaleWood, Paint::Gold, Paint::DarkWood])
}

/// A ship's mast standing on its step: a tapered spar with iron bands, cleats and a cap.
fn ships_mast() -> Made {
    let mut pieces = vec![
        post(2.4, 29.6, [0., 14.8, 0.], Paint::DarkWood)
            .tapered(0.8)
            .wearing(Material::Grain, 3.),
        post(2.6, 0.6, [0., 0.3, 0.], Paint::Wood),
        post(2.2, 0.4, [0., 29.8, 0.], Paint::Wood),
    ];
    for (d, y) in [(2.5, 6.2), (2.3, 18.2), (2.1, 28.2)] {
        pieces.push(post(d, 0.4, [0., y, 0.], Paint::Iron));
    }
    for k in 0..4 {
        let (s, c) = (k as f64 * TAU / 4.).sin_cos();
        pieces.push(
            cuboid([0.3, 0.3, 0.8], [c * 1.25, 4., s * 1.25], Paint::Wood).turned([
                -(k as f64) * 90.,
                0.,
                0.,
            ]),
        );
    }
    made("ship's mast", pieces).first(&[Paint::DarkWood, Paint::Iron])
}

/// A ship's wheel on its pedestal: a rim of felloes, spokes running out to handles, a brass hub.
fn ships_wheel() -> Made {
    let mut pieces = vec![
        cuboid([0.9, 0.3, 0.9], [0., 0.15, 0.], Paint::DarkWood),
        cuboid([0.7, 3.2, 0.7], [0., 1.75, 0.], Paint::DarkWood).wearing(Material::Grain, 1.),
        cuboid([0.9, 0.5, 1.1], [0., 3.4, 0.2], Paint::DarkWood),
        zrod(0.2, 0.6, [0., 4.3, 0.2], Paint::Bronze),
        tubes(&[ring_z([0., 4.3, 0.5], 1.15, 0.1)], Paint::Wood, Section::POLE),
        zrod(0.7, 0.3, [0., 4.3, 0.5], Paint::Bronze),
    ];
    let mut spokes = vec![];
    for k in 0..8 {
        let (s, c) = (k as f64 * TAU / 8.).sin_cos();
        spokes.push(tube(vec![
            [0., 4.3, 0.5, 0.07],
            [c * 1.5, 4.3 + s * 1.5, 0.5, 0.07],
        ]));
        spokes.push(tube(vec![
            [c * 1.4, 4.3 + s * 1.4, 0.5, 0.1],
            [c * 1.7, 4.3 + s * 1.7, 0.5, 0.09],
        ]));
    }
    pieces.push(tubes(&spokes, Paint::Wood, Section::POLE));
    made("ship's wheel", pieces).first(&[Paint::DarkWood, Paint::Wood, Paint::Bronze])
}

/// A ring round the z axis, `r` round, `t` thick.
fn ring_z([x, y, z]: [f64; 3], r: f64, t: f64) -> Tube {
    tube(
        (0..=20)
            .map(|i| {
                let (s, c) = (i as f64 * TAU / 20.).sin_cos();
                [x + c * r, y + s * r, z, t]
            })
            .collect(),
    )
}

/// Shrouds: five ropes from deadeyes on a chainwale up to the masthead, ratlines across them.
fn shrouds() -> Made {
    let top = |x: f64| [x * 0.3, 22., -20.];
    let mut ropes = vec![];
    let mut eyes = vec![];
    for x in [-3.5, -1.75, 0., 1.75, 3.5] {
        let [tx, ty, tz] = top(x);
        ropes.push(tube(vec![[x, 1.3, 0., 0.09], [tx, ty, tz, 0.09]]));
        eyes.push(zrod(0.5, 0.2, [x, 1.0, 0.], Paint::DarkWood).turned([0., 90., 0.]));
    }
    let mut lines = vec![];
    for k in 0..8 {
        let f = (k as f64 + 1.) * 2.5 / 21.5;
        let y = 1.3 + f * 20.7;
        let z = -20. * f;
        let w = 3.5 - (3.5 - 1.05) * f;
        lines.push(tube(vec![[-w, y, z, 0.05], [w, y, z, 0.05]]));
    }
    let mut pieces = vec![
        cuboid([13., 0.5, 0.6], [0., 0.25, 0.], Paint::DarkWood).wearing(Material::Grain, 1.),
        tubes(&ropes, Paint::Char, Section::POLE),
        tubes(&lines, Paint::Rope, Section::POLE),
    ];
    pieces.extend(eyes);
    made("shrouds", pieces).first(&[Paint::Rope, Paint::DarkWood, Paint::Char])
}

/// A square sail hung from its yard and billowing, its seams and reef points showing, a lower
/// yard along its foot.
fn square_sail() -> Made {
    let mut pieces = vec![
        rod(0.9, 48., [0., 19.5, 0.], Paint::DarkWood, 0., 0.)
            .tapered(0.7)
            .wearing(Material::Grain, 3.),
        rod(0.3, 44., [0., 0.4, 0.], Paint::DarkWood, 0., 0.),
    ];
    let belly = |y: f64| [y, 0.3 + 1.6 * (PI * (19.2 - y) / 18.8).sin()];
    for k in 0..5 {
        let [y0, z0] = belly(19.2 - k as f64 * 3.76);
        let [y1, z1] = belly(19.2 - (k + 1) as f64 * 3.76);
        let long = (y0 - y1).hypot(z1 - z0) + 0.3;
        let pitch = -(z1 - z0).atan2(y0 - y1).to_degrees();
        pieces.push(
            cuboid(
                [44., long, 0.15],
                [0., (y0 + y1) / 2., (z0 + z1) / 2.],
                Paint::Cloth,
            )
            .turned([0., pitch, 0.]),
        );
    }
    let mut points = vec![];
    for k in 0..11 {
        let x = -20. + k as f64 * 4.;
        points.push(tube(vec![[x, 18.8, 0.4, 0.05], [x, 18.2, 0.55, 0.05]]));
    }
    pieces.push(tubes(&points, Paint::Rope, Section::POLE));
    made("square sail", pieces).first(&[Paint::DarkWood, Paint::Cloth])
}

/// A steering oar on its post: a long loom raking down to a broad blade, a tiller bar, a rope
/// lashing at the pivot.
fn steering_oar() -> Made {
    made(
        "steering oar",
        vec![
            post(0.6, 4.4, [0., 2.2, 0.], Paint::DarkWood).wearing(Material::Grain, 1.),
            post(0.4, 16., [-3., 3.4, 0.], Paint::Wood).turned([0., 0., 106.]),
            cuboid([3., 0.15, 1.], [-10.6, 1.2, 0.], Paint::Wood)
                .turned([0., 0., 16.])
                .wearing(Material::Grain, 1.),
            zrod(0.7, 0.4, [0., 4.4, 0.], Paint::Rope),
            cuboid([0.25, 1.4, 0.25], [4.6, 5.6, 0.], Paint::Wood).turned([0., 0., -20.]),
        ],
    )
    .first(&[Paint::DarkWood, Paint::Wood])
}

/// A boat's thwart: a seat plank on two board legs, a brace and knees under it.
fn thwart() -> Made {
    made(
        "thwart",
        vec![
            cuboid([4.8, 0.25, 0.9], [0., 1.43, 0.], Paint::Wood).wearing(Material::Grain, 1.),
            cuboid([0.25, 1.3, 0.6], [-2.1, 0.65, 0.], Paint::DarkWood),
            cuboid([0.25, 1.3, 0.6], [2.1, 0.65, 0.], Paint::DarkWood),
            cuboid([4.0, 0.2, 0.2], [0., 0.4, 0.], Paint::DarkWood),
            wedge([0.6, 0.6, 0.2], [-1.7, 1.0, 0.], Paint::DarkWood).turned([0., 0., 180.]),
            wedge([0.6, 0.6, 0.2], [1.7, 1.0, 0.], Paint::DarkWood).turned([180., 0., 180.]),
        ],
    )
    .first(&[Paint::Wood, Paint::DarkWood])
}

/// A chart table with a treasure map spread on it, weighted by a dagger and a candle, its route
/// marked in red.
fn treasure_map_table() -> Made {
    let mut pieces = vec![cuboid([4.4, 0.25, 3.], [0., 2.67, 0.], Paint::Wood).wearing(Material::Planks, 1.)];
    for [x, z] in [[-1.95, -1.25], [1.95, -1.25], [-1.95, 1.25], [1.95, 1.25]] {
        pieces.push(cuboid([0.3, 2.55, 0.3], [x, 1.27, z], Paint::DarkWood));
    }
    pieces.extend([
        cuboid([3., 0.1, 2.1], [0., 2.83, 0.], Paint::PaleWood).turned([8., 0., 0.]),
        zrod(0.3, 2.1, [-1.5, 2.9, 0.], Paint::PaleWood).turned([8., 90., 0.]),
        zrod(0.3, 2.1, [1.5, 2.9, 0.], Paint::PaleWood).turned([8., 90., 0.]),
        tubes(
            &[tube(vec![
                [-1., 2.89, -0.5, 0.05],
                [-0.3, 2.89, 0.1, 0.05],
                [0.1, 2.89, -0.4, 0.05],
                [0.4, 2.89, 0.3, 0.05],
            ])],
            Paint::Red,
            Section::POLE,
        ),
        cuboid([0.25, 0.1, 0.25], [0.4, 2.9, 0.3], Paint::Red).turned([45., 0., 0.]),
        cuboid([0.9, 0.1, 0.14], [-0.6, 2.92, 0.7], Paint::Steel).turned([-20., 0., 0.]),
        cuboid([0.3, 0.12, 0.3], [-0.15, 2.92, 0.86], Paint::Bronze).turned([-20., 0., 0.]),
        post(0.3, 0.3, [1.3, 2.95, -0.6], Paint::Cloth),
    ]);
    made("treasure map table", pieces).first(&[Paint::Wood, Paint::PaleWood, Paint::Red])
}

/// A boat turned over on two trestles to be tarred, its keel up.
fn upturned_boat() -> Made {
    made(
        "upturned boat",
        vec![
            tubes(
                &strakes(10., 3.8, 1.2, 0.2, 5, 1.72, true),
                Paint::Slate,
                Section::POLE,
            ),
            cuboid([1., 0.6, 1.6], [-3., 0.3, 0.], Paint::DarkWood),
            cuboid([1., 0.6, 1.6], [3., 0.3, 0.], Paint::DarkWood),
            post(0.9, 0.5, [4.3, 0.25, 1.9], Paint::Char).tapered(0.9),
            sphere([0.7, 0.12, 0.7], [4.3, 0.5, 1.9], Paint::Coals),
        ],
    )
    .first(&[Paint::Slate, Paint::DarkWood])
}

/// A wrecked hull half sunk in sand: its keel, ribs curving up, a few strakes left on one side.
fn wrecked_hull() -> Made {
    let mut ribs = vec![];
    for (k, x) in [-5f64, -2.5, 0., 2.5, 5.].into_iter().enumerate() {
        let w = 2.6 - x.abs() * 0.12;
        let tall = if k % 2 == 0 { 5.2 } else { 4.4 };
        for side in [-1., 1.] {
            let h = if side > 0. { tall * 0.9 } else { tall };
            ribs.push(tube(
                (0..=5)
                    .map(|i| {
                        let a = i as f64 / 5. * FRAC_PI_2;
                        [x, 0.3 + h * (1. - a.cos()), side * w * a.sin(), 0.22]
                    })
                    .collect(),
            ));
        }
    }
    let hull = |z: f64, y: f64, long: f64, roll: f64| {
        cuboid([long, 0.8, 0.25], [-1. + long * 0.05, y, z], Paint::Weathered)
            .turned([0., 0., roll])
            .wearing(Material::Grain, 1.)
    };
    made(
        "wrecked hull",
        vec![
            rod(0.8, 15., [0., 0.3, 0.], Paint::DarkWood, 0., 0.).wearing(Material::Grain, 2.),
            post(0.7, 5., [7.4, 2.4, 0.], Paint::DarkWood).turned([0., 0., -15.]),
            tubes(&ribs, Paint::DarkWood, Section::POLE),
            hull(-2.75, 1.4, 14., 8.),
            hull(-3.0, 2.2, 12., 6.),
            hull(-3.1, 3.0, 9., 4.),
            hull(2.6, 1.0, 9., -14.),
            hull(2.9, 1.8, 6., -10.),
            sphere([16., 1.2, 7.], [0., -0.1, 0.], Paint::WetStone),
        ],
    )
    .first(&[Paint::Weathered, Paint::DarkWood, Paint::WetStone])
}
