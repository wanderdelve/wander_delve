//! A village's everyday things: barrels, crates and sacks, benches, stools and tables, a woodpile
//! and chopping block, a handcart and a spare wheel, a lamp post, a mailbox and its signs. Each
//! keeps its old size, front (+z) and how it blocks; the signs keep their boards where their
//! words go.

use crate::furniture::legs;
use crate::kit::*;
use crate::street::{crate_box, lantern, spoked_wheel};
use serde_json::json;

pub fn build() -> Vec<Made> {
    vec![
        barrel(),
        barrel_stack(),
        bench(),
        chopping_block(),
        made("crate", crate_box([2., 2., 2.], [0., 1., 0.], [0.; 3]))
            .first(&[Paint::LightWood, Paint::DarkWood]),
        crate_stack(),
        handcart(),
        hanging_sign().see_through(),
        lamp_post().see_through(),
        made("large crate", crate_box([3.5, 3.5, 3.5], [0., 1.75, 0.], [0.; 3]))
            .first(&[Paint::LightWood, Paint::DarkWood]),
        mailbox(),
        made("sack", sack([0., 0., 0.], 1., 0.)).first(&[Paint::Canvas, Paint::Rope]),
        sack_pile(),
        signpost().see_through(),
        stool().see_through(),
        table(),
        wagon_wheel().see_through(),
        water_bucket(),
        woodpile(),
    ]
}

/// An upright cask `h` tall at `at`: red wood staves bulging at the middle, worn iron hoops, a
/// pale head.
fn cask([x, y, z]: [f64; 3], h: f64) -> Vec<Piece> {
    vec![
        post(2., h, [x, y + h / 2., z], Paint::RedWood).wearing(Material::Grain, 0.8),
        post(2.2, h * 0.53, [x, y + h / 2., z], Paint::RedWood).wearing(Material::Grain, 0.8),
        post(2.1, 0.18, [x, y + h * 0.15, z], Paint::Worn),
        post(2.1, 0.18, [x, y + h * 0.85, z], Paint::Worn),
        post(1.8, 0.1, [x, y + h + 0.01, z], Paint::LightWood),
    ]
}

fn barrel() -> Made {
    made("barrel", cask([0., 0., 0.], 3.)).first(&[Paint::RedWood, Paint::Worn, Paint::LightWood])
}

fn barrel_stack() -> Made {
    let mut pieces = cask([-1.15, 0., 0.], 3.);
    pieces.extend(cask([1.15, 0., 0.2], 3.));
    pieces.extend(cask([0., 3.0, 0.1], 2.95));
    made("barrel stack", pieces).first(&[Paint::RedWood, Paint::Worn, Paint::LightWood])
}

/// A plank bench on two board legs, a stretcher between them.
fn bench() -> Made {
    let pieces = vec![
        cuboid([6., 0.3, 1.3], [0., 1.6, 0.], Paint::Wood).wearing(Material::Planks, 1.3),
        cuboid([0.3, 1.45, 1.1], [-2.3, 0.73, 0.], Paint::DarkWood),
        cuboid([0.3, 1.45, 1.1], [2.3, 0.73, 0.], Paint::DarkWood),
        cuboid([4.4, 0.25, 0.25], [0., 0.6, 0.], Paint::DarkWood),
        cuboid([0.5, 0.35, 0.2], [-2.3, 1.3, 0.55], Paint::DarkWood),
        cuboid([0.5, 0.35, 0.2], [2.3, 1.3, 0.55], Paint::DarkWood),
    ];
    made("bench", pieces).first(&[Paint::Wood, Paint::DarkWood])
}

/// A chopping block: a bark-sided round, its pale cut top, an axe sunk in it, a log beside.
fn chopping_block() -> Made {
    let pieces = vec![
        post(2., 1.6, [0., 0.8, 0.], Paint::Bark).wearing(Material::Grain, 1.),
        post(1.9, 0.1, [0., 1.62, 0.], Paint::PaleWood),
        post(0.9, 0.11, [0., 1.63, 0.], Paint::LightWood),
        post(0.15, 2.6, [0.6, 2.5, 0.], Paint::LightWood).turned([0., 0., 145.]),
        cuboid([0.7, 0.5, 0.14], [0.05, 1.75, 0.], Paint::Steel).turned([0., 0., -35.]),
        rod(0.8, 1.6, [-1.5, 0.4, 0.8], Paint::Bark, 30., 0.),
        rod(0.7, 0.1, [-0.81, 0.4, 1.2], Paint::PaleWood, 30., 0.),
    ];
    made("chopping block", pieces).first(&[Paint::Bark, Paint::PaleWood, Paint::Steel])
}

/// Three crates stacked, the top one turned.
fn crate_stack() -> Made {
    let mut pieces = crate_box([2.6, 2.6, 2.6], [-1.4, 1.3, 0.], [5., 0., 0.]);
    pieces.extend(crate_box([2.4, 2.4, 2.4], [1.3, 1.2, 0.2], [-8., 0., 0.]));
    pieces.extend(crate_box([2., 2., 2.], [-0.9, 3.6, 0.], [15., 0., 0.]));
    made("crate stack", pieces).first(&[Paint::LightWood, Paint::DarkWood])
}

/// A handcart: a board box on two spoked wheels, a prop leg at its back, handles out to +x.
fn handcart() -> Made {
    let mut pieces = vec![
        cuboid([4.5, 0.3, 3.], [0., 2., 0.], Paint::Wood).wearing(Material::Planks, 1.5),
        cuboid([4.5, 0.9, 0.15], [0., 2.6, -1.45], Paint::Wood).wearing(Material::Boards, 0.6),
        cuboid([4.5, 0.9, 0.15], [0., 2.6, 1.45], Paint::Wood).wearing(Material::Boards, 0.6),
        cuboid([0.15, 0.9, 3.], [-2.2, 2.6, 0.], Paint::Wood).wearing(Material::Boards, 0.6),
        cuboid([4.6, 0.15, 0.2], [0., 3.05, -1.45], Paint::DarkWood),
        cuboid([4.6, 0.15, 0.2], [0., 3.05, 1.45], Paint::DarkWood),
        rod(0.2, 4., [4., 2., -1.], Paint::DarkWood, 0., -10.),
        rod(0.2, 4., [4., 2., 1.], Paint::DarkWood, 0., -10.),
        cuboid([0.25, 1.8, 0.25], [-1.9, 0.9, 0.], Paint::DarkWood),
    ];
    pieces.extend(spoked_wheel(3., 0.25, [0.4, 1.5, -1.7], false, 6));
    pieces.extend(spoked_wheel(3., 0.25, [0.4, 1.5, 1.7], false, 6));
    made("handcart", pieces).first(&[Paint::Wood, Paint::DarkWood, Paint::Worn])
}

/// A sign hung from a post's arm on two chains: a pale board in a dark frame, its name painted on.
fn hanging_sign() -> Made {
    let pieces = vec![
        post(0.5, 9., [0., 4.5, 0.], Paint::DarkWood).wearing(Material::Grain, 2.),
        cuboid([3.6, 0.35, 0.35], [1.6, 8.6, 0.], Paint::DarkWood),
        rod(0.2, 1.5, [0.55, 7.95, 0.], Paint::DarkWood, 0., 45.),
        cuboid([0.12, 0.6, 0.12], [1.2, 8.1, 0.], Paint::Iron),
        cuboid([0.12, 0.6, 0.12], [2.8, 8.1, 0.], Paint::Iron),
        cuboid([2.6, 1.8, 0.16], [2., 7., -0.03], Paint::DarkWood),
        cuboid([2.4, 1.6, 0.2], [2., 7., 0.], Paint::Cloth)
            .with("texts", json!([{"name": "name", "text": "INN", "ink": "7", "face": "0,0,1", "at": [0.5, 0.5], "size": [2, 1], "turn": 0}])),
    ];
    made("hanging sign", pieces).first(&[Paint::DarkWood, Paint::Cloth, Paint::Iron])
}

/// A lamp post: an iron post on a foot, an arm, a lantern hung from it.
fn lamp_post() -> Made {
    let mut pieces = vec![
        post(0.6, 0.6, [0., 0.3, 0.], Paint::Iron).tapered(0.7),
        post(0.3, 8.6, [0., 4.5, 0.], Paint::Iron),
        rod(0.15, 1.6, [0.7, 8.6, 0.], Paint::Iron, 0., 0.),
        rod(0.1, 1., [0.35, 8.25, 0.], Paint::Iron, 0., 45.),
        sphere([0.3, 0.3, 0.3], [0., 8.85, 0.], Paint::Worn),
    ];
    pieces.extend(lantern([1.4, 7.75, 0.]));
    pieces.push(flame(
        [0.26, 0.48, 0.26],
        [1.4, 7.7, 0.],
        "#ffc23a",
        3,
        0.03,
        1.6,
        &LAMP[..],
    ));
    made("lamp post", pieces)
        .first(&[Paint::Iron, Paint::Worn])
        .with("light", json!({"color": "#ffb86b", "motion": "steady", "night": true, "radius": 45, "strength": 1.2, "at": [1.4, 7.9, 0]}))
}

/// A mailbox on a post: a painted box under a little roof, a slot, its flag up.
fn mailbox() -> Made {
    let pieces = vec![
        cuboid([0.5, 3.6, 0.5], [0., 1.8, 0.], Paint::Weathered).wearing(Material::Grain, 1.),
        cuboid([1.8, 1.5, 1.4], [0., 4.35, 0.], Paint::Blue),
        cuboid([2.1, 0.2, 1.7], [0., 5.2, 0.], Paint::DarkWood),
        cuboid([1.9, 0.15, 1.5], [0., 3.55, 0.], Paint::DarkWood),
        cuboid([1.1, 0.15, 0.12], [0., 4.7, 0.68], Paint::Fixed("#1c1c20")),
        cuboid([0.12, 0.7, 0.12], [1., 5., 0.3], Paint::Weathered),
        cuboid([0.5, 0.3, 0.12], [1.25, 5.2, 0.3], Paint::Red),
    ];
    made("mailbox", pieces).first(&[Paint::Blue, Paint::Weathered, Paint::DarkWood])
}

/// A sack, scaled `s`, at `at`, leaning `lean`: a canvas body, a gathered neck, its tie.
fn sack([x, y, z]: [f64; 3], s: f64, lean: f64) -> Vec<Piece> {
    vec![
        sphere([1.6 * s, 2. * s, 1.4 * s], [x, y + s, z], Paint::Canvas)
            .turned([0., 0., lean])
            .wearing(Material::Burlap, 1.),
        post(0.5 * s, 0.45 * s, [x, y + 2.05 * s, z], Paint::Canvas).tapered(0.6),
        post(0.42 * s, 0.12, [x, y + 1.95 * s, z], Paint::Rope),
    ]
}

fn sack_pile() -> Made {
    let mut pieces = sack([-1.2, 0., 0.], 1., 10.);
    pieces.extend(sack([0.3, 0., -0.4], 1.1, -5.));
    pieces.extend(sack([1.6, 0., 0.3], 0.9, -15.));
    pieces.extend(sack([-0.3, 0., 0.9], 1., 5.));
    pieces.push(
        sphere([1.44, 1.8, 1.26], [-0.4, 2.5, 0.], Paint::Canvas)
            .turned([0., 0., 80.])
            .wearing(Material::Burlap, 1.),
    );
    pieces.push(post(0.45, 0.41, [-1.35, 2.62, 0.], Paint::Canvas).turned([0., 0., 80.]));
    made("sack pile", pieces).first(&[Paint::Canvas, Paint::Rope])
}

/// A signpost: a post with a cap, two pale boards pointing east and west, a name on each.
fn signpost() -> Made {
    let pieces = vec![
        post(0.4, 7.8, [0., 3.9, 0.], Paint::Weathered).wearing(Material::Grain, 2.),
        cone([0.55, 0.3, 0.55], [0., 7.95, 0.], Paint::DarkWood),
        cuboid([3.6, 0.8, 0.15], [1.7, 6.8, 0.], Paint::Cloth)
            .with("texts", json!([{"name": "east", "text": "MILLBROOK", "ink": "7", "face": "0,0,1", "at": [0.5, 0.5], "size": [3, 0.5], "turn": 0}])),
        cuboid([3.6, 0.8, 0.15], [-1.7, 5.7, 0.], Paint::Cloth)
            .with("texts", json!([{"name": "west", "text": "KINGSHOLD", "ink": "7", "face": "0,0,1", "at": [0.5, 0.5], "size": [3, 0.5], "turn": 0}])),
        wedge([0.8, 0.8, 0.15], [3.9, 6.8, 0.], Paint::Cloth).turned([0., 0., 90.]),
        wedge([0.8, 0.8, 0.15], [-3.9, 5.7, 0.], Paint::Cloth).turned([0., 0., -90.]),
        cuboid([4.2, 0.12, 0.18], [1.9, 7.2, 0.], Paint::DarkWood),
        cuboid([4.2, 0.12, 0.18], [-1.9, 6.1, 0.], Paint::DarkWood),
    ];
    made("signpost", pieces).first(&[Paint::Weathered, Paint::Cloth, Paint::DarkWood])
}

/// A three-legged stool: a round seat, splayed legs, a ring between them.
fn stool() -> Made {
    let mut pieces = vec![
        post(1.3, 0.2, [0., 1.8, 0.], Paint::Wood).wearing(Material::Grain, 0.8),
        post(0.9, 0.12, [0., 0.65, 0.], Paint::DarkWood),
    ];
    for a in [0., 120., 240.] {
        pieces.push(crate::furniture::splayed(
            0.18,
            1.75,
            [0.55, 0.4],
            a,
            Paint::DarkWood,
        ));
    }
    made("stool", pieces).first(&[Paint::Wood, Paint::DarkWood])
}

/// A plank table on four square legs with an apron.
fn table() -> Made {
    let mut pieces = vec![
        cuboid([6., 0.3, 3.], [0., 2.6, 0.], Paint::Wood).wearing(Material::Planks, 1.5),
        cuboid([5.4, 0.35, 2.5], [0., 2.3, 0.], Paint::DarkWood),
    ];
    pieces.extend(legs([5.55, 2.75], 2.45, 0.35, 0., Paint::DarkWood));
    made("table", pieces).first(&[Paint::Wood, Paint::DarkWood])
}

/// A spare wagon wheel leaning back against a wall at -z: an iron tyre on its rim, eight
/// spokes and a hub.
fn wagon_wheel() -> Made {
    let (s, c) = (-15f64).to_radians().sin_cos();
    let tilt = |x: f64, y: f64| [x, 1.75 + y * c, 0.4 + y * s];
    let ring: Vec<[f64; 4]> = (0..=16)
        .map(|k| {
            let a = k as f64 * std::f64::consts::TAU / 16.;
            let [x, y, z] = tilt(a.cos() * 1.68, a.sin() * 1.68);
            [x, y, z, 0.14]
        })
        .collect();
    let mut pieces = vec![
        tubes(&[tube(ring)], Paint::Wood, Section::POLE),
        zrod(0.8, 0.6, tilt(0., 0.), Paint::Worn).turned([0., 75., 0.]),
    ];
    for k in 0..4 {
        pieces.push(cuboid([0.18, 3.3, 0.14], tilt(0., 0.), Paint::Wood).turned([0., -15., k as f64 * 45.]));
    }
    made("wagon wheel", pieces).first(&[Paint::Wood, Paint::Worn])
}

/// A wooden bucket of water bound in iron hoops, a rope handle over it.
fn water_bucket() -> Made {
    let pieces = vec![
        post(1.4, 1.3, [0., 0.65, 0.], Paint::RedWood)
            .tapered(1.1)
            .wearing(Material::Grain, 0.5),
        post(1.2, 0.3, [0., 1.3, 0.], Paint::ClearWater).hole(),
        post(1.48, 0.12, [0., 0.3, 0.], Paint::Worn),
        post(1.5, 0.12, [0., 1.05, 0.], Paint::Worn),
    ];
    made("water bucket", pieces).first(&[Paint::RedWood, Paint::Worn, Paint::ClearWater])
}

/// A woodpile of split logs in three courses between two stakes, cut ends showing.
fn woodpile() -> Made {
    let mut pieces = vec![
        cuboid([0.3, 3., 0.3], [-2., 1.5, 0.], Paint::DarkWood),
        cuboid([0.3, 3., 0.3], [2., 1.5, 0.], Paint::DarkWood),
    ];
    for (y, xs) in [
        (0.45, &[-1.35, -0.45, 0.45, 1.35][..]),
        (1.25, &[-0.9, 0., 0.9][..]),
        (2.05, &[-0.45, 0.45][..]),
    ] {
        for &x in xs {
            pieces.push(zrod(0.9, 3., [x, y, 0.], Paint::Bark).wearing(Material::Grain, 1.));
            pieces.push(zrod(0.78, 0.1, [x, y, 1.52], Paint::PaleWood));
        }
    }
    made("woodpile", pieces).first(&[Paint::Bark, Paint::PaleWood, Paint::DarkWood])
}

const LAMP: [&str; 3] = [
    "AAgAf-gAALgAf_gAANgAgAgAAHgAgBgAAEgAgCgAAA",
    "AAgAf-gAAIgAf-gAAKgAf_gAAFgAgAgAADgAgBgAAA",
    "AAgAf-gAAIgAf-gAAJgAf_gAAFgAgAgAADgAgBgAAA",
];
