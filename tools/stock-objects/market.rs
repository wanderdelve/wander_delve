//! A market: stalls and an awning, a fruit cart, baskets of produce and fish, bolts of cloth, a
//! meat rack, a potter's table and a weighing scale. Each keeps its old size and how it blocks.

use crate::kit::*;
use crate::street::spoked_wheel;
use serde_json::json;
use std::f64::consts::{PI, TAU};
use wanderdelve_render::objects::tubes::Tube;

pub fn build() -> Vec<Made> {
    vec![
        awning(),
        cloth_bolts(),
        fish_basket(),
        fruit_cart(),
        market_stall(),
        meat_rack().see_through(),
        pottery(),
        produce_baskets(),
        weighing_scale().see_through(),
    ]
}

/// A ring lying flat, `r` round and `t` thick.
fn rim([x, y, z]: [f64; 3], r: f64, t: f64) -> Tube {
    tube(
        (0..=16)
            .map(|i| {
                let (s, c) = (i as f64 * TAU / 16.).sin_cos();
                [x + c * r, y, z + s * r, t]
            })
            .collect(),
    )
}

/// A wicker basket `d` across and `h` deep standing on `[x, y, z]`, heaped with fruit: its
/// woven side, the heap, and three fruit on top. Its rim goes in `rims`.
fn basket(d: f64, h: f64, [x, y, z]: [f64; 3], fruit: Paint, rims: &mut Vec<Tube>) -> Vec<Piece> {
    rims.push(rim([x, y + h, z], d / 2., 0.07));
    let top = y + h;
    let s = d * 0.22;
    vec![
        post(d, h, [x, y + h / 2., z], Paint::Straw)
            .tapered(1.12)
            .wearing(Material::Thatch, 0.4),
        sphere([d * 0.9, h * 0.6, d * 0.9], [x, top, z], fruit),
        sphere([s, s, s], [x - d * 0.18, top + h * 0.28, z + d * 0.1], fruit),
        sphere([s, s, s], [x + d * 0.16, top + h * 0.26, z - d * 0.12], fruit),
    ]
}

/// The shop's sight cuts under a roof from `low` to `high`, `w` wide and `d` deep.
fn cuts(low: f64, high: f64, w: f64, d: [f64; 2]) -> serde_json::Value {
    json!([
        {"along": [0, 0, 1], "outline": [[-w, low, 0], [w, low, 0], [w, high, 0], [-w, high, 0]]},
        {"along": [1, 0, 0], "outline": [[0, low, d[0]], [0, low, d[1]], [0, high, d[1]], [0, high, d[0]]]}
    ])
}

/// An awning: a sloping striped canvas on two front poles, a scalloped valance along its edge,
/// guy ropes from the poles to stakes.
fn awning() -> Made {
    let pitch = [0., -12., 0.];
    let mut pieces = vec![
        post(0.35, 7., [-3.6, 3.5, 3.], Paint::DarkWood).wearing(Material::Grain, 1.),
        post(0.35, 7., [3.6, 3.5, 3.], Paint::DarkWood).wearing(Material::Grain, 1.),
        sphere([0.4, 0.4, 0.4], [-3.6, 7.1, 3.], Paint::DarkWood),
        sphere([0.4, 0.4, 0.4], [3.6, 7.1, 3.], Paint::DarkWood),
        rod(0.25, 8., [0., 6.95, 3.1], Paint::DarkWood, 0., 0.),
    ];
    for k in 0..4 {
        let x = -3. + k as f64 * 2.;
        let paint = if k % 2 == 0 { Paint::Teal } else { Paint::Cloth };
        pieces.push(
            cuboid([2., 0.15, 6.4], [x, 7.6, 0.], paint)
                .turned(pitch)
                .wearing(Material::Burlap, 1.),
        );
    }
    for k in 0..8 {
        let x = -3.5 + k as f64;
        let paint = if k % 2 == 0 { Paint::Teal } else { Paint::Cloth };
        pieces.push(sphere([1., 0.8, 0.15], [x, 6.6, 3.15], paint));
    }
    let guys: Vec<_> = [-1., 1.]
        .into_iter()
        .map(|s: f64| tube(vec![[s * 3.6, 6.8, 3., 0.05], [s * 3.6, 0.1, 5.2, 0.05]]))
        .collect();
    pieces.push(tubes(&guys, Paint::Rope, Section::POLE));
    made("awning", pieces)
        .first(&[Paint::Teal, Paint::DarkWood, Paint::Cloth])
        .with("sightCuts", cuts(-1., 6.2, 3.4, [-3., 2.8]))
}

/// Bolts of cloth on a trestle table: three rolls side by side and one across them, their ends
/// showing the wound layers, a length unrolled and hanging over the edge.
fn cloth_bolts() -> Made {
    let mut pieces = vec![cuboid([5., 0.3, 2.6], [0., 2.6, 0.], Paint::Wood).wearing(Material::Planks, 1.2)];
    for [x, z] in [[-2.2, -1.], [2.2, -1.], [-2.2, 1.], [2.2, 1.]] {
        pieces.push(cuboid([0.3, 2.45, 0.3], [x, 1.23, z], Paint::DarkWood));
    }
    for (x, z, paint) in [
        (0., -0.6, Paint::Plum),
        (-1.2, 0.5, Paint::Blue),
        (1.2, 0.5, Paint::Gold),
    ] {
        pieces.push(
            zrod(1., 4., [x, 3.25, z], paint)
                .turned([90., 90., 0.])
                .wearing(Material::Burlap, 0.4),
        );
        pieces.push(zrod(0.3, 4.05, [x, 3.25, z], Paint::PaleWood).turned([90., 90., 0.]));
    }
    pieces.extend([
        rod(1., 3.6, [0., 4.1, 0.], Paint::Blue, 95., 0.).wearing(Material::Burlap, 0.4),
        cuboid([0.9, 1.6, 0.1], [1.2, 2.0, 1.36], Paint::Gold).turned([0., -4., 0.]),
        cuboid([1.0, 0.15, 2.], [1.2, 2.82, 0.5], Paint::Gold),
    ]);
    made("cloth bolts", pieces).first(&[Paint::Plum, Paint::Blue, Paint::Gold, Paint::Wood])
}

/// A fish basket: a woven basket with its rim, fish laid in it head to tail.
fn fish_basket() -> Made {
    let mut pieces = vec![
        post(2.4, 1.2, [0., 0.6, 0.], Paint::Straw)
            .tapered(1.08)
            .wearing(Material::Thatch, 0.4),
        tubes(&[rim([0., 1.2, 0.], 1.28, 0.08)], Paint::OldStraw, Section::POLE),
        post(2.3, 0.1, [0., 1.05, 0.], Paint::Leaves),
    ];
    for (k, [x, z, yaw]) in [
        [-0.4, 0.2, 20.],
        [0.3, -0.3, -30.],
        [0.1, 0.5, 70.],
        [-0.2, -0.5, 110.],
    ]
    .into_iter()
    .enumerate()
    {
        pieces.push(sphere([1.5, 0.35, 0.45], [x, 1.25, z], Paint::Fish).turned([yaw, 0., 8.]));
        let (s, c) = yaw.to_radians().sin_cos();
        let tail = [x + c * 0.8, 1.27, z - s * 0.8];
        pieces.push(
            cone(
                [0.35, 0.35, 0.1],
                tail,
                if k % 2 == 0 { Paint::Fish } else { Paint::Ash },
            )
            .turned([yaw, 0., 90.]),
        );
    }
    made("fish basket", pieces).first(&[Paint::Straw, Paint::Fish])
}

/// A fruit cart: a plank bed with boarded sides on two spoked wheels, a prop leg and shafts,
/// four baskets of fruit on board.
fn fruit_cart() -> Made {
    let mut pieces = vec![
        cuboid([5., 0.3, 3.], [0., 2., 0.], Paint::Wood).wearing(Material::Planks, 1.5),
        cuboid([5., 1., 0.15], [0., 2.6, -1.45], Paint::Weathered).wearing(Material::Boards, 0.5),
        cuboid([5., 1., 0.15], [0., 2.6, 1.45], Paint::Weathered).wearing(Material::Boards, 0.5),
        cuboid([0.15, 0.8, 3.], [-2.45, 2.5, 0.], Paint::Weathered),
        post(0.2, 4., [4.3, 2., -1.], Paint::DarkWood).turned([0., 0., 80.]),
        post(0.2, 4., [4.3, 2., 1.], Paint::DarkWood).turned([0., 0., 80.]),
        cuboid([0.25, 1.8, 0.25], [-2.2, 0.9, 0.], Paint::DarkWood),
        rod(0.25, 3.6, [0.6, 1.4, 0.], Paint::Iron, 90., 0.),
    ];
    for z in [-1.7, 1.7] {
        pieces.extend(spoked_wheel(2.8, 0.25, [0.6, 1.4, z], false, 6));
    }
    let mut rims = vec![];
    for (x, z, fruit) in [
        (-1.4, -0.6, Paint::Red),
        (0.2, -0.5, Paint::PaleLeaves),
        (-0.6, 0.7, Paint::Gourd),
        (1.4, 0.6, Paint::Red),
    ] {
        let b = basket(1.4, 0.55, [x, 2.15, z], fruit, &mut rims);
        pieces.extend(b.into_iter().take(3));
    }
    pieces.push(tubes(&rims, Paint::OldStraw, Section::POLE));
    made("fruit cart", pieces).first(&[
        Paint::Wood,
        Paint::DarkWood,
        Paint::Straw,
        Paint::Red,
        Paint::PaleLeaves,
    ])
}

/// A market stall: posts carrying a striped pitched awning with a scalloped edge, a counter of
/// planks with a boarded front, a shelf behind, baskets of fruit on the counter.
fn market_stall() -> Made {
    let mut pieces = vec![
        cuboid([0.4, 8., 0.4], [-3.6, 4., -2.], Paint::DarkWood),
        cuboid([0.4, 8., 0.4], [3.6, 4., -2.], Paint::DarkWood),
        cuboid([0.4, 7., 0.4], [-3.6, 3.5, 2.], Paint::DarkWood),
        cuboid([0.4, 7., 0.4], [3.6, 3.5, 2.], Paint::DarkWood),
        cuboid([7.8, 0.3, 2.4], [0., 3., 1.], Paint::Wood).wearing(Material::Planks, 1.5),
        cuboid([7.8, 2.8, 0.2], [0., 1.5, 2.1], Paint::Weathered).wearing(Material::Boards, 0.6),
        cuboid([7.6, 0.25, 1.], [0., 5., -1.8], Paint::Wood).wearing(Material::Planks, 1.5),
    ];
    for k in 0..4 {
        let paint = if k % 2 == 0 { Paint::Red } else { Paint::Cloth };
        pieces.push(
            wedge([2., 1.4, 5.4], [-3. + k as f64 * 2., 7.6, 0.], paint)
                .turned([180., 0., 0.])
                .wearing(Material::Burlap, 1.),
        );
    }
    for k in 0..8 {
        let paint = if (k / 2) % 2 == 0 {
            Paint::Red
        } else {
            Paint::Cloth
        };
        pieces.push(sphere([1., 0.7, 0.12], [-3.5 + k as f64, 6.85, 2.72], paint));
    }
    let mut rims = vec![];
    for (x, fruit) in [(-2.4, Paint::Red), (0., Paint::PaleLeaves), (2.4, Paint::Gourd)] {
        pieces.extend(
            basket(1.6, 0.8, [x, 3.15, 1.], fruit, &mut rims)
                .into_iter()
                .take(3),
        );
    }
    pieces.push(tubes(&rims, Paint::OldStraw, Section::POLE));
    for x in [-2.6, 0.2, 2.6] {
        pieces.push(post(0.6, 0.8, [x, 5.52, -1.8], Paint::Clay).tapered(0.7));
    }
    made("market stall", pieces)
        .first(&[Paint::Red, Paint::Cloth, Paint::Wood, Paint::Straw])
        .with("sightCuts", cuts(3.3, 6.8, 3.4, [-1.8, 1.8]))
}

/// A meat rack: a frame of posts and a bar hung with hams on iron hooks, a string of sausages
/// looped between them.
fn meat_rack() -> Made {
    let mut pieces = vec![
        cuboid([0.4, 7., 0.4], [-3., 3.5, 0.], Paint::DarkWood).wearing(Material::Grain, 1.),
        cuboid([0.4, 7., 0.4], [3., 3.5, 0.], Paint::DarkWood).wearing(Material::Grain, 1.),
        cuboid([6.6, 0.4, 0.4], [0., 6.8, 0.], Paint::DarkWood),
        cuboid([0.3, 0.3, 1.2], [-3., 0.15, 0.], Paint::DarkWood),
        cuboid([0.3, 0.3, 1.2], [3., 0.15, 0.], Paint::DarkWood),
    ];
    let mut hooks = vec![];
    for (k, x) in [-2., -0.7, 0.6, 1.9].into_iter().enumerate() {
        let long = if k % 2 == 0 { 2. } else { 1.6 };
        let y = if k % 2 == 0 { 5. } else { 5.2 };
        hooks.push(tube(vec![
            [x, 6.6, 0., 0.05],
            [x, 6.1, 0., 0.05],
            [x + 0.15, 5.95, 0., 0.05],
        ]));
        pieces.push(sphere([0.9, long, 0.9], [x, y, 0.], Paint::Meat));
        pieces.push(sphere([0.6, 0.4, 0.6], [x, y + long / 2. - 0.2, 0.], Paint::Bone));
        pieces.push(sphere(
            [0.95, long * 0.4, 0.5],
            [x, y - 0.1, 0.2],
            Paint::Fixed("#e8d0b8"),
        ));
    }
    pieces.push(tubes(&hooks, Paint::Iron, Section::POLE));
    let links: Vec<_> = (0..12)
        .map(|i| {
            let f = i as f64 / 11.;
            let x = -2.9 + f * 5.8;
            let y = 6.5 - (f * PI).sin() * 0.9;
            [x, y, 0.3, 0.12]
        })
        .collect();
    pieces.push(tubes(&[tube(links)], Paint::Meat, Section::POLE));
    made("meat rack", pieces).first(&[Paint::DarkWood, Paint::Meat, Paint::Fixed("#e8d0b8")])
}

/// A potter's table: planks on board trestles, a jug with its handle, a bowl, a tall jar and a
/// big amphora beside it on the ground, its handles at the neck.
fn pottery() -> Made {
    let handle = |[x, y, z]: [f64; 3], r: f64| {
        tube(
            (0..=8)
                .map(|i| {
                    let (s, c) = (i as f64 * PI / 8.).sin_cos();
                    [x + s * r, y + c * r, z, 0.06]
                })
                .collect(),
        )
    };
    made(
        "pottery",
        vec![
            cuboid([5., 0.3, 2.], [0., 1.6, 0.], Paint::Wood).wearing(Material::Planks, 1.2),
            cuboid([0.3, 1.45, 1.8], [-2.2, 0.73, 0.], Paint::DarkWood).wearing(Material::Boards, 0.5),
            cuboid([0.3, 1.45, 1.8], [2.2, 0.73, 0.], Paint::DarkWood).wearing(Material::Boards, 0.5),
            sphere([1.2, 1.4, 1.2], [-1.6, 2.4, 0.], Paint::Clay),
            post(0.5, 0.5, [-1.6, 3.2, 0.], Paint::Clay).tapered(0.8),
            post(0.6, 0.12, [-1.6, 3.45, 0.], Paint::Clay),
            post(1.1, 0.1, [-1.6, 2.4, 0.], Paint::RoofRed),
            sphere([1.1, 0.6, 1.1], [0., 2.0, 0.2], Paint::RoofRed),
            post(1.1, 0.25, [0., 2.25, 0.2], Paint::RoofRed).tapered(1.15),
            post(0.9, 0.1, [0., 2.33, 0.2], Paint::Fixed("#5a1a10")),
            sphere([1.3, 1.6, 1.3], [1.5, 2.5, -0.1], Paint::Clay),
            post(0.45, 0.6, [1.5, 3.5, -0.1], Paint::Clay).tapered(0.7),
            post(1.32, 0.12, [1.5, 2.8, -0.1], Paint::Cloth),
            sphere([1.6, 1.8, 1.6], [3.4, 0.9, 0.6], Paint::RoofRed),
            post(0.7, 0.5, [3.4, 1.9, 0.6], Paint::RoofRed).tapered(0.8),
            post(0.8, 0.12, [3.4, 2.15, 0.6], Paint::RoofRed),
            tubes(
                &[
                    handle([-1.05, 2.6, 0.], 0.3),
                    handle([3.8, 1.75, 0.6], 0.25),
                    handle([3.0, 1.75, 0.6], -0.25),
                ],
                Paint::Clay,
                Section::POLE,
            ),
        ],
    )
    .first(&[Paint::Clay, Paint::RoofRed, Paint::Wood])
}

/// Baskets of produce on the ground: apples, pears and oranges heaped in woven baskets.
fn produce_baskets() -> Made {
    let mut pieces = vec![];
    let mut rims = vec![];
    for (d, h, at, fruit) in [
        (2., 1., [0., 0., 0.], Paint::Red),
        (1.8, 0.9, [2.2, 0., 0.4], Paint::PaleLeaves),
        (1.8, 0.9, [-2., 0., 0.6], Paint::Gourd),
        (1.6, 0.8, [1., 0., -1.8], Paint::PaleLeaves),
    ] {
        pieces.extend(basket(d, h, at, fruit, &mut rims));
    }
    pieces.push(tubes(&rims, Paint::OldStraw, Section::POLE));
    pieces.push(sphere([0.4, 0.4, 0.4], [-0.8, 0.2, 1.3], Paint::Red));
    made("produce baskets", pieces).first(&[Paint::Straw, Paint::Red, Paint::PaleLeaves, Paint::Gourd])
}

/// A weighing scale: a brass beam on a turned post over a wooden base, a pan hung each side on
/// three chains, weights stacked on the base.
fn weighing_scale() -> Made {
    let mut chains = vec![];
    for x in [-1.5, 1.5] {
        for k in 0..3 {
            let (s, c) = (k as f64 * TAU / 3.).sin_cos();
            chains.push(tube(vec![
                [x, 3.05, 0., 0.05],
                [x + c * 0.5, 1.95, s * 0.5, 0.05],
            ]));
        }
    }
    made(
        "weighing scale",
        vec![
            cuboid([1.6, 0.3, 1.2], [0., 0.15, 0.], Paint::DarkWood).wearing(Material::Grain, 0.6),
            post(0.25, 3., [0., 1.6, 0.], Paint::Bronze),
            post(0.5, 0.3, [0., 0.45, 0.], Paint::Bronze).tapered(0.5),
            cuboid([3.2, 0.15, 0.15], [0., 3.1, 0.], Paint::Bronze),
            cone([0.25, 0.3, 0.15], [0., 3.3, 0.], Paint::Bronze),
            sphere([0.25, 0.25, 0.25], [0., 3.1, 0.], Paint::Gold),
            tubes(&chains, Paint::Bronze, Section::POLE),
            post(1.1, 0.2, [-1.5, 1.85, 0.], Paint::Bronze).tapered(1.2),
            post(1.1, 0.2, [1.5, 1.85, 0.], Paint::Bronze).tapered(1.2),
            post(0.35, 0.2, [-0.45, 0.4, 0.3], Paint::Iron),
            post(0.28, 0.16, [-0.45, 0.58, 0.3], Paint::Iron),
            post(0.22, 0.12, [-0.45, 0.72, 0.3], Paint::Iron),
            sphere([0.5, 0.3, 0.4], [1.5, 2.05, 0.], Paint::Red),
        ],
    )
    .first(&[Paint::Bronze, Paint::DarkWood])
}
