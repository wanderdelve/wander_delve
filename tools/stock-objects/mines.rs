//! A mine's fittings: the timber sets and props holding its roof up, rails and a cart for its ore,
//! a lantern on a post, crates, tools, ore and the spoil heaped outside. Each keeps its old size,
//! how it blocks and its light, as worlds place them. Timber is old and weathered, the rails and
//! tools pale worn metal, and the rock the cave's own.

use crate::kit::*;
use serde_json::json;

/// Every size here is the old one's, so a placed one still fits its drift.
pub fn build() -> Vec<Made> {
    vec![
        mine_cart(),
        mine_rails(),
        mine_timbering(),
        pickaxe(),
        ore_lumps().varying([0.9, 1.1], 0.1),
        mine_lantern(),
        crate_stack(),
        spoil_heap().varying([0.9, 1.1], 0.1),
        shovel_and_pick(),
        timber_prop(),
    ]
}

/// Where `[x, z]` goes when turned `yaw` degrees about up, as a piece's turn turns it.
fn yawed([x, z]: [f64; 2], yaw: f64) -> [f64; 2] {
    let (s, c) = yaw.to_radians().sin_cos();
    [x * c + z * s, -x * s + z * c]
}

/// A post of round timber `d` across from the floor to `top`, leaning `lean` degrees about z.
fn timber(d: f64, top: f64, [x, z]: [f64; 2], lean: f64, paint: Paint) -> Piece {
    post(d, top, [x, top / 2., z], paint)
        .wearing(Material::Grain, 2.)
        .tipped(lean, [x, 0.])
}

/// An ore tub on four small wheels: a box of boards bound at its rims and corners, on a frame of
/// two dark beams, heaped with ore.
fn mine_cart() -> Made {
    let (w, d) = (4., 2.6);
    let mut pieces = vec![
        cuboid([w, 2.1, d], [0., 2., 0.], Paint::Wood).wearing(Material::Boards, 1.),
        cuboid([w + 0.1, 0.3, d + 0.1], [0., 2.95, 0.], Paint::Worn),
        cuboid([w + 0.1, 0.3, d + 0.1], [0., 1.1, 0.], Paint::Worn),
    ];
    for x in [-1., 1.] {
        for z in [-1., 1.] {
            pieces.push(cuboid(
                [0.3, 1.6, 0.3],
                [x * (w / 2. - 0.08), 2.02, z * (d / 2. - 0.08)],
                Paint::Worn,
            ));
        }
    }
    for z in [-0.75, 0.75] {
        pieces.push(cuboid([w - 0.2, 0.35, 0.4], [0., 0.85, z], Paint::DarkWood));
    }
    for x in [-1.3, 1.3] {
        pieces.push(zrod(0.2, d + 0.2, [x, 0.6, 0.], Paint::Iron));
        for z in [-1.2, 1.2] {
            pieces.push(wheel(1.2, 0.25, [x, 0.6, z], Paint::Worn));
            pieces.push(wheel(0.45, 0.3, [x, 0.6, z * 1.04], Paint::Steel));
        }
    }
    let r = &mut Steady::named("mines/mine cart");
    pieces.push(sphere([3.6, 1.3, 2.3], [0., 3.15, 0.], Paint::Ore));
    for [x, z, s] in [
        [-1., 0.4, 0.8],
        [0.6, -0.5, 0.9],
        [1.3, 0.5, 0.6],
        [-0.2, 0.1, 0.7],
    ] {
        let paint = if s < 0.65 { Paint::Gold } else { Paint::Rock };
        pieces.push(
            dodecahedron([s, s * 0.75, s * 0.85], [x, 3.4 + s * 0.15, z], paint).turned([
                r.next(0., 360.),
                r.next(-20., 20.),
                r.next(-20., 20.),
            ]),
        );
    }
    made("mine cart", pieces).first(&[Paint::Wood, Paint::Worn, Paint::Ore])
}

/// An 8 ft length of track: two rails on five sleepers, spiked down. Its ends are square, so
/// lengths laid end to end run on.
fn mine_rails() -> Made {
    let r = &mut Steady::named("mines/mine rails");
    let mut pieces = vec![];
    for z in [-1.2, 1.2] {
        pieces.push(cuboid([8., 0.22, 0.26], [0., 0.41, z], Paint::Worn));
        pieces.push(cuboid([8., 0.1, 0.2], [0., 0.55, z], Paint::Steel));
    }
    for x in [-3.4, -1.7, 0., 1.7, 3.4] {
        let long = 3.4 * r.next(0.95, 1.05);
        pieces.push(
            cuboid(
                [0.6 * r.next(0.85, 1.1), 0.3, long],
                [x, 0.15, r.next(-0.1, 0.1)],
                Paint::Weathered,
            )
            .turned([r.next(-4., 4.), 0., 0.]),
        );
        for z in [-1.2, 1.2] {
            pieces.push(cuboid([0.16, 0.12, 0.42], [x, 0.36, z], Paint::Iron));
        }
    }
    made("mine rails", pieces)
        .first(&[Paint::Worn, Paint::Weathered, Paint::Steel])
        .walk_through()
        .see_through()
}

/// A timber set across a drift: two posts leaning in, a cap beam across them, braces at the
/// corners, and lagging boards laid over the cap to hold the roof.
fn mine_timbering() -> Made {
    let mut pieces = vec![
        timber(1., 9., [-4., 0.], -2., Paint::Weathered),
        timber(1., 9., [4., 0.], 2., Paint::Weathered),
        cuboid([10., 0.95, 1.1], [0., 9.07, 0.], Paint::Wood).wearing(Material::Grain, 2.),
    ];
    for x in [-1., 1.] {
        pieces.push(cuboid([2.2, 0.7, 0.8], [x * 3.15, 8.15, 0.], Paint::Wood).turned([0., 0., x * 45.]));
        pieces.push(cuboid([0.5, 0.45, 1.15], [x * 4., 8.4, 0.], Paint::PaleWood));
        pieces.push(cuboid([1.6, 0.4, 1.5], [x * 4.05, 0.2, 0.], Paint::PaleWood));
    }
    let r = &mut Steady::named("mines/mine timbering");
    for k in 0..6 {
        let x = -3.9 + k as f64 * 1.56 + r.next(-0.12, 0.12);
        pieces.push(
            cuboid(
                [1.2 * r.next(0.85, 1.1), 0.32, 3.2 * r.next(0.9, 1.)],
                [x, 9.72, r.next(-0.15, 0.15)],
                Paint::Weathered,
            )
            .turned([r.next(-4., 4.), 0., 0.]),
        );
    }
    let cut = json!([{"along": [0, 0, 1], "outline": [[-3.5, -1, 0], [3.5, -1, 0], [3.5, 7.4, 0], [-3.5, 7.4, 0]]}]);
    made("mine timbering", pieces)
        .first(&[Paint::Weathered, Paint::Wood, Paint::PaleWood])
        .with("sightCuts", cut)
}

/// A pick's head lying flat: an eye block on its handle, and two tapered steel points out of it
/// along z.
fn pick_head(at: [f64; 3], long: f64) -> Vec<Piece> {
    let [x, y, z] = at;
    let mut head = vec![cuboid([0.42, 0.3, 0.46], at, Paint::Worn)];
    for side in [-1., 1.] {
        head.push(
            post(0.3, long, [x, y, z + side * (long / 2. + 0.2)], Paint::Steel)
                .turned([0., side * 90., 0.])
                .tapered(0.3),
        );
    }
    head
}

/// A pickaxe lying on the floor: its handle along x, wrapped at its end, and its head at the
/// east end.
fn pickaxe() -> Made {
    let mut pieces = vec![
        rod(0.24, 3.4, [0., 0.14, 0.], Paint::LightWood, 0., 0.),
        rod(0.3, 0.7, [-1.3, 0.15, 0.], Paint::Leather, 0., 0.),
    ];
    pieces.extend(pick_head([1.7, 0.15, 0.], 1.));
    made("pickaxe", pieces).see_through()
}

/// A shovel stood on its blade's edge at `x`, leaning `lean` degrees: a steel blade, a socket,
/// a handle and a grip across its top.
fn shovel(x: f64, lean: f64) -> Vec<Piece> {
    [
        post(0.2, 3.3, [x, 2.75, 0.], Paint::LightWood),
        cuboid([0.9, 1.1, 0.12], [x, 0.6, 0.], Paint::Worn),
        cuboid([0.92, 0.16, 0.14], [x, 0.1, 0.], Paint::Steel),
        post(0.3, 0.5, [x, 1.3, 0.], Paint::Worn).tapered(0.7),
        cuboid([0.5, 0.18, 0.3], [x, 4.42, 0.], Paint::DarkWood),
    ]
    .into_iter()
    .map(|p| p.tipped(lean, [x, 0.]))
    .collect()
}

/// A pick stood on its handle's end at `x`, `z`, leaning `lean` degrees, its head across its top.
fn standing_pick(x: f64, z: f64, lean: f64) -> Vec<Piece> {
    let top = 3.4;
    let mut pieces = vec![
        post(0.2, top, [x, top / 2., z], Paint::LightWood),
        cuboid([0.42, 0.46, 0.4], [x, top, z], Paint::Worn),
    ];
    for side in [-1., 1.] {
        pieces.push(
            post(0.3, 0.85, [x + side * 0.62, top, z], Paint::Steel)
                .turned([0., 0., -side * 90.])
                .tapered(0.3),
        );
    }
    pieces.into_iter().map(|p| p.tipped(lean, [x, 0.])).collect()
}

/// A shovel and a pick stood leaning, as against a drift's wall.
fn shovel_and_pick() -> Made {
    let mut pieces = shovel(0.7, 18.);
    pieces.extend(standing_pick(0.76, 0.4, -15.));
    made("shovel and pick", pieces).see_through()
}

/// Lumps of rock broken from a vein, the ore showing in bright nuggets, one face fresh.
fn ore_lumps() -> Made {
    let r = &mut Steady::named("mines/ore lumps");
    let mut pieces = vec![];
    for [w, h, d, x, z] in [
        [2.1, 1.3, 1.8, 0., 0.],
        [1.45, 1., 1.3, 1.45, 0.55],
        [1.25, 0.85, 1.05, -1.25, 0.75],
        [0.8, 0.55, 0.7, -0.9, -0.75],
    ] {
        let paint = if w < 1. { Paint::LightStone } else { Paint::Rock };
        let lump = dodecahedron([w, h, d], [x, h * 0.45, z], paint).turned([
            r.next(0., 360.),
            r.next(-12., 12.),
            r.next(-12., 12.),
        ]);
        pieces.push(if w > 1.3 {
            lump.wearing(Material::Rock, 3.)
        } else {
            lump
        });
    }
    for [s, x, y, z] in [
        [0.55, 0.3, 1.15, 0.45],
        [0.45, -0.5, 1.0, -0.4],
        [0.4, 1.6, 0.9, 0.5],
        [0.35, -1.2, 0.75, 0.95],
        [0.3, 0.8, 0.95, -0.55],
    ] {
        pieces.push(dodecahedron([s, s * 0.8, s], [x, y, z], Paint::Gold).turned([
            r.next(0., 360.),
            20.,
            10.,
        ]));
    }
    made("ore lumps", pieces)
}

/// A post with an arm out along x and a lantern hung from it: an iron frame with thin bars round
/// a small flame. It's lit day and night, since mines are dark either way.
fn mine_lantern() -> Made {
    let (lx, ly) = (1.6, 5.4);
    let mut pieces = vec![
        timber(0.65, 6.75, [0., 0.], 1., Paint::Weathered),
        cuboid([2.3, 0.4, 0.45], [0.85, 6.75, 0.], Paint::Wood).wearing(Material::Grain, 2.),
        cuboid([0.9, 0.4, 0.35], [0.45, 6.25, 0.], Paint::Wood).turned([0., 0., -40.]),
        cuboid([1.2, 0.45, 1.], [0., 0.22, 0.], Paint::PaleWood),
        post(0.12, 0.55, [lx, 6.3, 0.], Paint::Iron),
        cone([0.95, 0.4, 0.95], [lx, ly + 0.65, 0.], Paint::Iron),
        post(0.85, 0.12, [lx, ly + 0.45, 0.], Paint::Worn),
        post(0.85, 0.14, [lx, ly - 0.5, 0.], Paint::Worn),
        post(0.75, 0.2, [lx, ly - 0.65, 0.], Paint::Iron),
    ];
    for [x, z] in [[0.33, 0.33], [0.33, -0.33], [-0.33, 0.33], [-0.33, -0.33]] {
        pieces.push(post(0.1, 0.85, [lx + x, ly, z], Paint::Iron));
    }
    pieces.push(
        Piece::new(
            "flowingSurface",
            [0.24, 0.5, 0.24],
            [lx, ly - 0.15, 0.],
            Paint::Fixed("#ffc23a"),
        )
        .with("surface", json!("flame"))
        .with("ramp", json!(4))
        .with("dissolve", json!({"end": 0.5, "edges": 0.6}))
        .with("sway", json!({"reach": 0.03}))
        .with("speed", json!(1.6))
        .with(
            "tubes",
            json!([
                "AAgAf-gAAKgAf_gAAMgAgAgAAGgAgBgAAEgAgDgAAA",
                "AAgAf-gAAIgAf_gAAJgAgAgAAFgAgAgAADgAgBgAAA",
                "AAgAf-gAAHgAf_gAAIgAf_gAAEgAgAgAADgAgBgAAA"
            ]),
        ),
    );
    pieces.push(post(0.2, 0.12, [lx, ly - 0.38, 0.], Paint::Glow));
    let light =
        json!({"color": "#ffcf7a", "motion": "flicker", "radius": 28, "strength": 1, "at": [lx, ly, 0.]});
    made("mine lantern", pieces)
        .first(&[Paint::Weathered, Paint::Iron, Paint::Wood])
        .with("light", light)
}

/// A crate `s` on a side with its middle's foot at `[x, y, z]`, turned `yaw`: a body of boards in a
/// frame of dark boards round its top, its foot and its upright corners.
pub fn crate_of(s: f64, [x, y, z]: [f64; 3], yaw: f64, body: Paint) -> Vec<Piece> {
    let band = s * 0.12;
    let mut pieces = vec![
        cuboid([s, s, s], [x, y + s / 2., z], body)
            .turned([yaw, 0., 0.])
            .wearing(Material::Boards, s / 2.),
        cuboid(
            [s + 0.08, band, s + 0.08],
            [x, y + band / 2. + 0.02, z],
            Paint::DarkWood,
        )
        .turned([yaw, 0., 0.]),
        cuboid(
            [s + 0.08, band, s + 0.08],
            [x, y + s - band / 2. - 0.02, z],
            Paint::DarkWood,
        )
        .turned([yaw, 0., 0.]),
    ];
    let h = s / 2. - band / 2. + 0.06;
    for c in [[h, h], [h, -h], [-h, h], [-h, -h]] {
        let [dx, dz] = yawed(c, yaw);
        pieces.push(
            cuboid(
                [band, s - 2. * band, band],
                [x + dx, y + s / 2., z + dz],
                Paint::DarkWood,
            )
            .turned([yaw, 0., 0.]),
        );
    }
    pieces
}

/// Three crates of stores, two side by side and one set crooked on top, one newer than the rest.
fn crate_stack() -> Made {
    let mut pieces = crate_of(2., [-1.1, 0., 0.], 0., Paint::Wood);
    pieces.extend(crate_of(2., [1.1, 0., 0.2], 15., Paint::Weathered));
    pieces.extend(crate_of(1.8, [0., 2., 0.1], -10., Paint::LightWood));
    made("crate stack", pieces).first(&[Paint::Wood, Paint::DarkWood, Paint::LightWood])
}

/// Spoil tipped out of a mine: a heap of earth, waste rock tumbled on and round it.
fn spoil_heap() -> Made {
    let r = &mut Steady::named("mines/spoil heap");
    let mut pieces = vec![
        sphere([7., 2.6, 6.], [0., 0.45, 0.], Paint::Soil),
        sphere([4.2, 2.3, 4.], [0.9, 1.6, 0.4], Paint::Soil),
    ];
    for [s, x, y, z] in [
        [1.3, -2.3, 0.45, 1.7],
        [1.1, 2.5, 0.4, -1.6],
        [0.9, 0.5, 2.75, 0.2],
        [0.8, -1.4, 1.5, -1.1],
        [1., 2.6, 0.9, 1.1],
        [0.7, -0.4, 1.0, 2.6],
        [0.6, 1.7, 2.0, -0.6],
        [0.9, -3.0, 0.3, -0.6],
    ] {
        let paint = if s < 0.75 { Paint::LightStone } else { Paint::Rock };
        let lump = dodecahedron([s, s * 0.7, s * 0.85], [x, y, z], paint).turned([
            r.next(0., 360.),
            r.next(-15., 15.),
            r.next(-15., 15.),
        ]);
        pieces.push(if s > 1. {
            lump.wearing(Material::Rock, 3.)
        } else {
            lump
        });
    }
    made("spoil heap", pieces)
}

/// A prop under a roof: a round post on a sole block, a cap board across its head, a wedge driven
/// in between.
fn timber_prop() -> Made {
    made(
        "timber prop",
        vec![
            timber(0.9, 7.85, [0., 0.], 1.5, Paint::Weathered),
            cuboid([3., 0.5, 1.], [0.08, 8.35, 0.], Paint::Wood).wearing(Material::Grain, 1.5),
            wedge([0.9, 0.3, 0.95], [0.25, 7.95, 0.], Paint::PaleWood),
            cuboid([1.4, 0.4, 1.2], [0., 0.2, 0.], Paint::PaleWood),
        ],
    )
    .first(&[Paint::Weathered, Paint::Wood, Paint::PaleWood])
}
