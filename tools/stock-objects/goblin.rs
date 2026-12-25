//! A goblin tinkers' yard: gears and contraptions of brass and rusted iron, green-lit lamps,
//! oil drums, pipes, scaffolds, scrap and a smokestack. Each keeps its old size and how it
//! blocks.

use crate::furniture::yawed;
use crate::kit::*;
use crate::sacred::disc;
use crate::street::{crate_box, spoked_wheel};
use serde_json::json;
use std::f64::consts::TAU;

/// The green glow of goblin lamps.
const GREEN: Paint = Paint::Shining("#9aff6a", 85);

pub fn build() -> Vec<Made> {
    vec![
        big_gear(),
        contraption(),
        crude_machine(),
        explosives_crate(),
        gear_heap(),
        goblin_lamp().see_through(),
        oil_drum(),
        oil_drums(),
        pipes().see_through(),
        scaffold().see_through(),
        scrap_pile(),
        shack_wall(),
        smokestack(),
    ]
}

/// A gear `d` across and `thick` thick at `at`, with `teeth` square teeth round it and a hub;
/// standing on edge with its axle along z, or lying flat, turned `yaw`.
fn gear(
    d: f64,
    thick: f64,
    teeth: usize,
    [x, y, z]: [f64; 3],
    upright: bool,
    yaw: f64,
    paint: Paint,
) -> Vec<Piece> {
    let tooth = (d * 0.16).max(0.3);
    let mut pieces = vec![if upright {
        zrod(d, thick, [x, y, z], paint)
    } else {
        post(d, thick, [x, y, z], paint)
    }];
    for k in 0..teeth {
        let a = k as f64 * 360. / teeth as f64 + yaw;
        let r = d / 2. + tooth * 0.3;
        pieces.push(if upright {
            let (s, c) = a.to_radians().sin_cos();
            cuboid([tooth, tooth, thick], [x + c * r, y + s * r, z], paint).turned([0., 0., a])
        } else {
            let [dx, dz] = yawed([r, 0.], a);
            cuboid([tooth, thick, tooth], [x + dx, y, z + dz], paint).turned([a, 0., 0.])
        });
    }
    let hub = (d * 0.25).max(0.3);
    pieces.push(if upright {
        zrod(hub, thick + 0.2, [x, y, z], Paint::Iron)
    } else {
        post(hub, thick + 0.1, [x, y + 0.05, z], Paint::Iron)
    });
    pieces
}

/// A big brass gear set on edge in an iron cradle, cut through with four holes round its hub.
fn big_gear() -> Made {
    let mut pieces = gear(6., 0.6, 10, [0., 3.6, 0.], true, 0., Paint::Bronze);
    for k in 0..4 {
        let a = (k as f64 * 90. + 45.).to_radians();
        pieces.push(zrod(1.3, 0.8, [a.cos() * 1.7, 3.6 + a.sin() * 1.7, 0.], Paint::Rusty).hole());
    }
    pieces.extend([
        cuboid([1.6, 0.6, 1.6], [0., 0.3, 0.], Paint::Iron),
        cuboid([0.3, 1.0, 1.0], [0., 0.8, 0.5], Paint::Iron),
        cuboid([0.3, 1.0, 1.0], [0., 0.8, -0.5], Paint::Iron),
    ]);
    made("big gear", pieces).first(&[Paint::Bronze, Paint::Iron, Paint::Rusty])
}

/// A rattling contraption on wooden wheels: a riveted body, a brass coil stack under a green
/// bulb, a flared funnel on a pipe, a crank arm out the back.
fn contraption() -> Made {
    let mut pieces = vec![
        cuboid([4., 1.6, 2.4], [0., 2.4, 1.2], Paint::Rusty).wearing(Material::Boards, 0.8),
        cuboid([4.1, 0.2, 2.5], [0., 3.25, 1.2], Paint::Bronze),
        cuboid([4.1, 0.2, 2.5], [0., 1.65, 1.2], Paint::Bronze),
        rod(0.3, 3., [-2., 2., 1.2], Paint::Iron, 90., 0.),
        cone([2.6, 3., 2.6], [1., 5., 1.2], Paint::Bronze).turned([0., 180., 0.]),
        post(1.8, 0.12, [1., 6.45, 1.2], Paint::Iron),
        post(0.4, 2., [1., 3.3, 1.2], Paint::Iron),
        rod(0.25, 3., [2.8, 2., 1.2], Paint::Iron, 0., -20.),
        sphere([0.4, 0.4, 0.4], [4.2, 1.5, 1.2], Paint::Bronze),
        sphere([0.8, 0.8, 0.8], [-1.2, 4.9, 1.2], GREEN),
        post(0.4, 0.2, [-1.2, 5.35, 1.2], Paint::Iron),
    ];
    for k in 0..4 {
        pieces.push(post(0.8, 0.2, [-1.2, 3.4 + k as f64 * 0.35, 1.2], Paint::Bronze));
    }
    for z in [-0.1, 2.5] {
        pieces.extend(spoked_wheel(4., 0.4, [-2., 2., z], false, 6));
    }
    made("contraption", pieces).first(&[Paint::Bronze, Paint::Rusty, GREEN])
}

/// A crude machine: a boxy plated body, a tall stack with a cap, a brass gear on its face, a
/// gauge, green lights, an arm propped on the ground.
fn crude_machine() -> Made {
    let mut pieces = vec![
        cuboid([6., 4., 4.], [0., 2.2, 0.], Paint::Rusty).wearing(Material::Boards, 1.2),
        cuboid([6.1, 0.3, 4.1], [0., 4.1, 0.], Paint::Slate),
        cuboid([6.1, 0.4, 4.1], [0., 0.2, 0.], Paint::Slate),
        post(1., 6., [1.8, 6.5, -0.8], Paint::Slate).tapered(0.8),
        post(1.1, 0.3, [1.8, 6., -0.8], Paint::Rusty),
        cone([1.6, 0.8, 1.6], [1.8, 9.8, -0.8], Paint::Slate).turned([0., 180., 0.]),
        rod(0.4, 3., [-3.4, 1.5, 0.], Paint::Slate, 0., 30.),
        sphere([0.5, 0.5, 0.5], [2.5, 3.4, 2.05], GREEN),
        sphere([0.5, 0.5, 0.5], [1.7, 3.4, 2.05], GREEN),
        disc(0.9, 0.12, [2.1, 2.2, 2.05], Paint::Cloth),
        cuboid([0.1, 0.4, 0.14], [2.15, 2.3, 2.1], Paint::Red).turned([0., 0., -30.]),
        cuboid([1., 0.5, 0.6], [-2.6, 4.4, -1.], Paint::Slate),
        rod(0.2, 0.9, [-2.6, 4.9, -1.], Paint::Bronze, 0., 60.),
    ];
    pieces.extend(gear(2.8, 0.3, 8, [-1.4, 3.4, 2.1], true, 22.5, Paint::Bronze));
    made("crude machine", pieces).first(&[Paint::Rusty, Paint::Bronze, Paint::Slate])
}

/// A crate of blasting sticks: the crate with its warning board, red sticks bound with rope
/// standing in it, a fuse curling from one.
fn explosives_crate() -> Made {
    let mut pieces = crate_box([2.6, 2.6, 2.6], [0., 1.3, 0.], [0.; 3]);
    pieces.push(
        cuboid([2., 0.8, 0.1], [0., 1.3, 1.33], Paint::Cloth)
            .with("texts", json!([{"name": "label", "text": "BOOM", "ink": "0", "face": "0,0,1", "at": [0.5, 0.5], "size": [1.6, 0.5], "turn": 0}])),
    );
    for x in [-0.6, -0.2, 0.2, 0.6] {
        pieces.push(post(0.35, 1.6, [x, 3.1, 0.], Paint::Red));
        pieces.push(post(0.36, 0.12, [x, 3.85, 0.], Paint::Cloth));
    }
    pieces.push(cuboid([1.5, 0.2, 0.4], [0., 3.2, 0.], Paint::Rope));
    pieces.push(tubes(
        &[tube(vec![
            [0.6, 3.9, 0., 0.05],
            [0.65, 4.2, 0.05, 0.05],
            [0.85, 4.4, 0.1, 0.05],
            [1.0, 4.3, 0.2, 0.05],
        ])],
        Paint::Char,
        Section::POLE,
    ));
    made("explosives crate", pieces).first(&[Paint::LightWood, Paint::DarkWood, Paint::Red])
}

/// A heap of cast-off gears: two lying flat, one rusted, one stood on edge against them.
fn gear_heap() -> Made {
    let mut pieces = gear(3., 0.4, 8, [0., 0.2, 0.], false, 0., Paint::Bronze);
    pieces.extend(gear(2.2, 0.4, 6, [0.6, 0.6, 0.5], false, 15., Paint::Rusty));
    pieces.extend(gear(1.2, 0.3, 6, [-1.4, 0.7, 0.8], true, 10., Paint::Bronze));
    pieces.push(cuboid([0.3, 0.3, 0.3], [1.2, 0.95, -0.4], Paint::Iron).turned([30., 0., 0.]));
    pieces.push(rod(0.2, 1.6, [-0.4, 0.5, -1.2], Paint::Iron, 40., 0.));
    made("gear heap", pieces).first(&[Paint::Bronze, Paint::Rusty, Paint::Iron])
}

/// A goblin lamp: an iron post on a bolted foot, an arm with a brace, a green glass bulb in a
/// wire cage under a brass cap.
fn goblin_lamp() -> Made {
    let cage: Vec<_> = (0..3)
        .map(|k| {
            let a = k as f64 * TAU / 6.;
            tube(
                (0..=8)
                    .map(|i| {
                        let t = i as f64 / 8. * std::f64::consts::PI;
                        let r = t.sin() * 0.64;
                        [1.8 + a.cos() * r, 7. + t.cos() * 0.74, a.sin() * r, 0.05]
                    })
                    .collect(),
            )
        })
        .chain([tube(
            (0..=12)
                .map(|i| {
                    let a = i as f64 * TAU / 12.;
                    [1.8 + a.cos() * 0.64, 7., a.sin() * 0.64, 0.05]
                })
                .collect(),
        )])
        .collect();
    let pieces = vec![
        cuboid([1.2, 0.3, 1.2], [0., 0.15, 0.], Paint::Iron),
        post(0.5, 0.5, [0., 0.5, 0.], Paint::Iron).tapered(0.6),
        post(0.3, 8., [0., 4., 0.], Paint::Iron),
        post(0.4, 0.2, [0., 8.1, 0.], Paint::Bronze),
        rod(0.2, 2., [0.8, 7.8, 0.], Paint::Iron, 0., 20.),
        rod(0.12, 1.3, [0.5, 7.3, 0.], Paint::Iron, 0., 50.),
        sphere([1.2, 1.4, 1.2], [1.8, 7., 0.], GREEN),
        tubes(&cage, Paint::Iron, Section::POLE),
        post(0.8, 0.3, [1.8, 7.8, 0.], Paint::Bronze),
        sphere([0.3, 0.3, 0.3], [1.8, 6.25, 0.], Paint::Bronze),
    ];
    made("goblin lamp", pieces)
        .first(&[Paint::Iron, GREEN, Paint::Bronze])
        .with("light", json!({"color": "#9aff6a", "motion": "flicker", "radius": 30, "strength": 1.1, "at": [1.8, 7, 0]}))
}

/// A painted oil drum at `[x, z]`: two ribs, a rolled rim, a bung, a dark spill down its side.
fn drum([x, z]: [f64; 2], paint: Paint) -> Vec<Piece> {
    vec![
        post(2., 3., [x, 1.5, z], paint),
        post(2.06, 0.15, [x, 0.8, z], Paint::Iron),
        post(2.06, 0.15, [x, 2.2, z], Paint::Iron),
        post(2.06, 0.12, [x, 2.97, z], Paint::Iron),
        post(0.4, 0.15, [x + 0.5, 3.05, z], Paint::Iron),
        cuboid([0.3, 1.2, 0.1], [x + 0.5, 2.3, z + 0.96], Paint::Char),
    ]
}

fn oil_drum() -> Made {
    made("oil drum", drum([0., 0.], Paint::Red)).first(&[Paint::Red, Paint::Iron])
}

fn oil_drums() -> Made {
    let mut pieces = drum([-1.1, 0.], Paint::Red);
    pieces.extend(drum([1.1, 0.2], Paint::Blue));
    pieces.extend(drum([0., -1.8], Paint::Red));
    made("oil drums", pieces).first(&[Paint::Red, Paint::Blue, Paint::Iron])
}

/// Iron pipes running along the ground, up and over, brass elbows and flanges at their joints,
/// a valve wheel on the riser, a branch off to the side.
fn pipes() -> Made {
    let valve: Vec<_> = vec![tube(
        (0..=12)
            .map(|i| {
                let a = i as f64 * TAU / 12.;
                [4. + a.cos() * 0.4, 3. + a.sin() * 0.4, 0.62, 0.05]
            })
            .collect(),
    )];
    let pieces = vec![
        rod(0.8, 8., [0., 0.4, 0.], Paint::Slate, 0., 0.),
        sphere([1., 1., 1.], [4., 0.5, 0.], Paint::Bronze),
        post(0.8, 5., [4., 3., 0.], Paint::Slate),
        sphere([1., 1., 1.], [4., 5.5, 0.], Paint::Bronze),
        rod(0.8, 4., [2., 5.5, 0.], Paint::Slate, 0., 0.),
        rod(1.1, 0.25, [0., 5.5, 0.], Paint::Bronze, 0., 0.),
        rod(1.4, 0.3, [-1., 0.4, 0.], Paint::Bronze, 0., 0.),
        rod(1.1, 0.25, [-3.8, 0.4, 0.], Paint::Bronze, 0., 0.),
        rod(0.6, 3., [-2., 0.3, 1.6], Paint::Slate, 90., 0.),
        sphere([0.8, 0.8, 0.8], [-2., 0.4, 0.], Paint::Bronze),
        post(1.1, 0.25, [4., 1.6, 0.], Paint::Bronze),
        cuboid([0.6, 0.8, 0.3], [4., 3., 0.45], Paint::Bronze),
        rod(0.12, 0.5, [4., 3., 0.55], Paint::Iron, 90., 0.),
        tubes(&valve, Paint::Red, Section::POLE),
        cuboid([0.1, 0.8, 0.1], [4., 3., 0.62], Paint::Red),
        cuboid([0.8, 0.1, 0.1], [4., 3., 0.62], Paint::Red),
        cuboid([0.5, 0.4, 0.8], [-2.6, 0.2, 0.], Paint::Iron),
    ];
    made("pipes", pieces).first(&[Paint::Slate, Paint::Bronze, Paint::Red])
}

/// A scaffold of lashed poles: two plank decks, crossed braces, a rail, a ladder up its end.
fn scaffold() -> Made {
    let mut pieces = vec![];
    for [x, z] in [[-4., -1.5], [4., -1.5], [-4., 1.5], [4., 1.5]] {
        pieces.push(cuboid([0.4, 12., 0.4], [x, 6., z], Paint::Weathered).wearing(Material::Grain, 2.));
        pieces.push(post(0.55, 0.35, [x, 5.2, z], Paint::Rope));
    }
    pieces.extend([
        cuboid([8.8, 0.3, 3.4], [0., 5.5, 0.], Paint::Wood).wearing(Material::Planks, 1.5),
        cuboid([8.8, 0.3, 3.4], [0., 11., 0.], Paint::Wood).wearing(Material::Planks, 1.5),
        cuboid([10., 0.3, 0.3], [0., 3., -1.5], Paint::DarkWood).turned([0., 0., 32.]),
        cuboid([10., 0.3, 0.3], [0., 8.5, 1.5], Paint::DarkWood).turned([0., 0., -32.]),
        cuboid([8.8, 0.25, 0.25], [0., 6.6, 1.6], Paint::DarkWood),
        cuboid([0.2, 5.5, 0.2], [4.4, 2.75, 0.6], Paint::DarkWood),
        cuboid([0.2, 5.5, 0.2], [4.4, 2.75, -0.6], Paint::DarkWood),
    ]);
    for k in 0..5 {
        pieces.push(zrod(0.14, 1.2, [4.4, 0.8 + k as f64, 0.], Paint::Weathered));
    }
    made("scaffold", pieces).first(&[Paint::Wood, Paint::Weathered, Paint::DarkWood])
}

/// A heap of scrap: rusted plates and a lump, a sheet, a wheel rim, pipes, a crate, a coiled
/// spring and a funnel.
fn scrap_pile() -> Made {
    let spring: Vec<[f64; 4]> = (0..=24)
        .map(|i| {
            let a = i as f64 * TAU / 8.;
            [
                1.9 + a.cos() * 0.3,
                0.35 + a.sin() * 0.3,
                0.6 + i as f64 * 0.04,
                0.05,
            ]
        })
        .collect();
    let pieces = vec![
        cuboid([3., 1., 2.], [0., 0.4, 0.], Paint::Rusty).turned([20., 10., 5.]),
        cuboid([2., 2., 0.2], [0.8, 1., 0.8], Paint::Slate).turned([40., 20., 0.]),
        tubes(
            &[tube(
                (0..=16)
                    .map(|i| {
                        let a = i as f64 * TAU / 16.;
                        [-1.4 + a.cos() * 0.92, 1. + a.sin() * 0.92, 0.6, 0.14]
                    })
                    .collect(),
            )],
            Paint::Iron,
            Section::POLE,
        ),
        zrod(0.5, 0.4, [-1.4, 1., 0.6], Paint::Iron),
        post(0.3, 4., [0., 1.2, -0.4], Paint::Iron).turned([30., 0., 105.]),
        post(0.3, 3., [0.6, 0.8, 1.2], Paint::Rusty).turned([-50., 0., 95.]),
        sphere([2.4, 1.4, 2.], [-0.6, 0.5, -1.], Paint::Rusty),
        cuboid([1.2, 1., 1.], [1.8, 0.5, -0.8], Paint::Iron).turned([15., 0., 0.]),
        cone([1., 1.6, 1.], [-2.2, 0.8, -0.4], Paint::Slate).turned([0., 0., 30.]),
        tubes(&[tube(spring)], Paint::Worn, Section::POLE),
        cuboid([0.8, 0.12, 0.6], [0.4, 1.35, -0.6], Paint::Bronze).turned([60., 8., 14.]),
    ];
    made("scrap pile", pieces).first(&[Paint::Rusty, Paint::Slate, Paint::Iron])
}

/// A shack wall of scavenged sheets nailed to two posts, overlapping askew, a plank patch.
fn shack_wall() -> Made {
    let mut pieces = vec![
        cuboid([0.5, 8., 0.5], [-4., 4., 0.], Paint::Weathered).wearing(Material::Grain, 2.),
        cuboid([0.5, 8., 0.5], [4., 4., 0.], Paint::Weathered).wearing(Material::Grain, 2.),
        cuboid([4.2, 4., 0.15], [-1.9, 2.2, 0.], Paint::Rusty).wearing(Material::Boards, 0.6),
        cuboid([4., 4.4, 0.15], [2., 2.4, 0.1], Paint::Slate).wearing(Material::Boards, 0.6),
        cuboid([5., 3.6, 0.15], [-0.8, 5.8, -0.05], Paint::Slate)
            .turned([0., 0., 4.])
            .wearing(Material::Boards, 0.6),
        cuboid([3., 3., 0.15], [2.5, 6.2, 0.06], Paint::Rusty)
            .turned([0., 0., -6.])
            .wearing(Material::Boards, 0.6),
        cuboid([2.2, 0.5, 0.12], [-2.4, 4.3, 0.12], Paint::Wood).turned([0., 0., 8.]),
        cuboid([1.6, 0.45, 0.12], [-2.2, 3.7, 0.12], Paint::Wood).turned([0., 0., -5.]),
    ];
    for (x, y) in [
        (-3.7, 1.),
        (-3.7, 3.8),
        (3.7, 1.2),
        (3.7, 4.2),
        (3.7, 7.),
        (-3.7, 7.),
    ] {
        pieces.push(sphere([0.14, 0.14, 0.1], [x, y, 0.2], Paint::Worn));
    }
    made("shack wall", pieces).first(&[Paint::Rusty, Paint::Slate, Paint::Weathered])
}

/// A smokestack: a brick foot, an iron stack tapering up with rusted bands and brackets, a
/// flared cap blackened with soot.
fn smokestack() -> Made {
    let mut pieces = vec![
        cuboid([3., 2., 3.], [0., 1., 0.], Paint::Brick).wearing(Material::Bricks, 1.),
        cuboid([3.2, 0.3, 3.2], [0., 2.05, 0.], Paint::Stone),
        post(2., 22., [0., 13., 0.], Paint::Slate).tapered(0.8),
        post(2.1, 0.4, [0., 8., 0.], Paint::Rusty),
        post(1.9, 0.4, [0., 15., 0.], Paint::Rusty),
        post(1.75, 0.4, [0., 21., 0.], Paint::Rusty),
        post(2.2, 0.8, [0., 24.2, 0.], Paint::Slate).tapered(1.15),
        post(1.7, 0.2, [0., 24.55, 0.], Paint::Char),
    ];
    for a in [0., 120., 240.] {
        let [x, z] = yawed([1.4, 0.], a);
        pieces.push(rod(0.15, 3.6, [x * 0.6, 4.2, z * 0.6], Paint::Iron, -a, 60.));
    }
    made("smokestack", pieces).first(&[Paint::Slate, Paint::Rusty, Paint::Brick])
}
