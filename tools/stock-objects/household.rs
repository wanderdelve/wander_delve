//! A cottage's things: its bed, chairs, chest and cupboards, its hearth and pots, a spinning wheel
//! and a loom, a candle and a meal laid out. They're the furniture collection's shapes in honey
//! cottage wood instead of red, and keep their old sizes, fronts (+z) and how they block.

use crate::furniture::{Bed, Front, Lid, bed, chest, cupboard, legs, rug, shelves, splayed};
use crate::kit::*;
use serde_json::json;
use std::f64::consts::TAU;
use wanderdelve_render::objects::tubes::Tube;

/// Fine furniture's woods, swapped for a cottage's: honey bodies, lighter fronts.
const COTTAGE: &[(Paint, Paint)] = &[(Paint::RedWood, Paint::Wood), (Paint::Wood, Paint::LightWood)];

pub fn build() -> Vec<Made> {
    vec![
        bed("bed", [3.8, 6.8], Bed::Plain).recoloured(COTTAGE),
        candlestick(),
        cauldron(),
        chair(),
        chest("chest", [3., 1.6, 1.8], Lid::Round, Paint::Wood),
        cooking_pot_on_tripod(),
        cot(),
        dresser_with_plates(),
        hearth(),
        loom(),
        rug("rug", [6.4, 4.4], Paint::Fabric),
        shelf(),
        spinning_wheel(),
        table_setting(),
        cupboard("wardrobe", [4., 6.85, 2.1], Front::Doors(2)).recoloured(COTTAGE),
    ]
}

/// A cottage chair, its back at -z: a planked seat on dark legs, a short solid back of boards
/// between two posts.
fn chair() -> Made {
    let seat = 1.5;
    let mut pieces =
        vec![cuboid([1.5, 0.3, 1.5], [0., seat, 0.], Paint::Wood).wearing(Material::Planks, 1.5)];
    pieces.extend(legs([1.4, 1.4], seat - 0.15, 0.28, 0., Paint::DarkWood));
    for x in [-0.6, 0.6] {
        pieces
            .push(cuboid([0.28, 1.85, 0.28], [x, seat + 0.92, -0.6], Paint::DarkWood).turned([0., -4., 0.]));
    }
    pieces
        .push(cuboid([1.15, 1.2, 0.18], [0., seat + 0.95, -0.62], Paint::Wood).wearing(Material::Boards, 1.));
    pieces.push(cuboid([1.55, 0.3, 0.3], [0., 3.25, -0.65], Paint::LightWood));
    pieces.push(cuboid([1.2, 0.18, 0.18], [0., 0.5, 0.], Paint::DarkWood));
    made("chair", pieces)
        .first(&[Paint::Wood, Paint::DarkWood, Paint::LightWood])
        .see_through()
}

/// A low wooden cot: a frame on short legs, a straw mattress, a blanket and a bolster.
fn cot() -> Made {
    let mut pieces = vec![
        cuboid([2.8, 0.35, 6.4], [0., 1.05, 0.], Paint::Wood).wearing(Material::Planks, 2.),
        cuboid([2.5, 0.3, 6.], [0., 1.35, 0.], Paint::Straw),
        cuboid([2.6, 0.22, 4.4], [0., 1.55, 0.85], Paint::Patch),
        rod(0.7, 2.3, [0., 1.7, -2.55], Paint::Cloth, 0., 0.),
    ];
    pieces.extend(legs([2.7, 6.3], 0.9, 0.3, 0., Paint::DarkWood));
    made("cot", pieces).first(&[Paint::Patch, Paint::Wood, Paint::Straw])
}

/// A dresser: a cupboard below and a rack of plates and jugs above, against a wall at -z.
fn dresser_with_plates() -> Made {
    let mut m = cupboard("dresser with plates", [4.8, 3.2, 2.], Front::Doors(2)).recoloured(COTTAGE);
    m.pieces.extend([
        cuboid([4.5, 2.8, 0.2], [0., 4.6, -0.85], Paint::Wood).wearing(Material::Boards, 1.5),
        cuboid([4.6, 0.25, 0.9], [0., 4.75, -0.45], Paint::LightWood),
        cuboid([4.9, 0.25, 1.], [0., 5.88, -0.45], Paint::DarkWood),
        cuboid([4.5, 0.14, 0.12], [0., 3.75, -0.25], Paint::DarkWood),
    ]);
    for x in [-1.5, -0.5, 0.5, 1.5] {
        m.pieces
            .push(post(0.95, 0.12, [x, 5.38, -0.6], Paint::Cloth).turned([0., 75., 0.]));
        m.pieces
            .push(post(0.55, 0.12, [x, 5.39, -0.55], Paint::Blue).turned([0., 75., 0.]));
    }
    for x in [-1.2, 1.2] {
        m.pieces
            .push(post(0.6, 0.75, [x, 3.6, 0.2], Paint::Blue).tapered(0.7));
        m.pieces.push(post(0.48, 0.12, [x, 4.02, 0.2], Paint::Cloth));
    }
    m.first(&[Paint::Wood, Paint::Cloth, Paint::Blue])
}

/// Open shelves of pots, jars and a basket.
fn shelf() -> Made {
    let mut m = shelves("shelf", 5., 6., 3, None).recoloured(COTTAGE);
    for [x, y, d, h, k] in [
        [-1.6, 0.18, 0.6, 0.9, 0.],
        [-0.9, 0.18, 0.5, 0.7, 1.],
        [1.3, 0.18, 0.55, 0.75, 0.],
        [0.4, 1.98, 0.9, 0.9, 2.],
        [1.4, 1.98, 0.5, 0.8, 1.],
        [1.9, 1.98, 0.45, 0.7, 1.],
        [1.3, 3.78, 0.6, 0.9, 0.],
    ] {
        let paint = [Paint::Clay, Paint::Blue, Paint::Gourd][k as usize];
        m.pieces.push(if k == 2. {
            sphere([d, h, d], [x, y + h / 2., 0.], paint)
        } else {
            post(d, h, [x, y + h / 2., 0.], paint).tapered(if k == 0. { 0.6 } else { 0.9 })
        });
    }
    m.pieces
        .push(cuboid([1.6, 1., 0.9], [-1., 4.28, 0.], Paint::Straw).wearing(Material::Thatch, 1.));
    m.first(&[Paint::Wood, Paint::Clay, Paint::Blue])
}

/// A candle in a brass candlestick: a foot, a stem, a drip pan, the candle and its flame.
fn candlestick() -> Made {
    let pieces = vec![
        post(0.6, 0.14, [0., 0.07, 0.], Paint::Bronze),
        post(0.18, 0.8, [0., 0.5, 0.], Paint::Bronze).tapered(0.7),
        post(0.5, 0.12, [0., 0.92, 0.], Paint::Gold),
        post(0.22, 0.8, [0., 1.38, 0.], Paint::Cloth),
        flame(
            [0.24, 0.48, 0.24],
            [0., 2., 0.],
            "#ffc23a",
            4,
            0.03,
            1.6,
            &[
                "AAgAf-gAAKgAf_gAAMgAgAgAAGgAgBgAAEgAgCgAAA",
                "AAgAf-gAAIgAf-gAAJgAf_gAAFgAgAgAADgAgBgAAA",
                "AAgAf-gAAHgAf-gAAIgAf_gAAEgAgAgAADgAgAgAAA",
            ],
        ),
    ];
    made("candlestick", pieces)
        .first(&[Paint::Bronze, Paint::Cloth, Paint::Gold])
        .with("light", json!({"color": "#ffad5c", "motion": "flicker", "radius": 16, "strength": 0.9, "at": [0, 1.9, 0]}))
        .see_through()
}

/// A cast iron cauldron on three stubby legs, worn rim and lugs, full of brew.
fn cauldron() -> Made {
    let mut pieces = vec![
        sphere([3., 2.4, 3.], [0., 1.8, 0.], Paint::Rusty),
        post(2.3, 1.2, [0., 3., 0.], Paint::Brew).hole(),
        post(2.75, 0.3, [0., 2.93, 0.], Paint::Worn),
    ];
    for a in [0f64, 120., 240.] {
        let (s, c) = a.to_radians().sin_cos();
        pieces.push(post(0.4, 0.8, [c, 0.4, s], Paint::Rusty).tapered(0.7));
    }
    for z in [-1.45, 1.45] {
        pieces.push(cuboid([0.5, 0.3, 0.25], [0., 2.6, z], Paint::Worn));
    }
    made("cauldron", pieces).first(&[Paint::Rusty, Paint::Brew, Paint::Worn])
}

/// One layer of stock fire: its colour, size, offset from the fire's foot, ramp and tongues.
type Tongues = (&'static str, [f64; 3], [f64; 3], u32, &'static [&'static str]);

/// Logs laid in a star with the stock fire on them, glowing at their heart.
fn campfire(at: [f64; 3], tongues: [Tongues; 3], sway: f64, speed: f64) -> Vec<Piece> {
    let [x, y, z] = at;
    let mut pieces = vec![];
    for yaw in [0., 60., 120.] {
        pieces.push(rod(0.3, 1.8, [x, y + 0.17, z], Paint::Bark, yaw, 0.));
    }
    pieces.push(sphere([0.9, 0.25, 0.9], [x, y + 0.2, z], Paint::Glow));
    for (hex, size, off, ramp, tubes) in tongues {
        pieces.push(flame(
            size,
            [x + off[0], y + off[1], z + off[2]],
            hex,
            ramp,
            sway,
            speed,
            tubes,
        ));
    }
    pieces
}

/// A pot hung over a fire from three lashed poles, on a hook and chain.
fn cooking_pot_on_tripod() -> Made {
    let mut pieces = vec![];
    for a in [0f64, 120., 240.] {
        pieces.push(splayed(0.24, 4.8, [1.95, 0.12], a, Paint::Weathered).wearing(Material::Grain, 2.));
    }
    pieces.push(tubes(
        &[tube(lashing([0., 0.], 0.2, [4.5, 4.85], 2., 0.05))],
        Paint::Rope,
        Section::POLE,
    ));
    pieces.push(post(0.12, 1.15, [0., 3.95, 0.], Paint::Iron));
    pieces.push(sphere([1.6, 1.25, 1.6], [0., 2.85, 0.], Paint::Rusty));
    pieces.push(post(1.3, 0.2, [0., 3.4, 0.], Paint::Worn));
    pieces.extend(campfire(
        [0., 0., 0.],
        [
            ("#c22a08", [1.06, 1.21, 0.95], [0., 0.71, 0.], 3, &TRIPOD_OUTER),
            ("#ff8a1e", [0.73, 1.47, 0.73], [0., 0.91, 0.], 5, &TRIPOD_MIDDLE),
            ("#ffc23a", [0.4, 1.56, 0.47], [0.1, 0.91, 0.], 4, &TRIPOD_CORE),
        ],
        0.08,
        1.11,
    ));
    made("cooking pot on tripod", pieces)
        .first(&[Paint::Rusty, Paint::Weathered, Paint::Bark])
        .with("light", json!({"color": "#ff9a40", "motion": "flicker", "radius": 30, "strength": 1.2, "at": [0, 0.8, 0]}))
        .see_through()
}

/// Soot, inside a hearth.
const SOOT: Paint = Paint::Fixed("#3a302a");

/// A cottage's cooking hearth opening to +z: stone jambs and a lintel round a sooty back, a mantel,
/// a chimney, and a fire burning on the hearthstone in front.
fn hearth() -> Made {
    let mut pieces = vec![
        cuboid([1.2, 4.5, 2.5], [-2.4, 2.25, 0.], Paint::Stone).wearing(Material::Blocks, 1.5),
        cuboid([1.2, 4.5, 2.5], [2.4, 2.25, 0.], Paint::Stone).wearing(Material::Blocks, 1.5),
        cuboid([3.6, 1.7, 2.5], [0., 3.65, 0.], Paint::Stone).wearing(Material::Blocks, 1.5),
        cuboid([3.6, 2.8, 0.8], [0., 1.4, -0.85], SOOT),
        cuboid([6.6, 0.5, 2.9], [0., 4.6, 0.1], Paint::LightStone),
        cuboid([2.8, 6.4, 2.], [0., 8.05, -0.25], Paint::Stone).wearing(Material::Blocks, 1.5),
        cuboid([3.2, 0.4, 2.3], [0., 11.3, -0.25], Paint::LightStone),
        cuboid([5., 0.3, 3.], [0., 0.15, 1.5], Paint::LightStone),
    ];
    pieces.extend(campfire(
        [0., 0.3, 2.],
        [
            ("#c22a08", [1.2, 1.28, 1.11], [0., 0.55, 0.], 4, &HEARTH_OUTER),
            ("#ff8a1e", [0.8, 1.58, 0.75], [0., 0.65, 0.], 6, &HEARTH_MIDDLE),
            ("#ffc23a", [0.54, 1.75, 0.51], [0., 0.75, 0.], 5, &HEARTH_CORE),
        ],
        0.09,
        1.29,
    ));
    made("hearth", pieces)
        .first(&[Paint::Stone, Paint::LightStone, Paint::Bark])
        .with("light", json!({"color": "#ff9a40", "motion": "flicker", "radius": 30, "strength": 1.2, "at": [0, 1.2, 2]}))
}

/// A loom: a frame of posts, the warp beam high at the back and the cloth beam low at the front,
/// threads stretched between them and woven cloth rolled on, a bench across the front.
fn loom() -> Made {
    let mut pieces = vec![];
    for x in [-2., 2.] {
        pieces.push(cuboid([0.32, 5., 0.32], [x, 2.5, -1.], Paint::Wood).wearing(Material::Grain, 2.));
        pieces.push(cuboid([0.32, 3., 0.32], [x, 1.5, 1.], Paint::Wood).wearing(Material::Grain, 2.));
        pieces.push(cuboid([0.3, 0.3, 2.3], [x, 0.4, 0.], Paint::DarkWood));
        pieces.push(cuboid([0.3, 0.3, 2.3], [x, 2.95, 0.], Paint::DarkWood));
    }
    pieces.push(rod(0.4, 4.5, [0., 4.8, -1.], Paint::LightWood, 0., 0.));
    pieces.push(rod(0.55, 4.5, [0., 2.85, 1.], Paint::Fabric, 0., 0.));
    let lean = 2f64.atan2(1.95).to_degrees();
    pieces.push(cuboid([3.6, 2.8, 0.1], [0., 3.85, 0.], Paint::Cloth).turned([0., lean - 90., 0.]));
    pieces.push(cuboid([3.6, 1., 0.12], [0., 3.2, 0.62], Paint::Fabric).turned([0., lean - 90., 0.]));
    pieces.push(cuboid([3.8, 0.2, 0.2], [0., 3.55, 0.3], Paint::DarkWood));
    made("loom", pieces)
        .first(&[Paint::Wood, Paint::Fabric, Paint::Cloth])
        .see_through()
}

/// A spinning wheel: a sloped bench on three legs, a spoked wheel on two uprights, and a distaff
/// of wool.
fn spinning_wheel() -> Made {
    let (cx, cy, r) = (0.7, 3.2, 1.25);
    let rim = tube(
        (0..=16)
            .map(|i| {
                let a = i as f64 * TAU / 16.;
                [cx + a.cos() * r, cy + a.sin() * r, 0., 0.09]
            })
            .collect(),
    );
    let spokes: Vec<Tube> = (0..4)
        .map(|k| {
            let a = k as f64 * TAU / 8.;
            tube(vec![
                [cx + a.cos() * r, cy + a.sin() * r, 0., 0.05],
                [cx - a.cos() * r, cy - a.sin() * r, 0., 0.05],
            ])
        })
        .collect();
    let pieces = vec![
        cuboid([3.2, 0.3, 0.9], [0., 1.4, 0.], Paint::Wood)
            .turned([0., 0., 8.])
            .wearing(Material::Planks, 1.5),
        post(0.22, 1.4, [-1.2, 0.7, -0.3], Paint::DarkWood),
        post(0.22, 1.4, [-1.2, 0.7, 0.3], Paint::DarkWood),
        post(0.22, 1.2, [1.3, 0.6, 0.], Paint::DarkWood),
        cuboid([0.2, 2.2, 0.2], [cx, 2.5, -0.25], Paint::DarkWood),
        cuboid([0.2, 2.2, 0.2], [cx, 2.5, 0.25], Paint::DarkWood),
        tubes(&[rim], Paint::LightWood, Section::POLE),
        tubes(&spokes, Paint::LightWood, Section::POLE),
        post(0.4, 0.6, [cx, cy, 0.], Paint::DarkWood).turned([0., 90., 0.]),
        cuboid([0.2, 1., 0.2], [-1.1, 2.1, 0.], Paint::DarkWood),
        sphere([0.6, 0.55, 0.5], [-1.1, 2.8, 0.], Paint::Cloth),
    ];
    made("spinning wheel", pieces)
        .first(&[Paint::Wood, Paint::Cloth, Paint::DarkWood])
        .see_through()
}

/// A meal set out: two plates with bread on them, two tankards banded in worn iron.
fn table_setting() -> Made {
    let mut pieces = vec![];
    for [x, z] in [[-0.8, 0.], [0.8, 0.3]] {
        pieces.push(post(1., 0.1, [x, 0.05, z], Paint::Cloth));
        pieces.push(post(0.7, 0.1, [x, 0.07, z], Paint::Blue));
    }
    pieces.push(sphere([0.7, 0.4, 0.5], [-0.8, 0.27, 0.], Paint::Food));
    pieces.push(sphere([0.5, 0.35, 0.5], [0.8, 0.24, 0.3], Paint::Food));
    for [x, z] in [[-0.2, -0.7], [1.3, -0.5]] {
        pieces.push(post(0.45, 0.7, [x, 0.35, z], Paint::RedWood).tapered(1.1));
        pieces.push(post(0.5, 0.12, [x, 0.6, z], Paint::Worn));
        pieces.push(cuboid([0.12, 0.4, 0.15], [x + 0.28, 0.38, z], Paint::RedWood));
    }
    made("table setting", pieces)
        .first(&[Paint::Cloth, Paint::RedWood, Paint::Food])
        .see_through()
}

const TRIPOD_OUTER: [&str; 7] = [
    "AAgEf7gAAQgDf9gAASgDf-gAAPgCgAgBAKgCgCgBAHgCgDgBAEgCgFgBAA",
    "AAgCf7gDAQgCf9gDASgBf-gCAPgBgAgCAKgBgBgCAHgBgDgCAEgBgFgCAA",
    "AAf9f7gDAQf-f9gCASf-f_gCAPf-gAgCAKf-gCgBAHf-gEgBAEf-gGgBAA",
    "AAf8f7gAAQf9f8gAASf9f-gAAPf-f_gAAKf-gAgAAHf-gCgAAEf-gDgAAA",
    "AAf-f7f9AQf-f9f9ASf_f-f-APf_gAf-AKf_gBf-AHf_gDf-AEf_gEf-AA",
    "AAgBf7f9AQgBf9f9ASgBf-f9APgBgAf-AKgBgBf-AHgAgDf-AEgAgEf-AA",
    "AAgDf7f-AQgCf9f-ASgCf-f-APgCgAf-AKgBgBf-AHgBgDf-AEgBgEf-AA",
];
const TRIPOD_MIDDLE: [&str; 5] = [
    "AAgCf5gAAPgCf7gAARgCf9gAAOgBf_gAAJgBgBgAAHgBgDgAAEgCgFgAAA",
    "AAgAf5gCAPgAf7gCARgAf9gCAOgAf_gBAJgAgCgBAHgAgEgBAEgAgGgCAA",
    "AAf-f5gBAPf-f7gBARf_f9gBAOf_f_gBAJf_gBgAAHf_gEgAAEf-gGgAAA",
    "AAf_f5f-APf_f7f-ARf_f9f_AOf_f_f_AJf_gBf_AHf_gDf_AEf_gFf_AA",
    "AAgBf5f-APgBf7f_ARgBf-f_AOgBgAf_AJgBgCf_AHgBgEf_AEgBgHf_AA",
];
const TRIPOD_CORE: [&str; 3] = [
    "AAgAf5gAANgAf7gAAPgAf-gAAMgAgAgAAIgAgCgAAGgAgFgAAEgAgHgAAA",
    "AAf_f5gBANf_f7gAAPf_f-gAAMf_gAgAAIf_gDgBAGf_gFgBAEf-gIgBAA",
    "AAf_f5f_ANf_f7f_APf_f-f_AMf_gAf_AIf_gCf_AGf_gFf_AEf_gHf_AA",
];
const HEARTH_OUTER: [&str; 7] = [
    "AAgEf6gBASgEf8gBAVgDf-gBASgDgAgBALgCgCgBAIgCgEgBAFgCgGgBAA",
    "AAgDf6gDASgCf8gDAVgCf-gDASgBf_gCALgBgBgCAIgBgDgCAFgBgFgCAA",
    "AAf9f6gDASf-f8gDAVf-f-gCASf-f_gCALf-gBgCAIf-gDgCAFf-gFgCAA",
    "AAf8f6gBASf8f8gBAVf9f9gBASf9f_gBALf-gBgBAIf-gCgBAFf-gEgBAA",
    "AAf9f6f9ASf-f8f9AVf-f9f9ASf-f_f-ALf_gBf-AIf_gCf-AFf_gEf-AA",
    "AAgBf6f8ASgBf8f8AVgAf-f9ASgAgAf9ALgAgCf9AIgAgEf-AFgAgGf9AA",
    "AAgEf6f-ASgDf8f-AVgDf-f-ASgCf_f-ALgCgBf_AIgCgDf_AFgCgFf_AA",
];
const HEARTH_MIDDLE: [&str; 5] = [
    "AAgCf5gBARgCf7gBAUgCf-gBARgBgAgBALgBgDgBAIgBgFgBAFgCgIgBAA",
    "AAgAf5gCARgAf7gCAUgAf-gCARgAgAgCALgAgDgCAIgAgFgCAFgAgHgCAA",
    "AAf-f5gAARf-f7gAAUf-f-gAARf-gAgAALf-gDgAAIf-gFgAAFf-gIgBAA",
    "AAf-f5f-ARf-f7f_AUf_f-f_ARf_gAf_ALf_gDf_AIf_gFf_AFf-gIf_AA",
    "AAgCf5f-ARgCf7f_AUgBf-f_ARgBgAf_ALgBgDf_AIgCgFf_AFgCgIf_AA",
];
const HEARTH_CORE: [&str; 3] = [
    "AAgBf4gAAPgBf7gAARgBf9gAAPgBgAgAAJgBgCgAAHgBgFgAAEgCgIgAAA",
    "AAf_f4gBAPf_f7gAARf_f-gAAPf_gAgAAJf_gDgAAHf_gGgBAEf_gJgBAA",
    "AAgAf4f_APgAf7f_ARgAf9f_APgAgAf_AJgAgDf_AHgAgGf_AEgAgIf-AA",
];
