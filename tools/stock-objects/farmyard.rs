//! A farm and its fields: crops in rows and patches, hay, fences, pens and coops, the farmer's
//! tools, and the working parts of mills. Each keeps its old size, front (+z) and how it blocks,
//! as scenes place them. The mill parts keep their old hubs, so the mills they hang on still fit.

use crate::furniture::{legs, yawed};
use crate::kit::*;
use std::f64::consts::TAU;

const NAME: &str = "farmyard";

/// Wet dung and mud, dark and brown.
const MUCK: Paint = Paint::Fixed("#4a3a28");
/// Freshly turned earth, darker than the soil heaped from it.
const TURNED: Paint = Paint::Fixed("#5a4430");

pub fn build() -> Vec<Made> {
    let mut all = vec![
        apple_crate(),
        brake_wheel(),
        butter_churn().see_through(),
        chicken_coop(),
        cider_press(),
        corn_shock().see_through(),
        feed_trough(),
        grain_silo(),
        hen_roost().see_through(),
        large_waterwheel(),
        milk_cans(),
        millstones(),
        nesting_boxes(),
        orchard_ladder().see_through(),
        pig_pen().see_through(),
        pitchfork().see_through(),
        potato_sacks(),
        pumpkin().varying([0.9, 1.1], 0.1),
        rabbit_hutch(),
        rake().see_through(),
        round_haystack(),
        scarecrow_with_hat().see_through(),
        scythe().see_through(),
        seed_furrows().walk_through().see_through(),
        wheelbarrow_of_dung(),
        windmill_sails("windmill sails, bottom", &SAILS_BOTTOM, false)
            .walk_through()
            .see_through(),
        windmill_sails("windmill sails, top", &SAILS_TOP, true)
            .walk_through()
            .see_through(),
        windvane_post().see_through(),
    ];
    let crop = |m: Made, first: &[Paint]| {
        m.first(first)
            .varying([0.9, 1.1], 0.1)
            .walk_through()
            .see_through()
    };
    for m in set(NAME, "beanpoles", 3, |r, _| beanpoles(r)) {
        all.push(
            m.first(&[Paint::Weathered, Paint::Leaves, Paint::PaleLeaves])
                .see_through(),
        );
    }
    for m in set(NAME, "cabbages", 4, |r, k| {
        cabbages(r, [0.9, 0.93, 0.85, 0.79][k - 1], [5, 3, 4, 5][k - 1])
    }) {
        all.push(crop(m, &[Paint::Leaves, Paint::PaleLeaves]));
    }
    for m in set(NAME, "carrot tops", 3, |r, k| {
        carrots(r, [0.73, 0.92, 0.72][k - 1], [6, 4, 4][k - 1])
    }) {
        all.push(crop(m, &[Paint::Leaves, Paint::Gourd]));
    }
    for m in set(NAME, "corn", 4, |r, k| {
        corn(r, [7.42, 7.36, 7.23, 7.12][k - 1], [6, 6, 5, 5][k - 1])
    }) {
        all.push(crop(m, &[Paint::PaleLeaves, Paint::Gold, Paint::Straw]));
    }
    for m in set(NAME, "grapevines", 3, |r, _| grapevines(r)) {
        all.push(
            m.first(&[Paint::Weathered, Paint::Leaves, Paint::Plum])
                .see_through(),
        );
    }
    for m in set(NAME, "hay piles", 4, |r, k| {
        let [w, h, d] = [
            [4.84, 2.63, 3.6],
            [3.87, 2.18, 4.66],
            [5.8, 2.37, 4.91],
            [5.72, 2.89, 3.46],
        ][k - 1];
        hay_pile(r, [w, h, d])
    }) {
        all.push(m.first(&[Paint::Straw, Paint::OldStraw]).varying([0.9, 1.1], 0.1));
    }
    for m in set(NAME, "pumpkins", 4, |r, k| {
        pumpkins(r, [1.25, 1.64, 1.51, 1.68][k - 1], [2, 3, 2, 3][k - 1])
    }) {
        all.push(m.first(&[Paint::Gourd, Paint::Leaves]).varying([0.9, 1.1], 0.1));
    }
    for m in set(NAME, "rail fence", 24, |r, k| rail_fence(r, FENCES[k - 1])) {
        all.push(m.first(&[Paint::Weathered]).see_through());
    }
    for m in set(NAME, "long rail fence", 2, |_, k| long_rail_fence(k == 2)) {
        all.push(
            m.first(&[Paint::Weathered, Paint::PaleWood])
                .repeating([BAY_FT, 0., 0.])
                .see_through(),
        );
    }
    for m in set(NAME, "long stone wall", 2, |_, k| long_stone_wall(k == 2)) {
        all.push(
            m.first(&[Paint::Stone, Paint::LightStone])
                .repeating([LENGTH_FT, 0., 0.]),
        );
    }
    for m in set(NAME, "ladder", 2, |_, k| ladder(k == 2)) {
        all.push(
            m.first(&[Paint::Weathered, Paint::PaleWood])
                .repeating([0., RUNG_FT, 0.])
                .ladder([0., 0., 2.5], [0., 0., -2.])
                .see_through(),
        );
    }
    for m in set(NAME, "wheat", 4, |r, k| wheat(r, [3.37, 3.39, 3.37, 3.38][k - 1])) {
        all.push(crop(m, &[Paint::Straw, Paint::Gold]));
    }
    all
}

/// A crate of slats with dark corner posts, heaped with apples.
fn apple_crate() -> Made {
    let r = &mut Steady::named("farmyard/apple crate");
    let mut pieces = vec![
        cuboid([2.7, 1.3, 1.9], [0., 0.65, 0.], Paint::LightWood).wearing(Material::Boards, 0.6),
        cuboid([2.5, 0.1, 1.7], [0., 1.25, 0.], Paint::Wood),
    ];
    for x in [-1.3, 1.3] {
        for z in [-0.9, 0.9] {
            pieces.push(cuboid([0.22, 1.4, 0.22], [x, 0.7, z], Paint::DarkWood));
        }
    }
    for k in 0..10 {
        let (x, z) = (
            -0.9 + (k % 4) as f64 * 0.6 + r.next(-0.1, 0.1),
            -0.45 + (k / 4) as f64 * 0.45,
        );
        let y = if k >= 8 { 1.62 } else { 1.45 };
        let paint = if k % 5 == 3 { Paint::Gourd } else { Paint::Red };
        pieces.push(sphere(
            [0.55, 0.5, 0.55],
            [x + if k >= 8 { 0.3 } else { 0. }, y, z],
            paint,
        ));
    }
    made("apple crate", pieces).first(&[Paint::LightWood, Paint::Red, Paint::DarkWood])
}

/// Three bean poles leaned together and tied, vines winding up them in leaf.
fn beanpoles(r: &mut Steady) -> Vec<Piece> {
    let mut pieces = vec![];
    let mut vines = vec![];
    for (k, x) in [-1.2, 0., 1.2].into_iter().enumerate() {
        let tip = [-7., 0., 7.][k];
        pieces.push(post(0.14, 6., [x, 3., 0.], Paint::Weathered).turned([0., 0., tip]));
        let spin = r.next(0., TAU);
        let pts: Vec<[f64; 4]> = (0..=14)
            .map(|i| {
                let y = 0.1 + i as f64 * 0.36;
                let a = spin + i as f64 * 0.9;
                let lean = -tip.to_radians().sin() * (y - 3.);
                [x + lean + a.cos() * 0.12, y, a.sin() * 0.12, 0.05]
            })
            .collect();
        vines.push(tube(pts));
        for y in [1.1, 2.4, 3.6, 4.7] {
            let lean = -tip.to_radians().sin() * (y - 3.);
            let jx = r.next(-0.12, 0.12);
            pieces.push(sphere(
                [0.6, 0.55, 0.55],
                [x + lean + jx, y, r.next(-0.1, 0.1)],
                Paint::Leaves,
            ));
        }
        let lean = -tip.to_radians().sin() * (2.9 - 3.);
        pieces.push(sphere(
            [0.14, 0.45, 0.14],
            [x + lean + 0.25, 2.9, 0.2],
            Paint::PaleLeaves,
        ));
    }
    pieces.push(tubes(&vines, Paint::Leaves, Section::POLE));
    pieces
}

/// A mill's brake wheel: a toothed wheel on its shaft, the shaft carried between two posts.
fn brake_wheel() -> Made {
    let mut pieces = vec![
        zrod(10., 0.5, [0., 6.5, 0.], Paint::Wood).wearing(Material::Grain, 3.),
        zrod(8.4, 0.6, [0., 6.5, 0.], Paint::DarkWood),
        zrod(7.4, 0.7, [0., 6.5, 0.], Paint::Wood).wearing(Material::Grain, 3.),
        zrod(1.2, 12., [0., 6.5, -4.5], Paint::DarkWood),
        zrod(1.8, 0.9, [0., 6.5, 0.], Paint::Worn),
        cuboid([1., 6., 1.], [0., 3., 2.2], Paint::DarkWood),
        cuboid([1., 6., 1.], [0., 3., -8.], Paint::DarkWood),
        cuboid([1.6, 0.4, 1.4], [0., 6.0, 2.2], Paint::Wood),
        cuboid([1.6, 0.4, 1.4], [0., 6.0, -8.], Paint::Wood),
    ];
    for k in 0..4 {
        pieces.push(cuboid([0.5, 7., 0.75], [0., 6.5, 0.], Paint::DarkWood).turned([0., 0., k as f64 * 45.]));
    }
    for k in 0..16 {
        let a = k as f64 * TAU / 16.;
        pieces.push(
            cuboid(
                [0.35, 0.5, 0.6],
                [a.cos() * 5.15, 6.5 + a.sin() * 5.15, -0.55],
                Paint::LightWood,
            )
            .turned([0., 0., a.to_degrees()]),
        );
    }
    made("brake wheel", pieces).first(&[Paint::Wood, Paint::DarkWood, Paint::LightWood])
}

/// A butter churn: a tapered barrel in iron hoops, its lid, and the dasher standing up through it.
fn butter_churn() -> Made {
    let pieces = vec![
        post(1.8, 3., [0., 1.5, 0.], Paint::RedWood)
            .tapered(0.75)
            .wearing(Material::Grain, 1.),
        post(1.82, 0.15, [0., 0.5, 0.], Paint::Worn),
        post(1.5, 0.15, [0., 2.5, 0.], Paint::Worn),
        post(1.45, 0.15, [0., 3.05, 0.], Paint::LightWood),
        post(0.16, 2.4, [0., 4.2, 0.], Paint::LightWood),
        rod(0.14, 0.7, [0., 5.3, 0.], Paint::DarkWood, 0., 0.),
    ];
    made("butter churn", pieces).first(&[Paint::RedWood, Paint::Worn, Paint::LightWood])
}

/// Heads of cabbage `h` tall at most, `n` of them: loose outer leaves round a pale heart.
fn cabbages(r: &mut Steady, h: f64, n: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    for k in 0..n {
        let [x, z] = if k == 0 {
            [0., 0.]
        } else {
            yawed(
                [r.next(0.6, 1.25), 0.],
                k as f64 * 360. / n as f64 + r.next(0., 40.),
            )
        };
        let s = if k == 0 { 1. } else { r.next(0.8, 1.) };
        let hh = h * s;
        pieces.push(
            sphere([1.35 * s, hh * 0.7, 1.35 * s], [x, hh * 0.33, z], Paint::Leaves).turned([
                r.next(0., 90.),
                0.,
                0.,
            ]),
        );
        pieces.push(sphere(
            [0.8 * s, hh * 0.55, 0.8 * s],
            [x, hh * 0.72, z],
            Paint::PaleLeaves,
        ));
        if k < 3 {
            pieces.push(
                sphere(
                    [0.6 * s, 0.12, 0.45 * s],
                    [x + 0.55 * s, 0.1, z + 0.2],
                    Paint::Leaves,
                )
                .turned([r.next(0., 180.), 0., 15.]),
            );
        }
    }
    pieces
}

/// Carrot tops, `n` of them: an orange crown at the soil, a spray of fronds above it.
fn carrots(r: &mut Steady, h: f64, n: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    let mut fronds = vec![];
    for k in 0..n {
        let [x, z] = yawed(
            [r.next(0.2, 1.1), 0.],
            k as f64 * 360. / n as f64 + r.next(0., 50.),
        );
        let hh = if k == 0 { h } else { h * r.next(0.65, 1.) };
        pieces.push(post(0.26, 0.12, [x, 0.06, z], Paint::Gourd).tapered(0.7));
        for f in 0..3 {
            let a = r.next(0., TAU) + f as f64 * 2.1;
            let out = r.next(0.12, 0.25);
            fronds.push(tube(vec![
                [x, 0.08, z, 0.05],
                [x + a.cos() * out * 0.5, hh * 0.6, z + a.sin() * out * 0.5, 0.05],
                [x + a.cos() * out, hh - 0.05, z + a.sin() * out, 0.05],
            ]));
        }
        pieces.push(sphere([0.45, hh * 0.45, 0.45], [x, hh * 0.65, z], Paint::Leaves));
    }
    pieces.push(tubes(&fronds, Paint::Leaves, Section::POLE));
    pieces
}

/// A raised chicken coop: a board house on legs, a shingled roof, a little door and its ramp.
fn chicken_coop() -> Made {
    let mut pieces = vec![
        cuboid([5., 3., 3.4], [0., 2.9, 0.], Paint::Wood).wearing(Material::Boards, 1.2),
        cuboid([5.2, 0.25, 3.6], [0., 1.45, 0.], Paint::DarkWood),
        wedge([5.6, 1.3, 2.], [0., 5.0, 1.], Paint::RoofRed).wearing(Material::Shingles, 1.5),
        wedge([5.6, 1.3, 2.], [0., 5.0, -1.], Paint::RoofRed)
            .turned([180., 0., 0.])
            .wearing(Material::Shingles, 1.5),
        cuboid([5.7, 0.2, 0.3], [0., 5.6, 0.], Paint::DarkWood),
        cuboid([1., 1.1, 0.12], [1., 2.05, 1.72], Paint::DarkWood),
        cuboid([1.2, 1.3, 0.1], [1., 2.1, 1.71], Paint::LightWood),
        cuboid([0.9, 0.6, 0.12], [-1.2, 3.2, 1.72], Paint::Fixed("#3a3028")),
        cuboid([1., 0.12, 2.2], [1., 0.75, 2.6], Paint::Weathered).turned([0., 40., 0.]),
    ];
    pieces.extend(legs([5., 3.4], 1.4, 0.3, 0., Paint::DarkWood));
    for dz in [-0.6, 0., 0.6] {
        let y = 0.75 - dz * 0.84;
        pieces.push(
            cuboid([1., 0.1, 0.12], [1., y + 0.1, 2.6 + dz * 0.77], Paint::DarkWood).turned([0., 40., 0.]),
        );
    }
    made("chicken coop", pieces).first(&[Paint::Wood, Paint::RoofRed, Paint::DarkWood])
}

/// A cider press: a bench on square legs, a slatted basket of apples, and a screw on a frame
/// turned by a bar.
fn cider_press() -> Made {
    let mut pieces = vec![
        cuboid([4., 0.4, 3.], [0., 1.4, 0.], Paint::Wood).wearing(Material::Planks, 2.),
        post(2.2, 1.8, [0., 2.5, 0.], Paint::LightWood).wearing(Material::Boards, 0.5),
        post(2.3, 0.15, [0., 1.9, 0.], Paint::Worn),
        post(2.3, 0.15, [0., 3.1, 0.], Paint::Worn),
        post(2., 0.3, [0., 3.4, 0.], Paint::DarkWood),
        cuboid([0.4, 5.2, 0.4], [-1.8, 4.2, 0.], Paint::RedWood),
        cuboid([0.4, 5.2, 0.4], [1.8, 4.2, 0.], Paint::RedWood),
        cuboid([4.2, 0.5, 0.6], [0., 6.85, 0.], Paint::RedWood),
        post(0.3, 3.2, [0., 5.1, 0.], Paint::Worn),
        rod(0.15, 2.6, [0., 5.3, 0.], Paint::DarkWood, 30., 0.),
        cuboid([1.2, 0.3, 0.3], [0., 1.3, 1.6], Paint::Wood),
        sphere([0.5, 0.2, 0.5], [2.4, 1.65, 1.], Paint::Brew),
    ];
    pieces.extend(legs([4., 3.], 1.2, 0.4, 0., Paint::DarkWood));
    for [x, z] in [[1.4, 0.9], [1.7, 0.6], [1.35, 0.4]] {
        pieces.push(sphere([0.45, 0.42, 0.45], [x, 1.8, z - 1.8], Paint::Red));
    }
    made("cider press", pieces).first(&[Paint::Wood, Paint::LightWood, Paint::Worn])
}

/// Corn plants, `n` of them, `h` tall at most: tapering stalks, arching leaves, a cob or two and
/// a tassel at the top.
fn corn(r: &mut Steady, h: f64, n: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    let mut leaves = vec![];
    for k in 0..n {
        let [x, z] = if k == 0 {
            [0., 0.]
        } else {
            yawed(
                [r.next(0.5, 1.1), 0.],
                k as f64 * 360. / n as f64 + r.next(0., 40.),
            )
        };
        let hh = if k == 0 {
            h - 0.3
        } else {
            (h - 0.3) * r.next(0.7, 0.95)
        };
        pieces.push(post(0.22, hh, [x, hh / 2., z], Paint::PaleLeaves).tapered(0.6));
        pieces.push(cone([0.3, 0.6, 0.3], [x, hh + 0.25, z], Paint::Straw));
        pieces.push(sphere([0.24, 0.75, 0.24], [x + 0.2, hh * 0.52, z], Paint::Gold).turned([0., 0., -15.]));
        for f in 0..3 {
            let y = hh * (0.3 + f as f64 * 0.2);
            let a = r.next(0., TAU);
            let (c, s) = (a.cos(), a.sin());
            leaves.push(tube(vec![
                [x, y, z, 0.1],
                [x + c * 0.5, y + 0.5, z + s * 0.5, 0.14],
                [x + c * 1., y + 0.2, z + s * 1., 0.08],
            ]));
        }
    }
    pieces.push(tubes(&leaves, Paint::Leaves, Section::plank(4.)));
    pieces
}

/// A shock of corn stalks stood together, bound round its middle, leaves showing at its top.
fn corn_shock() -> Made {
    let mut pieces = vec![
        cone([3., 5.6, 3.], [0., 2.8, 0.], Paint::Straw).wearing(Material::Thatch, 1.5),
        post(1.5, 0.3, [0., 3.2, 0.], Paint::Rope),
    ];
    let mut tips = vec![];
    for k in 0..6 {
        let a = k as f64 * TAU / 6.;
        tips.push(tube(vec![
            [a.cos() * 0.2, 4.6, a.sin() * 0.2, 0.06],
            [a.cos() * 0.5, 6., a.sin() * 0.5, 0.05],
        ]));
        pieces.push(post(
            0.12,
            0.2,
            [a.cos() * 1.35, 0.1, a.sin() * 1.35],
            Paint::OldStraw,
        ));
    }
    pieces.push(tubes(&tips, Paint::OldStraw, Section::POLE));
    made("corn shock", pieces).first(&[Paint::Straw, Paint::OldStraw, Paint::Rope])
}

/// A feed trough on end boards, its grain heaped inside.
fn feed_trough() -> Made {
    let pieces = vec![
        cuboid([5., 0.15, 1.4], [0., 1.07, 0.], Paint::Wood),
        cuboid([0.2, 1.8, 1.8], [-2.4, 0.9, 0.], Paint::DarkWood),
        cuboid([0.2, 1.8, 1.8], [2.4, 0.9, 0.], Paint::DarkWood),
        cuboid([4.6, 0.6, 0.12], [0., 1.4, -0.65], Paint::Wood).wearing(Material::Grain, 2.),
        cuboid([4.6, 0.6, 0.12], [0., 1.4, 0.65], Paint::Wood).wearing(Material::Grain, 2.),
        cuboid([4.6, 0.2, 1.2], [0., 1.4, 0.], Paint::Straw),
        sphere([3.4, 0.35, 0.9], [0., 1.5, 0.], Paint::Gold),
    ];
    made("feed trough", pieces).first(&[Paint::Wood, Paint::Gold, Paint::DarkWood])
}

/// A stone grain silo: a tall drum of blocks bound in bands, a shingled cone, a low door.
fn grain_silo() -> Made {
    let pieces = vec![
        post(8., 16., [0., 8., 0.], Paint::Limestone).wearing(Material::Blocks, 3.),
        post(8.2, 0.5, [0., 0.25, 0.], Paint::Stone),
        post(8.15, 0.3, [0., 6., 0.], Paint::LightStone),
        post(8.15, 0.3, [0., 12., 0.], Paint::LightStone),
        post(8.6, 0.4, [0., 16.1, 0.], Paint::DarkWood),
        cone([9., 4., 9.], [0., 18., 0.], Paint::RoofRed).wearing(Material::Shingles, 2.),
        cuboid([1.4, 2.8, 0.3], [0., 1.4, 3.95], Paint::DarkWood).wearing(Material::Boards, 1.),
        cuboid([1.8, 0.3, 0.35], [0., 2.9, 3.98], Paint::Stone),
        cuboid([0.8, 0.8, 0.3], [0., 13.6, 3.95], Paint::Fixed("#3a3028")),
    ];
    made("grain silo", pieces).first(&[Paint::Limestone, Paint::RoofRed, Paint::Stone])
}

/// A row of grapevines on two posts and wires, leaves heavy along them, bunches hanging.
fn grapevines(r: &mut Steady) -> Vec<Piece> {
    let mut pieces = vec![
        post(0.3, 5., [-3.6, 2.5, 0.], Paint::Weathered).wearing(Material::Grain, 1.5),
        post(0.3, 5., [3.6, 2.5, 0.], Paint::Weathered).wearing(Material::Grain, 1.5),
        rod(0.1, 7.2, [0., 4.4, 0.], Paint::Worn, 0., 0.),
        rod(0.1, 7.2, [0., 2.6, 0.], Paint::Worn, 0., 0.),
    ];
    let trunk: Vec<[f64; 4]> = (0..=8)
        .map(|i| {
            let x = -3.2 + i as f64 * 0.8;
            [
                x,
                if i == 0 {
                    0.
                } else {
                    2.65 + (i as f64 * 1.3).sin() * 0.1
                },
                0.,
                0.08,
            ]
        })
        .collect();
    pieces.push(tubes(&[tube(trunk)], Paint::Bark, Section::POLE));
    for k in 0..6 {
        let x = -3. + k as f64 * 1.2;
        let y = r.next(3.1, 3.9);
        pieces.push(sphere([1.35, 1., 0.75], [x, y, 0.], Paint::Leaves));
        pieces.push(sphere(
            [0.8, 0.6, 0.5],
            [x + 0.4, y - 0.5, 0.12],
            Paint::PaleLeaves,
        ));
        if k % 2 == 1 {
            pieces.push(
                cone([0.45, 0.7, 0.45], [x, r.next(2.1, 2.6), 0.22], Paint::Plum).turned([0., 0., 180.]),
            );
        }
    }
    pieces
}

/// A heap of loose hay `[w, h, d]`, a drift of it fallen beside.
fn hay_pile(r: &mut Steady, [w, h, d]: [f64; 3]) -> Vec<Piece> {
    let y = h - (h * 1.26) / 2.;
    vec![
        sphere([w, h * 1.26, d], [0., y.max(0.4), 0.], Paint::Straw).wearing(Material::Thatch, 1.5),
        sphere(
            [w * 0.6, h * 0.55, d * 0.6],
            [w * 0.12, h * 0.6, -d * 0.1],
            Paint::Straw,
        )
        .wearing(Material::Thatch, 1.2),
        sphere(
            [w * 0.45, 0.1, d * 0.5],
            [r.next(-1., 1.) * w * 0.3, 0., d * 0.45],
            Paint::OldStraw,
        )
        .mark(),
        sphere(
            [w * 0.4, 0.1, d * 0.42],
            [w * 0.42, 0., r.next(-0.3, 0.3) * d],
            Paint::OldStraw,
        )
        .mark(),
    ]
}

/// A hen roost: three perches stepping up and back, each on its pair of posts.
fn hen_roost() -> Made {
    let mut pieces = vec![];
    for (h, z) in [(1.5, 2.2), (3., 0.8), (4.5, -0.6)] {
        pieces.push(rod(0.25, 6.6, [0., h, z], Paint::LightWood, 0., 0.));
        pieces.push(post(0.25, h, [-3., h / 2., z], Paint::Weathered));
        pieces.push(post(0.25, h, [3., h / 2., z], Paint::Weathered));
    }
    pieces.push(rod(0.18, 3.2, [-3., 2.3, 0.8], Paint::Weathered, 90., 50.));
    pieces.push(rod(0.18, 3.2, [3., 2.3, 0.8], Paint::Weathered, 90., 50.));
    made("hen roost", pieces).first(&[Paint::LightWood, Paint::Weathered])
}

/// A large undershot waterwheel turning on its axle: two rims and their spokes, and paddles
/// all round between them.
fn large_waterwheel() -> Made {
    let ring = |x: f64, d: f64, paint: Paint| rod(d, 0.4, [x, 12., 0.], paint, 0., 0.);
    let mut pieces = vec![
        ring(-2.6, 24., Paint::DarkWood),
        ring(2.6, 24., Paint::DarkWood),
        rod(1.4, 10., [0., 12., 0.], Paint::Wood, 0., 0.),
        rod(2.4, 6., [0., 12., 0.], Paint::DarkWood, 0., 0.),
    ];
    for k in 0..4 {
        for x in [-2.6, 2.6] {
            pieces.push(cuboid([0.5, 22.5, 0.6], [x, 12., 0.], Paint::Wood).turned([0., k as f64 * 45., 0.]));
        }
    }
    for k in 0..16 {
        let a = k as f64 * TAU / 16.;
        pieces.push(
            cuboid(
                [5., 0.3, 2.6],
                [0., 12. + a.cos() * 11.4, a.sin() * 11.4],
                Paint::Weathered,
            )
            .turned([0., -(k as f64) * 22.5, 0.]),
        );
    }
    made("large waterwheel", pieces).first(&[Paint::Weathered, Paint::DarkWood, Paint::Wood])
}

/// A milk can: a tin body, a sloped shoulder, a neck and lid, a handle each side.
fn milk_can([x, z]: [f64; 2]) -> Vec<Piece> {
    vec![
        post(1.1, 1.7, [x, 0.85, z], Paint::Steel),
        post(1.14, 0.12, [x, 0.3, z], Paint::Worn),
        cone([1.1, 0.5, 1.1], [x, 1.95, z], Paint::Steel),
        post(0.5, 0.3, [x, 2.3, z], Paint::Steel),
        post(0.6, 0.12, [x, 2.48, z], Paint::Worn),
        rod(0.1, 1.4, [x, 1.6, z], Paint::Worn, 0., 0.),
    ]
}

fn milk_cans() -> Made {
    let mut pieces = milk_can([-0.7, 0.]);
    pieces.extend(milk_can([0.7, 0.2]));
    pieces.extend(milk_can([0., -1.]));
    made("milk cans", pieces).first(&[Paint::Steel, Paint::Worn])
}

/// A pair of millstones in their round case, a frame over them carrying the hopper, a chute
/// of flour at the front.
fn millstones() -> Made {
    let pieces = vec![
        post(6.4, 2.6, [0., 1.3, 0.], Paint::Wood).wearing(Material::Boards, 1.5),
        post(6.5, 0.2, [0., 2.5, 0.], Paint::DarkWood),
        post(5.6, 0.7, [0., 2.95, 0.], Paint::Stone).wearing(Material::Stone, 1.5),
        post(1.4, 0.12, [0., 3.33, 0.], Paint::Cloth),
        cuboid([0.4, 6.4, 0.4], [-2.6, 5.8, 0.], Paint::DarkWood),
        cuboid([0.4, 6.4, 0.4], [2.6, 5.8, 0.], Paint::DarkWood),
        cuboid([5.8, 0.4, 0.5], [0., 8.8, 0.], Paint::DarkWood),
        pyramid([3., 2.4, 3.], [0., 7.2, 0.], Paint::Wood)
            .turned([0., 0., 180.])
            .wearing(Material::Boards, 1.),
        post(0.3, 1.3, [0., 5.4, 0.], Paint::Wood),
        cuboid([1.4, 1., 0.8], [0., 1.7, 3.4], Paint::Wood),
        sphere([1.2, 0.5, 0.9], [0., 1.2, 3.5], Paint::Cloth),
    ];
    made("millstones", pieces).first(&[Paint::Wood, Paint::Stone, Paint::Cloth])
}

/// A rack of nesting boxes on legs: two rows of four, straw in each, a perch along the front.
fn nesting_boxes() -> Made {
    let mut pieces = vec![
        cuboid([8., 0.2, 2.], [0., 1.6, 0.], Paint::Wood),
        cuboid([8., 0.2, 2.], [0., 3.8, 0.], Paint::Wood),
        cuboid([8.2, 0.25, 2.1], [0., 6., 0.], Paint::DarkWood),
        cuboid([8., 4.6, 0.15], [0., 3.8, -0.95], Paint::Wood).wearing(Material::Boards, 1.),
        rod(0.2, 8., [0., 1.9, 1.15], Paint::LightWood, 0., 0.),
    ];
    pieces.extend(legs([8., 2.], 1.5, 0.3, 0., Paint::DarkWood));
    for x in [-3.9, -2., 0., 2., 3.9] {
        pieces.push(cuboid([0.15, 4.4, 2.], [x, 3.7, 0.], Paint::Wood));
    }
    for y in [1.9, 4.1] {
        for x in [-3., -1., 1., 3.] {
            pieces.push(sphere([1.6, 0.5, 1.6], [x, y, 0.1], Paint::Straw));
        }
    }
    made("nesting boxes", pieces).first(&[Paint::Wood, Paint::Straw, Paint::DarkWood])
}

/// An orchard ladder: two rails narrowing to the top, rungs between them.
fn orchard_ladder() -> Made {
    let mut pieces = vec![
        post(0.22, 11., [-0.8, 5.3, 0.], Paint::Weathered).turned([0., 0., 8.]),
        post(0.22, 11., [0.8, 5.3, 0.], Paint::Weathered).turned([0., 0., -6.]),
    ];
    for k in 0..6 {
        let y = 1.57 + k as f64 * 1.5;
        pieces.push(rod(
            0.15,
            1.52 - k as f64 * 0.075,
            [0.06 * (k as f64) * 0.1, y, 0.],
            Paint::LightWood,
            0.,
            0.,
        ));
    }
    made("orchard ladder", pieces).first(&[Paint::Weathered, Paint::LightWood])
}

/// A pig pen: a muddy yard fenced with two rails on round posts, a trough by one side.
fn pig_pen() -> Made {
    let mut pieces = vec![cuboid([11., 0.1, 9.], [0., 0.03, 0.], MUCK)];
    for y in [1.1, 2.3] {
        for z in [-4., 4.] {
            pieces.push(cuboid([11., 0.22, 0.22], [0., y, z], Paint::Weathered));
        }
        for x in [-5.4, 5.4] {
            pieces.push(cuboid([0.22, 0.22, 8.], [x, y, 0.], Paint::Weathered));
        }
    }
    for x in [-5.4, 0., 5.4] {
        for z in [-4., 4.] {
            pieces.push(post(0.35, 3.2, [x, 1.6, z], Paint::Weathered).wearing(Material::Grain, 1.));
        }
    }
    pieces.push(cuboid([3., 0.6, 0.9], [-2.5, 0.3, -3.2], Paint::DarkWood));
    pieces.push(cuboid([2.7, 0.1, 0.6], [-2.5, 0.58, -3.2], Paint::Brew));
    pieces.push(sphere([3., 0.15, 2.], [2., 0.07, 1.], Paint::Fixed("#3a2e20")));
    made("pig pen", pieces).first(&[Paint::Weathered, Paint::DarkWood])
}

/// A pitchfork stood on end: a long handle, an iron head and three tines.
fn pitchfork() -> Made {
    let pieces = vec![
        post(0.14, 6., [0., 3., 0.], Paint::LightWood).turned([0., 0., 6.]),
        cuboid([0.8, 0.14, 0.12], [-0.27, 6.05, 0.], Paint::Iron),
        cone([0.1, 1., 0.1], [-0.6, 6.5, 0.], Paint::Iron),
        cone([0.1, 1., 0.1], [-0.3, 6.5, 0.], Paint::Iron),
        cone([0.1, 1., 0.1], [0., 6.5, 0.], Paint::Iron),
    ];
    made("pitchfork", pieces).first(&[Paint::LightWood, Paint::Iron])
}

/// Two sacks of potatoes, tied at the neck, potatoes spilt at their feet.
fn potato_sacks() -> Made {
    let mut pieces = vec![
        sphere([2., 2.2, 1.6], [-0.8, 1.05, 0.], Paint::Canvas).wearing(Material::Burlap, 1.),
        post(0.6, 0.35, [-0.8, 2.15, 0.], Paint::Canvas).tapered(0.6),
        post(0.5, 0.12, [-0.8, 2.12, 0.], Paint::Rope),
        sphere([1.8, 2., 1.5], [0.9, 0.95, 0.2], Paint::Canvas).wearing(Material::Burlap, 1.),
        post(0.55, 0.3, [0.9, 1.97, 0.2], Paint::Canvas).tapered(0.6),
        post(0.45, 0.12, [0.9, 1.94, 0.2], Paint::Rope),
    ];
    for [x, z] in [[0., 1.2], [0.4, 1.5], [-0.35, 1.45], [0.15, 1.75]] {
        pieces.push(sphere([0.4, 0.3, 0.32], [x, 0.15, z], Paint::Food).turned([x * 90., 0., 0.]));
    }
    made("potato sacks", pieces).first(&[Paint::Canvas, Paint::Food, Paint::Rope])
}

/// A pumpkin of `d` across at `at`: ribbed lobes, a stem.
fn gourd(d: f64, [x, z]: [f64; 2], yaw: f64) -> Vec<Piece> {
    let h = d * 0.75;
    vec![
        sphere([d, h, d], [x, h / 2., z], Paint::Gourd),
        sphere([d * 0.62, h * 1.04, d * 1.06], [x, h / 2., z], Paint::Gourd).turned([yaw + 30., 0., 0.]),
        sphere([d * 1.06, h * 1.04, d * 0.62], [x, h / 2., z], Paint::Gourd).turned([yaw + 30., 0., 0.]),
        post(
            (d * 0.12).max(0.12),
            (h * 0.3).max(0.12),
            [x, h * 1.08, z],
            Paint::Bark,
        )
        .tapered(0.6),
    ]
}

/// One big pumpkin, its stem and a curling vine with leaves.
fn pumpkin() -> Made {
    let mut pieces = gourd(2.4, [0., 0.], 0.);
    let vine: Vec<[f64; 4]> = (0..=8)
        .map(|k| {
            let a = k as f64 * 0.7;
            [
                0.1 + a.sin() * 0.3 + k as f64 * 0.12,
                1.95 - k as f64 * 0.2,
                0.1 + a.cos() * 0.3,
                0.06,
            ]
        })
        .collect();
    pieces.push(tubes(&[tube(vine)], Paint::Leaves, Section::POLE));
    pieces.push(sphere([1., 0.2, 0.8], [1.2, 0.12, 0.6], Paint::Leaves).turned([30., 0., 0.]));
    pieces.push(sphere([0.9, 0.2, 0.7], [-1.1, 0.12, 0.8], Paint::Leaves).turned([-40., 0., 0.]));
    made("pumpkin", pieces).first(&[Paint::Gourd, Paint::Leaves])
}

/// `n` pumpkins, the biggest `h` tall with its stem, lying on their leaves.
fn pumpkins(r: &mut Steady, h: f64, n: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    for k in 0..n {
        let d = if k == 0 {
            h / 0.98
        } else {
            h / 0.98 * r.next(0.5, 0.8)
        };
        let [x, z] = if k == 0 {
            [0., 0.]
        } else {
            yawed([d * 0.5 + h * 0.6, 0.], k as f64 * 140. + r.next(0., 40.))
        };
        pieces.extend(gourd(d, [x, z], r.next(0., 90.)));
        pieces.push(
            sphere(
                [d * 0.7, 0.15, d * 0.55],
                [x + d * 0.5, 0.08, z + 0.2],
                Paint::Leaves,
            )
            .turned([r.next(0., 180.), 0., 0.]),
        );
    }
    pieces
}

/// A rabbit hutch on legs: a board box, a wire front to one side, a solid door, a sloped roof.
fn rabbit_hutch() -> Made {
    let mut pieces = vec![
        cuboid([5., 2., 2.2], [0., 2.6, 0.], Paint::Wood).wearing(Material::Boards, 1.),
        cuboid([3., 1.5, 0.1], [-0.8, 2.6, 1.12], Paint::Fixed("#3a3a3a")),
        cuboid([1.3, 1.6, 0.12], [1.7, 2.6, 1.13], Paint::LightWood),
        wedge([5.4, 0.5, 2.6], [0., 3.85, 0.], Paint::DarkWood).wearing(Material::Shingles, 1.),
        cuboid([0.2, 0.2, 0.12], [1.2, 2.6, 1.2], Paint::Worn),
    ];
    for k in 0..4 {
        pieces.push(cuboid(
            [0.1, 1.5, 0.12],
            [-2.1 + k as f64 * 0.85, 2.6, 1.16],
            Paint::Worn,
        ));
    }
    pieces.extend(legs([5., 2.2], 1.6, 0.3, 0., Paint::DarkWood));
    made("rabbit hutch", pieces).first(&[Paint::Wood, Paint::DarkWood, Paint::Worn])
}

/// The old rail fences' lengths and heights, and whether each had a middle post.
const FENCES: [(f64, f64, bool); 24] = [
    (10.7, 3.76, true),
    (10.35, 3.98, true),
    (11., 4.32, false),
    (10.6, 4.42, true),
    (10.51, 4.2, true),
    (10., 4.42, true),
    (10.05, 4., false),
    (11.03, 4.31, true),
    (10.13, 3.83, true),
    (9.67, 4.02, true),
    (9.88, 4.26, true),
    (11., 3.99, true),
    (10.3, 3.85, false),
    (10.36, 3.69, true),
    (10.53, 4.41, true),
    (10.41, 3.79, false),
    (9.81, 3.88, true),
    (10., 4.17, true),
    (10.23, 3.79, true),
    (10.47, 4.11, true),
    (10.01, 4.24, true),
    (9.84, 3.88, false),
    (9.97, 3.78, false),
    (10.65, 4.04, true),
];

/// A split rail fence `w` long: crooked posts, a top rail and a lower one sloping between them.
fn rail_fence(r: &mut Steady, (w, h, middle): (f64, f64, bool)) -> Vec<Piece> {
    let x = w / 2. - 0.3;
    let mut pieces = vec![];
    let mut posts = vec![(-x, h), (x, h - r.next(0., 0.35))];
    if middle {
        posts.push((r.next(-0.6, 0.6), h * r.next(0.62, 0.72)));
    }
    for (px, ph) in posts {
        pieces.push(
            cuboid([0.42, ph, 0.42], [px, ph / 2., 0.], Paint::Weathered)
                .turned([r.next(0., 80.), r.next(-3., 3.), r.next(-3., 3.)])
                .wearing(Material::Grain, 1.5),
        );
    }
    let top = h - 0.85;
    pieces.push(
        cuboid([w - 0.2, 0.34, 0.22], [0., top, 0.], Paint::Weathered)
            .turned([0., 0., r.next(-2., 2.)])
            .wearing(Material::Grain, 3.),
    );
    let slope = r.next(16., 24.) * if r.next(0., 1.) < 0.5 { -1. } else { 1. };
    pieces.push(
        cuboid(
            [w * 0.55, 0.32, 0.22],
            [r.next(-2., 2.), 1.55, 0.05],
            Paint::Weathered,
        )
        .turned([r.next(-6., 6.), 0., slope])
        .wearing(Material::Grain, 3.),
    );
    pieces
}

/// How far apart a long rail fence's posts are.
const BAY_FT: f64 = 8.;
/// How long each length of a low stone wall is.
const LENGTH_FT: f64 = 6.;
/// How far apart a ladder's rungs are.
const RUNG_FT: f64 = 2.;

/// A post-and-rail fence running east from its first post, a bay 8 ft long each segment: two rails
/// and the post at their far end. A wobbly one's posts lean and its rails waver.
fn long_rail_fence(wobbly: bool) -> Vec<Piece> {
    let lean = |seed: f64| if wobbly { wob(seed) * 2.5 } else { 0. };
    let post = |x: f64, seed: f64| {
        let turn = [
            if wobbly { wob(seed + 7.) * 25. } else { 0. },
            lean(seed),
            lean(seed + 3.),
        ];
        [
            cuboid([0.6, 3.8, 0.6], [x, 1.9, 0.], Paint::Weathered)
                .turned(turn)
                .wearing(Material::Grain, 1.5),
            pyramid([0.66, 0.35, 0.66], [x, 3.97, 0.], Paint::Weathered).turned(turn),
        ]
    };
    let mut pieces: Vec<Piece> = post(0., 1.).into_iter().collect();
    pieces.extend(post(BAY_FT, 2.).into_iter().map(Piece::each));
    for (k, y) in [1.5, 3.0].into_iter().enumerate() {
        let (from, to) = ([0.25, y, 0.], [BAY_FT - 0.25, y, 0.]);
        let rail = if wobbly {
            let to = [to[0], y + wob(k as f64 + 11.) * 0.15, 0.];
            tubes(
                &[tube(wavering(from, to, 4, 0.12, 0.22, k as f64 * 5.))],
                Paint::PaleWood,
                Section::plank(1.6),
            )
        } else {
            cuboid([BAY_FT - 0.5, 0.45, 0.3], [BAY_FT / 2., y, 0.], Paint::PaleWood)
        };
        pieces.push(rail.wearing(Material::Grain, 3.).each());
    }
    pieces
}

/// A dry stone wall running east, 6 ft a length: a footing wider than its body, and coping stones
/// on top. A wobbly one's coping stones sit uneven.
fn long_stone_wall(wobbly: bool) -> Vec<Piece> {
    let mut pieces = vec![
        cuboid([LENGTH_FT, 0.4, 2.4], [LENGTH_FT / 2., 0.2, 0.], Paint::Stone).each(),
        cuboid([LENGTH_FT, 1.6, 2.0], [LENGTH_FT / 2., 1.2, 0.], Paint::Stone)
            .wearing(Material::Stone, 2.)
            .each(),
    ];
    let mut x = 0.;
    for (k, w) in [2.2, 1.7, 2.1].into_iter().enumerate() {
        let seed = k as f64 * 3. + 20.;
        let (tilt, up, off) = if wobbly {
            (wob(seed) * 3., wob(seed + 1.) * 0.08, wob(seed + 2.) * 0.1)
        } else {
            (0., 0., 0.)
        };
        pieces.push(
            cuboid(
                [w - 0.05, 0.55, 2.3],
                [x + w / 2., 2.27 + up, off],
                Paint::LightStone,
            )
            .turned([0., 0., tilt])
            .each(),
        );
        x += w;
    }
    pieces
}

/// A ladder of chunky rails and round rungs, a rung 2 ft up each segment, the rails' tops standing
/// past the last. A wobbly one's rungs sit askew, lashed on with rope.
fn ladder(wobbly: bool) -> Vec<Piece> {
    let mut pieces = vec![];
    for x in [-1.55, 1.55] {
        pieces.push(
            cuboid([0.45, RUNG_FT, 0.4], [x, RUNG_FT / 2., 0.], Paint::Weathered)
                .wearing(Material::Grain, 1.5)
                .each(),
        );
        pieces.push(cuboid([0.45, 1.0, 0.4], [x, RUNG_FT + 0.5, 0.], Paint::Weathered).at_end());
        pieces.push(pyramid([0.5, 0.3, 0.45], [x, RUNG_FT + 1.15, 0.], Paint::Weathered).at_end());
        if wobbly {
            let lashed = lashing([x, 0.], 0.24, [RUNG_FT / 2. - 0.2, RUNG_FT / 2. + 0.25], 2., 0.06);
            pieces.push(tubes(&[tube(lashed)], Paint::Rope, Section::POLE).each());
        }
    }
    let tip = if wobbly { 3. } else { 0. };
    pieces.push(rod(0.4, 3.5, [0., RUNG_FT / 2., 0.], Paint::PaleWood, 0., tip).each());
    pieces
}

/// A wooden rake stood on end: a handle, a head and five teeth.
fn rake() -> Made {
    let mut pieces = vec![
        post(0.14, 6., [0., 3., 0.], Paint::LightWood).turned([0., 0., 4.]),
        cuboid([2., 0.18, 0.16], [-0.2, 5.97, 0.], Paint::Wood),
    ];
    for k in 0..5 {
        pieces.push(cuboid(
            [0.1, 0.4, 0.1],
            [-1. + k as f64 * 0.4, 5.7, 0.],
            Paint::Wood,
        ));
    }
    made("rake", pieces).first(&[Paint::LightWood, Paint::Wood])
}

/// A round haystack: a tapering drum of hay, a thatched cone, ropes weighted over it.
fn round_haystack() -> Made {
    let mut pieces = vec![
        post(8., 6., [0., 3., 0.], Paint::Straw)
            .tapered(0.8)
            .wearing(Material::Thatch, 2.),
        cone([6.8, 4., 6.8], [0., 8., 0.], Paint::OldStraw).wearing(Material::Thatch, 2.),
        post(1., 0.6, [0., 9.7, 0.], Paint::OldStraw),
        sphere([3., 0.6, 2.], [3.2, 0.15, 1.8], Paint::Straw),
    ];
    for k in 0..3 {
        let a = k as f64 * 60.;
        pieces.push(rod(0.12, 6.4, [0., 6.6, 0.], Paint::Rope, a, 0.).with("taper", serde_json::json!(1)));
    }
    made("round haystack", pieces).first(&[Paint::Straw, Paint::OldStraw, Paint::Rope])
}

/// A scarecrow on its pole: patched clothes on a crossbar, straw at the cuffs and collar, a sack
/// head with stitched eyes, and a floppy hat.
fn scarecrow_with_hat() -> Made {
    let pieces = vec![
        post(0.3, 7., [0., 3.5, 0.], Paint::Weathered),
        rod(0.2, 5., [0., 5., 0.], Paint::Weathered, 0., 0.),
        cuboid([1.6, 2.6, 0.7], [0., 4.3, 0.], Paint::Patch),
        cuboid([0.6, 0.6, 0.72], [0.4, 3.7, 0.02], Paint::Blue),
        rod(0.55, 3.2, [0., 5., 0.], Paint::Patch, 0., 0.),
        cone([0.5, 0.6, 0.5], [-1.9, 5., 0.], Paint::Straw).turned([0., 0., 90.]),
        cone([0.5, 0.6, 0.5], [1.9, 5., 0.], Paint::Straw).turned([0., 0., -90.]),
        cone([0.9, 0.6, 0.6], [0., 2.85, 0.], Paint::Straw).turned([0., 0., 180.]),
        sphere([1., 1.1, 1.], [0., 6.55, 0.], Paint::Canvas),
        cuboid([0.2, 0.2, 0.1], [-0.22, 6.65, 0.48], Paint::Stitching),
        cuboid([0.2, 0.2, 0.1], [0.22, 6.65, 0.48], Paint::Stitching),
        cuboid([0.5, 0.1, 0.1], [0., 6.3, 0.48], Paint::Stitching),
        post(1.7, 0.12, [0., 7.03, 0.], Paint::DarkWood).turned([0., 6., 0.]),
        cone([0.9, 0.75, 0.9], [0., 7.4, 0.], Paint::DarkWood).turned([0., 0., 8.]),
        post(0.95, 0.15, [0., 7.12, 0.], Paint::Red),
    ];
    made("scarecrow with hat", pieces).first(&[Paint::Patch, Paint::Weathered, Paint::Straw])
}

/// A scythe stood on its heel: a long curved snath, a grip, and the blade sweeping from its top.
fn scythe() -> Made {
    let snath: Vec<[f64; 4]> = (0..=6)
        .map(|k| {
            let y = k as f64;
            [(y * 0.35).sin() * 0.5 - y * 0.1, y, 0., 0.07]
        })
        .collect();
    let pieces = vec![
        tubes(&[tube(snath)], Paint::LightWood, Section::POLE),
        cuboid([1.6, 0.12, 0.4], [-0.6, 5.85, 0.], Paint::Steel).turned([0., 0., -6.]),
        cuboid([1.4, 0.12, 0.32], [-1.95, 5.62, 0.], Paint::Steel).turned([0., 0., -24.]),
        rod(0.12, 0.8, [0.3, 4., 0.3], Paint::Wood, 90., 0.),
        post(0.18, 0.3, [-0.15, 5.85, 0.], Paint::Worn),
    ];
    made("scythe", pieces).first(&[Paint::LightWood, Paint::Steel, Paint::Wood])
}

/// Furrows of turned earth on a dark patch of it, their feet fading into the ground, shoots coming
/// up along their ridges.
fn seed_furrows() -> Made {
    let mut pieces = vec![sphere([10.6, 0.1, 5.4], [0., 0., 0.], TURNED).mark()];
    for z in [-1.5, 0., 1.5] {
        pieces.push(
            sphere([9., 1.1, 1.1], [0., -0.2, z], Paint::Soil)
                .wearing(Material::Cobbles, 2.)
                .blend(0.2),
        );
        for x in [-3.6, -1.2, 1.2, 3.6] {
            pieces.push(cone([0.3, 0.4, 0.3], [x + z * 0.2, 0.4, z], Paint::PaleLeaves));
        }
    }
    made("seed furrows", pieces).first(&[Paint::Soil, Paint::PaleLeaves])
}

/// A patch of wheat `h` tall: stalks swaying out from the middle, a heavy ear on each.
fn wheat(r: &mut Steady, h: f64) -> Vec<Piece> {
    let mut stalks = vec![];
    let mut ears = vec![];
    for k in 0..28 {
        let [x, z] = yawed([r.next(0.1, 1.5), 0.], r.next(0., 360.));
        let hh = if k == 0 { h } else { h * r.next(0.8, 1.) };
        let lean = r.next(0., 0.35);
        let a = r.next(0., TAU);
        let (dx, dz) = (a.cos() * lean, a.sin() * lean);
        let ear = hh * 0.8;
        stalks.push(tube(vec![
            [x, 0., z, 0.05],
            [x + dx * 0.4, ear * 0.5, z + dz * 0.4, 0.05],
            [x + dx, ear, z + dz, 0.05],
        ]));
        ears.push(tube(vec![
            [x + dx, ear, z + dz, 0.07],
            [x + dx * 1.1, hh * 0.92, z + dz * 1.1, 0.09],
            [x + dx * 1.2, hh - 0.05, z + dz * 1.2, 0.05],
        ]));
    }
    vec![
        tubes(&stalks, Paint::Straw, Section::POLE),
        tubes(&ears, Paint::Gold, Section::POLE),
    ]
}

/// A wheelbarrow heaped with dung: a board tray, a spoked wheel at its nose, two handles and legs.
fn wheelbarrow_of_dung() -> Made {
    let pieces = vec![
        cuboid([3., 0.8, 2.2], [-0.4, 1.4, 0.], Paint::Wood).wearing(Material::Boards, 0.8),
        cuboid([3.1, 0.15, 2.3], [-0.4, 1.8, 0.], Paint::DarkWood),
        sphere([2.6, 0.8, 1.9], [-0.4, 1.8, 0.], MUCK),
        sphere([0.8, 0.4, 0.7], [-0.1, 2.15, 0.3], Paint::Straw),
        wheel(1.5, 0.25, [1.4, 0.75, 0.], Paint::Wood),
        wheel(0.4, 0.4, [1.4, 0.75, 0.], Paint::Worn),
        rod(0.16, 3.2, [-1.8, 1., -0.9], Paint::LightWood, 0., 8.),
        rod(0.16, 3.2, [-1.8, 1., 0.9], Paint::LightWood, 0., 8.),
        cuboid([0.2, 1., 0.2], [-1.6, 0.5, -0.8], Paint::DarkWood),
        cuboid([0.2, 1., 0.2], [-1.6, 0.5, 0.8], Paint::DarkWood),
    ];
    made("wheelbarrow of dung", pieces).first(&[Paint::Wood, Paint::DarkWood, Paint::LightWood])
}

/// A windmill's pair of sails: each a long stock out from the hub, and a sail of cloth on a
/// lattice of bars along it. `arms` are each stock's middle and roll, then its sail's middle and
/// roll; the bars cross the sail at its old places.
fn windmill_sails(name: &str, arms: &[([f64; 2], f64, [f64; 2], f64); 2], hub: bool) -> Made {
    let mut pieces = vec![];
    if hub {
        pieces.push(zrod(2.4, 5., [0., 0., -2.5], Paint::DarkWood));
        pieces.push(zrod(1.4, 0.4, [0., 0., 0.05], Paint::Worn));
    }
    for &([sx, sy], stock, [cx, cy], roll) in arms {
        pieces.push(post(1., 27., [sx, sy, -2.6], Paint::DarkWood).turned([0., 0., stock]));
        pieces.push(cuboid([20., 5.4, 0.15], [cx, cy, -2.6], Paint::Cloth).turned([0., 0., roll]));
        let (s, c) = roll.to_radians().sin_cos();
        for off in [-2.75, 2.75] {
            pieces.push(
                cuboid([20., 0.22, 0.25], [cx - s * off, cy + c * off, -2.8], Paint::Wood)
                    .turned([0., 0., roll]),
            );
        }
        for along in [-7.5, -2.5, 2.5, 7.5] {
            pieces.push(
                cuboid(
                    [0.25, 5.8, 0.25],
                    [cx + c * along, cy + s * along, -2.85],
                    Paint::Wood,
                )
                .turned([0., 0., roll]),
            );
        }
    }
    made(name, pieces).first(&[Paint::DarkWood, Paint::Cloth, Paint::Wood])
}

const SAILS_BOTTOM: [([f64; 2], f64, [f64; 2], f64); 2] = [
    ([-9.55, 12.95], 135., [-8.84, 9.42], 225.),
    ([9.55, 12.95], 45., [13.08, 13.66], 315.),
];
const SAILS_TOP: [([f64; 2], f64, [f64; 2], f64); 2] = [
    ([9.55, 9.55], 135., [8.84, 13.08], 45.),
    ([-9.55, 9.55], 45., [-13.08, 8.84], 135.),
];

/// A windvane on a tall post: an iron arrow with its tail, over the four arms of the compass.
fn windvane_post() -> Made {
    let pieces = vec![
        post(0.3, 12., [0., 6., 0.], Paint::Weathered).wearing(Material::Grain, 2.),
        post(0.4, 0.3, [0., 11.9, 0.], Paint::Iron),
        rod(0.1, 1.6, [0., 11.5, 0.], Paint::Iron, 0., 0.),
        rod(0.1, 1.6, [0., 11.5, 0.], Paint::Iron, 90., 0.),
        rod(0.1, 3.2, [0., 12.2, 0.], Paint::Iron, 0., 0.),
        cone([0.45, 0.6, 0.12], [1.85, 12.2, 0.], Paint::Iron).turned([0., 0., -90.]),
        wedge([1., 0.8, 0.1], [-1.5, 12.25, 0.], Paint::Iron),
        sphere([0.25, 0.25, 0.25], [0., 12.45, 0.], Paint::Gold),
    ];
    made("windvane post", pieces).first(&[Paint::Weathered, Paint::Iron])
}
