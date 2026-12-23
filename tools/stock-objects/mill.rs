//! A sawmill and its yard: logs piled and single, stumps, sawhorses and a saw bench, planks
//! stacked to season, a chute, a crane, a waterwheel, sawdust and bark. Each keeps its old size
//! and how it blocks.

use crate::kit::*;
use std::f64::consts::TAU;

pub fn build() -> Vec<Made> {
    vec![
        bark_heap(),
        cut_stumps().varying([0.9, 1.1], 0.1),
        log_chute(),
        log_pile(),
        plank_stack(),
        saw_bench(),
        sawdust_pile(),
        sawhorse().see_through(),
        sawhorse_with_log(),
        single_log(),
        timber_crane().see_through(),
        waterwheel(),
    ]
}

/// A log `d` across and `long` long at `at`, along z or along x: its bark, pale cut ends.
fn log(d: f64, long: f64, at: [f64; 3], along_z: bool) -> Vec<Piece> {
    if along_z {
        vec![
            zrod(d, long, at, Paint::Bark).wearing(Material::Grain, 2.),
            zrod(d * 0.92, long + 0.1, at, Paint::PaleWood),
        ]
    } else {
        vec![
            rod(d, long, at, Paint::Bark, 0., 0.).wearing(Material::Grain, 2.),
            rod(d * 0.92, long + 0.1, at, Paint::PaleWood, 0., 0.),
        ]
    }
}

/// A heap of stripped bark, curled strips lying on it.
fn bark_heap() -> Made {
    let mut pieces = vec![
        sphere([7., 2.2, 5.], [0., 0.6, 0.], Paint::Bark).wearing(Material::Thatch, 1.5),
        sphere([4., 1.6, 3.], [1.5, 1., 0.5], Paint::Bark).wearing(Material::Thatch, 1.5),
    ];
    for (k, [x, z]) in [[-1.5, 0.8], [0.5, -1.2], [2.2, 1.4], [-2.6, -0.8]]
        .into_iter()
        .enumerate()
    {
        pieces.push(
            cuboid([2.2, 0.1, 0.5], [x, 1.45 - x.abs() * 0.2, z], Paint::Wood).turned([
                k as f64 * 47.,
                0.,
                8.,
            ]),
        );
    }
    made("bark heap", pieces).first(&[Paint::Bark, Paint::Wood])
}

/// Three stumps sawn off level: bark sides, pale tops with their rings.
fn cut_stumps() -> Made {
    let mut pieces = vec![];
    for (d, h, x, z) in [(2.4, 1.6, -1.5, 0.), (1.8, 1.1, 1.4, -0.8), (2., 0.8, 0.6, 1.8)] {
        pieces.push(
            post(d, h, [x, h / 2., z], Paint::Bark)
                .tapered(0.92)
                .wearing(Material::Grain, 1.),
        );
        pieces.push(post(d * 0.92, 0.1, [x, h + 0.02, z], Paint::PaleWood));
        pieces.push(post(d * 0.45, 0.11, [x, h + 0.03, z], Paint::LightWood));
        pieces.push(sphere([d * 1.3, 0.3, d * 1.3], [x, 0.05, z], Paint::Bark));
    }
    made("cut stumps", pieces).first(&[Paint::Bark, Paint::PaleWood])
}

/// A log chute: a plank trough sloping down on trestles, a log sliding in it.
fn log_chute() -> Made {
    let slope = [0., 0., -14.];
    let mut pieces = vec![
        cuboid([20., 0.4, 3.], [0., 3.2, 0.], Paint::Wood)
            .turned(slope)
            .wearing(Material::Planks, 1.5),
        cuboid([20., 1.2, 0.3], [0., 3.8, -1.5], Paint::Wood)
            .turned(slope)
            .wearing(Material::Boards, 0.6),
        cuboid([20., 1.2, 0.3], [0., 3.8, 1.5], Paint::Wood)
            .turned(slope)
            .wearing(Material::Boards, 0.6),
        cuboid([0.6, 5.4, 0.6], [-7., 2.7, -1.6], Paint::DarkWood),
        cuboid([0.6, 5.4, 0.6], [-7., 2.7, 1.6], Paint::DarkWood),
        cuboid([0.6, 1.4, 0.6], [7., 0.7, -1.6], Paint::DarkWood),
        cuboid([0.6, 1.4, 0.6], [7., 0.7, 1.6], Paint::DarkWood),
        zrod(0.4, 3.8, [-7., 4.6, 0.], Paint::DarkWood),
        zrod(0.4, 3.8, [7., 1.2, 0.], Paint::DarkWood),
    ];
    pieces.push(rod(1.6, 6., [-2., 4.65, 0.], Paint::Bark, 0., -14.).wearing(Material::Grain, 2.));
    pieces.push(rod(1.47, 6.1, [-2., 4.65, 0.], Paint::PaleWood, 0., -14.));
    made("log chute", pieces).first(&[Paint::Wood, Paint::DarkWood, Paint::Bark])
}

/// Logs piled in a pyramid between stakes, their cut ends showing.
fn log_pile() -> Made {
    let mut pieces = vec![];
    for [x, y] in [
        [-3., 1.],
        [-1., 1.],
        [1., 1.],
        [3., 1.],
        [-2., 2.75],
        [0., 2.75],
        [2., 2.75],
        [-1., 4.5],
        [1., 4.5],
    ] {
        pieces.extend(log(2., 14., [x, y, 0.], true));
    }
    for [x, z] in [[-4.4, -5.], [4.4, -5.], [-4.4, 5.], [4.4, 5.]] {
        pieces.push(post(0.6, 2.6, [x, 1.3, z], Paint::DarkWood).tapered(0.6));
    }
    pieces.push(rod(0.4, 9.4, [0., 0.15, -5.], Paint::DarkWood, 0., 0.));
    pieces.push(rod(0.4, 9.4, [0., 0.15, 5.], Paint::DarkWood, 0., 0.));
    made("log pile", pieces).first(&[Paint::Bark, Paint::PaleWood, Paint::DarkWood])
}

/// Planks stacked to season: five layers on bearers, stickers between them.
fn plank_stack() -> Made {
    let mut pieces = vec![
        cuboid([12., 0.4, 0.4], [0., 0.2, -1.4], Paint::DarkWood),
        cuboid([12., 0.4, 0.4], [0., 0.2, 1.4], Paint::DarkWood),
    ];
    for k in 0..5 {
        let y = 0.6 + k as f64 * 0.55;
        pieces.push(
            cuboid([12., 0.4, 3.6], [k as f64 * 0.08 - 0.16, y, 0.], Paint::LightWood)
                .wearing(Material::Planks, 0.9),
        );
        if k < 4 {
            for x in [-5., 0., 5.] {
                pieces.push(cuboid([0.3, 0.15, 3.8], [x, y + 0.28, 0.], Paint::DarkWood));
            }
        }
    }
    made("plank stack", pieces).first(&[Paint::LightWood, Paint::DarkWood])
}

/// A saw bench: a plank top on four legs, a toothed round blade standing up through it on its
/// arbor, a crank wheel at the side, a plank waiting.
fn saw_bench() -> Made {
    let teeth: Vec<_> = vec![tube(
        (0..=24)
            .map(|i| {
                let a = i as f64 * TAU / 24.;
                let r = if i % 2 == 0 { 1.5 } else { 1.38 };
                [a.cos() * r, 3.2 + a.sin() * r, 0., 0.06]
            })
            .collect(),
    )];
    let mut pieces = vec![
        cuboid([8., 0.4, 3.], [0., 3., 0.], Paint::Wood).wearing(Material::Planks, 1.5),
        post(3., 0.12, [0., 3.2, 0.], Paint::Steel).turned([0., 90., 0.]),
        tubes(&teeth, Paint::Steel, Section::POLE),
        zrod(0.6, 0.6, [0., 2.4, 0.], Paint::Iron),
        zrod(0.3, 3.4, [0., 2.4, 0.], Paint::Iron),
        tubes(
            &[tube(
                (0..=16)
                    .map(|i| {
                        let a = i as f64 * TAU / 16.;
                        [a.cos() * 0.8, 2.4 + a.sin() * 0.8, 1.75, 0.08]
                    })
                    .collect(),
            )],
            Paint::Iron,
            Section::POLE,
        ),
        cuboid([0.2, 0.6, 0.2], [0.8, 2.4, 1.85], Paint::Wood),
        cuboid([3., 0.25, 1.], [-2.4, 3.33, 0.6], Paint::LightWood),
    ];
    for [x, z] in [[-3.6, -1.2], [3.6, -1.2], [-3.6, 1.2], [3.6, 1.2]] {
        pieces.push(cuboid([0.4, 2.8, 0.4], [x, 1.4, z], Paint::DarkWood));
    }
    pieces.push(cuboid([7.2, 0.3, 0.3], [0., 0.6, -1.2], Paint::DarkWood));
    made("saw bench", pieces).first(&[Paint::Wood, Paint::Steel, Paint::Iron])
}

/// Sawdust heaped in two mounds, chips of wood scattered on it.
fn sawdust_pile() -> Made {
    let mut pieces = vec![
        cone([6., 2., 6.], [0., 1., 0.], Paint::PaleWood),
        cone([3.5, 1.4, 3.5], [2.2, 0.7, 1.2], Paint::PaleWood),
        sphere([7., 0.4, 6.], [0.5, 0.05, 0.5], Paint::PaleWood),
    ];
    for (k, [x, z]) in [[1.2, -1.], [-1.6, 0.4], [0.3, 2.2], [3.2, -0.8]]
        .into_iter()
        .enumerate()
    {
        pieces.push(
            cuboid(
                [0.5, 0.1, 0.25],
                [x, 0.9 - (x.abs() + z.abs()) * 0.2, z],
                Paint::LightWood,
            )
            .turned([k as f64 * 61., 0., 10.]),
        );
    }
    made("sawdust pile", pieces).first(&[Paint::PaleWood, Paint::LightWood])
}

/// A sawhorse: a beam on four splayed legs, a brace between each pair.
fn sawhorse() -> Made {
    let mut pieces = vec![cuboid([5., 0.5, 0.5], [0., 2.95, 0.], Paint::Wood).wearing(Material::Grain, 1.)];
    for x in [-2., 2.] {
        pieces.push(cuboid([0.3, 3.2, 0.3], [x, 1.5, -0.7], Paint::DarkWood).turned([0., 20., 0.]));
        pieces.push(cuboid([0.3, 3.2, 0.3], [x, 1.5, 0.7], Paint::DarkWood).turned([0., -20., 0.]));
        pieces.push(cuboid([0.2, 0.3, 1.6], [x, 1.2, 0.], Paint::DarkWood));
    }
    made("sawhorse", pieces).first(&[Paint::Wood, Paint::DarkWood])
}

/// Two sawhorses holding a log, a bow saw left standing in its cut.
fn sawhorse_with_log() -> Made {
    let mut pieces = vec![];
    for x in [-3., 3.] {
        pieces.push(cuboid([0.5, 0.5, 4.5], [x, 2.95, 0.], Paint::Wood));
        for z in [-1.8, 1.8] {
            pieces.push(cuboid([0.3, 3.2, 0.3], [x - 0.6, 1.5, z], Paint::DarkWood).turned([0., 0., -20.]));
            pieces.push(cuboid([0.3, 3.2, 0.3], [x + 0.6, 1.5, z], Paint::DarkWood).turned([0., 0., 20.]));
        }
    }
    pieces.extend(log(1.6, 10., [0., 4., 0.], false));
    pieces.extend([
        cuboid([0.12, 1.2, 2.8], [1.2, 4.3, 0.], Paint::Steel),
        cuboid([0.2, 0.25, 3.4], [1.2, 5.35, 0.], Paint::LightWood),
        cuboid([0.2, 0.9, 0.25], [1.2, 4.95, -1.6], Paint::LightWood),
        cuboid([0.2, 0.9, 0.25], [1.2, 4.95, 1.6], Paint::LightWood),
        cuboid([0.14, 0.5, 0.14], [1.2, 3.65, 0.4], Paint::PaleWood),
    ]);
    made("sawhorse with log", pieces).first(&[Paint::Wood, Paint::Bark, Paint::PaleWood])
}

/// A single felled log, a lopped branch stub and moss on its back.
fn single_log() -> Made {
    let mut pieces = log(2.2, 16., [0., 1.05, 0.], false);
    pieces.extend([
        post(0.5, 0.5, [2.4, 2.0, 0.35], Paint::Bark).turned([0., 20., -15.]),
        post(0.45, 0.1, [2.45, 2.22, 0.42], Paint::PaleWood).turned([0., 20., -15.]),
        sphere([3., 0.4, 1.6], [-3.5, 2.05, 0.], Paint::Moss),
    ]);
    made("single log", pieces).first(&[Paint::Bark, Paint::PaleWood, Paint::Moss])
}

/// A timber crane: a mast on a footing, a boom braced out from it with a pulley at its tip, a
/// rope down to a hanging log, a winch drum on the mast.
fn timber_crane() -> Made {
    let mut pieces = vec![
        cuboid([1., 14., 1.], [0., 7., 0.], Paint::Wood).wearing(Material::Grain, 2.),
        cuboid([3., 0.6, 3.], [0., 0.3, 0.], Paint::DarkWood),
        cuboid([0.5, 2.4, 0.5], [0., 1.4, 1.1], Paint::DarkWood).turned([0., 30., 0.]),
        cuboid([0.5, 2.4, 0.5], [0., 1.4, -1.1], Paint::DarkWood).turned([0., -30., 0.]),
        post(0.7, 11., [4.6, 12.4, 0.], Paint::Wood).turned([0., 0., 105.]),
        post(0.5, 7., [2.2, 9.2, 0.], Paint::DarkWood).turned([0., 0., 145.]),
        zrod(0.6, 0.5, [9.8, 10.95, 0.], Paint::Iron),
        post(0.12, 3., [9.6, 9.4, 0.], Paint::Rope),
        post(0.12, 1.6, [9.6, 8.2, 0.], Paint::Rope),
        tubes(
            &[
                tube(vec![[9.6, 8.0, 0., 0.06], [8.8, 7.4, 0., 0.06]]),
                tube(vec![[9.6, 8.0, 0., 0.06], [10.4, 7.4, 0., 0.06]]),
            ],
            Paint::Rope,
            Section::POLE,
        ),
        zrod(0.8, 1.6, [0.9, 3., 0.], Paint::Rope),
        cuboid([0.2, 0.8, 0.2], [0.9, 3., 1.], Paint::Iron),
        post(1.2, 0.3, [0., 14.0, 0.], Paint::DarkWood),
    ];
    pieces.extend(log(1.4, 8., [9.6, 7.3, 0.], true));
    made("timber crane", pieces).first(&[Paint::Wood, Paint::Rope, Paint::Bark])
}

/// A waterwheel on its axle between two posts: rims and spokes each side, paddles all round,
/// iron bearings.
fn waterwheel() -> Made {
    let rims: Vec<_> = [-1.4, 1.4]
        .into_iter()
        .map(|z| {
            tube(
                (0..=20)
                    .map(|i| {
                        let a = i as f64 * TAU / 20.;
                        [a.cos() * 6., 8.4 + a.sin() * 6., z, 0.25]
                    })
                    .collect(),
            )
        })
        .collect();
    let mut pieces = vec![
        tubes(&rims, Paint::DarkWood, Section::POLE),
        zrod(1.6, 3.6, [0., 8.4, 0.], Paint::Iron),
        zrod(0.6, 7.5, [0., 8.4, 3.5], Paint::Iron),
        cuboid([1., 9., 1.], [0., 4.5, 6.5], Paint::DarkWood).wearing(Material::Grain, 1.5),
        cuboid([1., 9., 1.], [0., 4.5, -2.6], Paint::DarkWood).wearing(Material::Grain, 1.5),
        cuboid([1.2, 0.8, 1.2], [0., 8.6, 6.5], Paint::Iron),
        cuboid([1.2, 0.8, 1.2], [0., 8.6, -2.6], Paint::Iron),
    ];
    for k in 0..4 {
        for z in [-1.4, 1.4] {
            pieces.push(cuboid([11.6, 0.4, 0.4], [0., 8.4, z], Paint::Wood).turned([0., 0., k as f64 * 45.]));
        }
    }
    for k in 0..10 {
        let a = k as f64 * 36.;
        let (s, c) = a.to_radians().sin_cos();
        pieces.push(
            cuboid([1.8, 0.3, 3.2], [c * 6.5, 8.4 + s * 6.5, 0.], Paint::Weathered)
                .turned([0., 0., a])
                .wearing(Material::Grain, 0.8),
        );
    }
    made("waterwheel", pieces).first(&[Paint::Weathered, Paint::DarkWood, Paint::Iron])
}
