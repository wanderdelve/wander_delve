//! The wild wood's floor: webs strung between crooked branches, egg sacs, burrows and dens, a
//! hollow log, a beast's bones, berries, flowers and a ring of mushrooms. Each keeps its old size
//! and how it blocks, as worlds place them.

use crate::kit::*;
use crate::remains::{bone, skull};
use std::f64::consts::TAU;
use wanderdelve_render::objects::tubes::Tube;

/// Soot-dark, for a hole's insides.
const DARK: Paint = Paint::Fixed("#2e261e");

pub fn build() -> Vec<Made> {
    [
        animal_burrow(),
        beast_bones(),
        berry_bush().see_through(),
        hollow_log(),
        mushroom_ring().walk_through().see_through(),
        spider_egg_sacs(),
        spider_web().see_through(),
        wildflowers().walk_through().see_through(),
        wolf_den(),
    ]
    .into_iter()
    .map(|m| m.varying([0.9, 1.1], 0.1))
    .collect()
}

/// A web strung between two crooked branches stuck in the ground: spokes out from its hub, a
/// spiral round them, and anchor strands to the branches.
fn spider_web() -> Made {
    let (hub, reach) = ([0., 5.5], 3.9);
    let posts = vec![
        tube(wavering([-4.2, 0., 0.], [-4., 10., 0.1], 4, 0.25, 0.28, 11.)),
        tube(wavering([4.2, 0., 0.], [3.9, 9.6, -0.1], 4, 0.25, 0.26, 23.)),
    ];
    let spoke_end = |a: f64, f: f64| [hub[0] + a.cos() * reach * f, hub[1] + a.sin() * reach * f];
    let mut strands: Vec<Tube> = (0..12)
        .map(|k| {
            let a = k as f64 * TAU / 12. + 0.1;
            let [x, y] = spoke_end(a, 1. + wob(k as f64) * 0.08);
            tube(vec![[hub[0], hub[1], 0., 0.055], [x, y, 0., 0.055]])
        })
        .collect();
    let turns = 5.;
    let n = (turns * 12.) as usize;
    strands.push(tube(
        (0..=n)
            .map(|i| {
                let f = i as f64 / n as f64;
                let a = f * turns * TAU + 0.1;
                let [x, y] = spoke_end(a, 0.15 + f * 0.82);
                [x, y, 0., 0.055]
            })
            .collect(),
    ));
    for [x, y, px, py] in [
        [-2.9, 7.9, -4.05, 9.],
        [2.8, 8., 3.95, 8.8],
        [-3., 3., -4.15, 1.6],
        [3.1, 3.2, 4.15, 1.9],
    ] {
        strands.push(tube(vec![[x, y, 0., 0.055], [px, py, 0., 0.055]]));
    }
    made(
        "spider web",
        vec![
            tubes(&posts, Paint::Bark, Section::POLE).wearing(Material::Grain, 2.),
            tubes(&strands, Paint::Silk, Section::POLE),
        ],
    )
    .first(&[Paint::Silk, Paint::Bark])
}

/// Spider egg sacs clumped on the ground, wound with silk, a strand up from them.
fn spider_egg_sacs() -> Made {
    let mut pieces = vec![];
    let mut wraps = vec![];
    for [w, h, d, x, y, z] in [
        [1.6, 1.4, 1.4, 0., 0.6, 0.],
        [1.2, 1.1, 1.1, 1.2, 0.5, 0.5],
        [1., 0.9, 1., -0.9, 0.4, 0.8],
        [1.3, 1.2, 1.1, 0.3, 1.5, 0.2],
    ] {
        pieces.push(sphere([w, h, d], [x, y, z], Paint::Silk));
        wraps.push(tube(
            (0..=12)
                .map(|i| {
                    let f = i as f64 / 12.;
                    let a = f * 2. * TAU;
                    let out = w / 2. * (f * std::f64::consts::PI).sin() * 1.05 + 0.03;
                    [
                        x + a.cos() * out,
                        y - h / 2. + 0.1 + f * (h - 0.2),
                        z + a.sin() * out,
                        0.04,
                    ]
                })
                .collect(),
        ));
    }
    wraps.push(tube(vec![[0.3, 2.05, 0.2, 0.04], [0.5, 3.96, 0., 0.04]]));
    pieces.push(tubes(&wraps, Paint::Cloth, Section::POLE));
    made("spider egg sacs", pieces)
}

/// A burrow dug into a hump of the ground: its dark mouth at +z, a heap of the earth dug out of it
/// fading into the ground over a scatter of it, stones turned up round it, a root across its top.
/// The hump is sunk so it meets the ground with no rim.
fn animal_burrow() -> Made {
    let pieces = vec![
        sphere([8.5, 5., 6.8], [0., -1.2, 0.], Paint::Soil).ground(),
        sphere([1.9, 1.4, 0.6], [0.6, 0.62, 2.05], DARK).turned([0., -25., 0.]),
        sphere([4., 0.1, 3.], [0.6, 0., 3.], Paint::Soil).mark(),
        sphere([2.6, 0.7, 1.8], [0.6, 0., 2.9], Paint::Soil).blend(0.15),
        dodecahedron([0.8, 0.5, 0.6], [-1.8, 0.2, 2.9], Paint::Rock).turned([30., 10., 0.]),
        dodecahedron([0.6, 0.4, 0.5], [2.6, 0.15, 2.5], Paint::Rock).turned([70., 0., 10.]),
        tubes(
            &[tube(wavering(
                [-1.6, 0.95, 1.4],
                [2.4, 0.8, 1.],
                4,
                0.2,
                0.12,
                5.,
            ))],
            Paint::Bark,
            Section::POLE,
        ),
    ];
    made("animal burrow", pieces).first(&[Paint::Soil, Paint::Rock])
}

/// A beast's bones lying where it fell: a backbone, ribs arched over it, its horned skull at +x.
fn beast_bones() -> Made {
    let mut ribs = vec![];
    for k in 0..5 {
        let x = -1.8 + k as f64 * 0.9;
        for side in [-1., 1.] {
            ribs.push(tube(vec![
                [x, 0.45, side * 0.2, 0.13],
                [x + 0.15, 1.7, side * 1.1, 0.12],
                [x + 0.3, 0.9, side * 1.7, 0.11],
                [x + 0.35, 0.1, side * 1.8, 0.1],
            ]));
        }
    }
    let mut pieces = vec![
        rod(0.5, 7., [0., 0.4, 0.], Paint::Bone, 0., 0.),
        tubes(&ribs, Paint::Bone, Section::POLE),
    ];
    pieces.extend(skull(1.4, [4.2, 0.6, 0.], -90.));
    pieces.push(cuboid([1.2, 0.6, 0.6], [5.1, 0.35, 0.], Paint::Bone));
    let horns: Vec<Tube> = [-1., 1.]
        .map(|side| {
            tube(vec![
                [4.2, 1., side * 0.45, 0.16],
                [4.1, 1.8, side * 0.9, 0.12],
                [3.6, 2.4, side * 0.8, 0.05],
            ])
        })
        .to_vec();
    pieces.push(tubes(&horns, Paint::Antler, Section::POLE));
    pieces.extend(bone(2.4, 0.22, [-3.6, 0.15, 1.2], 30.));
    made("beast bones", pieces).first(&[Paint::Bone, Paint::Antler])
}

/// A berry bush: lumps of leaves, lighter on top, dotted with berries.
fn berry_bush() -> Made {
    let mut pieces = vec![
        sphere([3.6, 2.8, 3.2], [0., 1.4, 0.], Paint::Leaves),
        sphere([2.4, 2., 2.2], [1.3, 1.2, 0.8], Paint::Leaves),
        sphere([2.2, 1.8, 2.], [-1.2, 1., 0.9], Paint::Leaves),
        sphere([2.4, 1., 2.], [0.1, 2.35, 0.1], Paint::PaleLeaves),
    ];
    for [x, y, z] in [
        [1.6, 1.6, 1.3],
        [-0.5, 2.5, 1.1],
        [0.4, 2., 1.6],
        [-1.6, 1.4, 1.6],
        [1.1, 2.4, -0.9],
        [-1., 2.2, -1.2],
        [0.2, 2.85, 0.],
        [2.1, 1., 0.9],
        [-2., 1., 0.5],
    ] {
        pieces.push(sphere([0.32, 0.32, 0.32], [x, y, z], Paint::Berry));
    }
    made("berry bush", pieces).first(&[Paint::Leaves, Paint::Berry, Paint::PaleLeaves])
}

/// A fallen trunk gone hollow: bark outside, rotten dark wood within, pale rings at its ends, moss
/// along its top.
fn hollow_log() -> Made {
    let pieces = vec![
        rod(3.6, 12., [0., 1.7, 0.], Paint::Bark, 0., 0.).wearing(Material::Grain, 2.),
        rod(3.7, 0.3, [-5.9, 1.7, 0.], Paint::PaleWood, 0., 0.),
        rod(3.7, 0.3, [5.9, 1.7, 0.], Paint::PaleWood, 0., 0.),
        rod(2.6, 13., [0., 1.8, 0.], DARK, 0., 0.).hole(),
        sphere([5., 0.8, 2.4], [-1.5, 3.3, 0.], Paint::Leaves),
        sphere([2.2, 0.6, 1.6], [3., 3.3, 0.3], Paint::PaleLeaves),
    ];
    made("hollow log", pieces).first(&[Paint::Bark, Paint::Leaves, Paint::PaleWood])
}

/// A fairy ring: nine mushrooms in a circle, pale stems, red caps with pale spots.
fn mushroom_ring() -> Made {
    let mut pieces = vec![];
    for k in 0..9 {
        let a = k as f64 * TAU / 9.;
        let (x, z) = (a.cos() * 3., a.sin() * 3.);
        let tall = [0.5, 0.7, 0.9][k % 3];
        let cap = if k % 2 == 0 { 0.65 } else { 0.85 };
        pieces.push(post(0.22, tall, [x, tall / 2., z], Paint::Cloth).tapered(0.8));
        pieces.push(sphere([cap, cap * 0.5, cap], [x, tall, z], Paint::Red));
        pieces.push(sphere(
            [0.16, 0.12, 0.16],
            [x + cap * 0.15, tall + cap * 0.22, z],
            Paint::Cloth,
        ));
    }
    made("mushroom ring", pieces).first(&[Paint::Cloth, Paint::Red])
}

/// A patch of wildflowers: a tuft of grass, stems up from it, blooms of three colours.
fn wildflowers() -> Made {
    let blooms = [Paint::Gold, Paint::Violet, Paint::Cloth];
    let spots = [
        [0.8, 0.4, 1.],
        [-0.9, 0.2, 1.3],
        [0.2, -1., 1.6],
        [-0.3, 0.9, 1.],
        [1.2, -0.6, 1.3],
        [-1.3, -0.5, 1.6],
        [0.4, 1.1, 1.],
        [-0.6, -1.1, 1.3],
    ];
    let stems: Vec<Tube> = spots
        .iter()
        .enumerate()
        .map(|(k, &[x, z, h])| {
            tube(vec![
                [x * 0.8, 0.1, z * 0.8, 0.05],
                [x + wob(k as f64) * 0.15, h, z, 0.05],
            ])
        })
        .collect();
    let mut pieces = vec![
        sphere([3.6, 0.5, 3.], [0., 0.15, 0.], Paint::Leaves),
        tubes(&stems, Paint::Leaves, Section::POLE),
    ];
    for (k, [x, z, h]) in spots.into_iter().enumerate() {
        let [x, z] = [x + wob(k as f64) * 0.15, z];
        pieces.push(sphere([0.4, 0.25, 0.4], [x, h, z], blooms[k % 3]));
    }
    made("wildflowers", pieces).first(&blooms)
}

/// A wolf den: a heap of grey rock with a dark mouth at +z, bones dragged out in front of it.
fn wolf_den() -> Made {
    let mut pieces = vec![
        dodecahedron([8., 6., 6.], [-4., 2.5, 0.], Paint::Rock)
            .turned([15., 0., 0.])
            .wearing(Material::Rock, 3.),
        dodecahedron([7., 5., 6.], [3.9, 2., 0.5], Paint::Rock)
            .turned([-20., 0., 0.])
            .wearing(Material::Rock, 3.),
        dodecahedron([9., 3., 7.], [0., 4.95, 0.3], Paint::LightStone)
            .turned([40., 0., 0.])
            .wearing(Material::Rock, 3.),
        sphere([3.4, 4.4, 1.6], [0., 0.9, 1.75], DARK),
        dodecahedron([3., 1.6, 2.4], [-5.5, 0.6, 3.], Paint::Rock).turned([30., 0., 5.]),
        dodecahedron([1.6, 0.9, 1.2], [5., 0.4, 3.4], Paint::LightStone).turned([60., 0., 0.]),
    ];
    pieces.extend(bone(2., 0.25, [1.6, 0.15, 4.5], 30.));
    pieces.extend(bone(1.6, 0.25, [2.4, 0.15, 4.1], -40.));
    pieces.extend(skull(0.6, [-1.4, 0.3, 4.2], 200.));
    made("wolf den", pieces).first(&[Paint::Rock, Paint::LightStone, Paint::Bone])
}
