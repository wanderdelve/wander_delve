//! Things hung on walls: paintings and portraits in moulded frames, tapestries and a banner on
//! rods, a crest, trophies of antlers and heads, crossed arms and a rack of them, charts and maps,
//! chains and manacles, candles and a lamp. Each keeps its old size, and all are walked through
//! and seen past as before.

use crate::arcane::chain;
use crate::kit::*;
use serde_json::json;
use std::f64::consts::{PI, TAU};
use wanderdelve_render::objects::tubes::Tube;

const STEEL: Paint = Paint::Fixed("#8a8c90");
const BRASS: Paint = Paint::Fixed("#b89a48");
const GILT: Paint = Paint::Fixed("#c8a848");
const OLD_GILT: Paint = Paint::Fixed("#9a7a30");
const DARK: Paint = Paint::Fixed("#5c4630");
const MID: Paint = Paint::Fixed("#8a6a44");
const IRON: Paint = Paint::Fixed("#4a4a4e");
const WAX: Paint = Paint::Fixed("#ece4d0");
const PARCHMENT: Paint = Paint::Fixed("#d8c8a0");
const ANTLER: Paint = Paint::Fixed("#d8ccb0");
const BORDER: Paint = Paint::Fixed("#c8a860");
const SKIN: Paint = Paint::Fixed("#d8b898");
const INK: Paint = Paint::Fixed("#3a3028");

pub fn build() -> Vec<Made> {
    let mut all = vec![
        candle_shelf(),
        crossed_axes(),
        crossed_swords(),
        dangling_chain(),
        grand_painting(),
        grand_portrait(),
        hanging_chains(),
        heraldic_crest(),
        tapestry("long tapestry", Weave::Tree),
        tapestry("short tapestry", Weave::Medallion),
        tapestry("wide tapestry", Weave::Three),
        mounted_antlers(),
        mounted_boar_head(),
        mounted_stag_head(),
        narrow_hanging(),
        plaque(),
        sea_chart(),
        shield_and_spears(),
        wall_candle(),
        wall_lamp(),
        wall_manacles(),
        wall_map(),
        wall_weapon_rack(),
    ];
    for (k, (land, hills)) in FRAMED.iter().enumerate() {
        all.push(landscape(
            &format!("framed painting {}", k + 1),
            Scene::FRAMED,
            *land,
            hills,
        ));
    }
    for (k, (land, hills)) in SMALL.iter().enumerate() {
        all.push(landscape(
            &format!("small painting {}", k + 1),
            Scene::SMALL,
            *land,
            hills,
        ));
    }
    for k in 1..=3 {
        all.push(portrait(k));
    }
    all.into_iter().map(|m| m.walk_through().see_through()).collect()
}

/// Every piece swung `deg` degrees about `pivot`, as one thing tipped on the wall.
fn tip(pieces: Vec<Piece>, deg: f64, pivot: [f64; 2]) -> Vec<Piece> {
    pieces.into_iter().map(|p| p.tipped(deg, pivot)).collect()
}

/// A moulded frame `[w, h]` outside, its bars `t` wide and `depth` deep standing at `z`,
/// centred `y` up: four grained bars, a rounded bead along their faces.
fn frame([w, h]: [f64; 2], t: f64, depth: f64, [y, z]: [f64; 2], wood: Paint, bead: Paint) -> Vec<Piece> {
    let front = z + depth / 2.;
    let d = (t * 0.45).max(0.1);
    let sx = w / 2. - t / 2.;
    vec![
        cuboid([w, t, depth], [0., y - h / 2. + t / 2., z], wood).wearing(Material::Grain, 1.),
        cuboid([w, t, depth], [0., y + h / 2. - t / 2., z], wood).wearing(Material::Grain, 1.),
        cuboid([t, h - 2. * t, depth], [-sx, y, z], wood).wearing(Material::Grain, 1.),
        cuboid([t, h - 2. * t, depth], [sx, y, z], wood).wearing(Material::Grain, 1.),
        rod(d, w - t, [0., y - h / 2. + t / 2., front], bead, 0., 0.),
        rod(d, w - t, [0., y + h / 2. - t / 2., front], bead, 0., 0.),
        post(d, h - t, [-sx, y, front], bead),
        post(d, h - t, [sx, y, front], bead),
    ]
}

/// How a landscape is framed and painted: frame outside, bar width and depth, the frame's z,
/// canvas size and z, and its frame, sky, land and hill paints.
struct Scene {
    outer: [f64; 2],
    bar: [f64; 2],
    z: f64,
    canvas: [f64; 2],
    back: f64,
    paints: [Paint; 4],
}

impl Scene {
    const FRAMED: Scene = Scene {
        outer: [4., 3.],
        bar: [0.3, 0.25],
        z: -0.01,
        canvas: [3.4, 2.4],
        back: 0.04,
        paints: [
            DARK,
            Paint::Fixed("#c8b08a"),
            Paint::Fixed("#6a5a3a"),
            Paint::Fixed("#8a7a5a"),
        ],
    };
    const SMALL: Scene = Scene {
        outer: [2.4, 1.8],
        bar: [0.2, 0.2],
        z: -0.03,
        canvas: [2., 1.4],
        back: 0.03,
        paints: [
            MID,
            Paint::Fixed("#9ab8c8"),
            Paint::Fixed("#5a7a3a"),
            Paint::Fixed("#7a8a6a"),
        ],
    };
}

/// A landscape in its frame: a sky with a sun and a cloud, rolling hills, a field across the
/// foot of it with a tree standing in it.
fn landscape(name: &str, s: Scene, [land, ly]: [f64; 2], hills: &[[f64; 4]]) -> Made {
    let [wood, sky, ground, hill] = s.paints;
    let [w, h] = s.canvas;
    let y = 5.5;
    let mut pieces = frame(s.outer, s.bar[0], s.bar[1], [y, s.z], wood, Paint::DarkWood);
    pieces.push(cuboid([w, h, 0.1], [0., y, s.back], sky));
    pieces.push(cuboid([w, land, 0.1], [0., ly, s.back + 0.05], ground));
    for &[hw, hh, x, hy] in hills {
        pieces.push(sphere([hw, hh, 0.1], [x, hy, s.back + 0.03], hill));
    }
    let u = w / 3.4;
    pieces.extend([
        sphere(
            [0.36 * u, 0.36 * u, 0.1],
            [w * 0.32, y + h * 0.28, s.back + 0.02],
            Paint::Fixed("#f0d890"),
        ),
        sphere(
            [0.9 * u, 0.28 * u, 0.1],
            [-w * 0.22, y + h * 0.3, s.back + 0.02],
            Paint::Fixed("#e8e0cc"),
        ),
        cuboid(
            [0.1, 0.4 * u, 0.1],
            [-w * 0.3, ly + land * 0.3, s.back + 0.09],
            Paint::DarkWood,
        ),
        sphere(
            [0.42 * u, 0.5 * u, 0.1],
            [-w * 0.3, ly + land * 0.3 + 0.38 * u, s.back + 0.1],
            Paint::Fixed("#3a5a2a"),
        ),
    ]);
    made(name, pieces).first(&s.paints)
}

const FRAMED: [([f64; 2], &[[f64; 4]]); 3] = [
    (
        [0.86, 4.73],
        &[
            [1.73, 1.05, 0.03, 5.25],
            [1.27, 1.25, 0.74, 5.13],
            [1.26, 1.13, -0.35, 5.27],
        ],
    ),
    (
        [0.81, 4.71],
        &[[1.5, 1.2, -0.35, 5.08], [1.81, 0.78, -0.86, 5.08]],
    ),
    ([1.06, 4.83], &[[1.95, 1.14, 0.55, 5.06], [1.46, 0.9, 0.31, 5.19]]),
];
const SMALL: [([f64; 2], &[[f64; 4]]); 3] = [
    (
        [0.49, 5.05],
        &[[0.76, 0.71, 0.57, 5.38], [1.0, 0.63, -0.64, 5.27]],
    ),
    (
        [0.54, 5.07],
        &[[0.83, 0.48, -0.34, 5.29], [0.81, 0.48, -0.53, 5.31]],
    ),
    (
        [0.54, 5.07],
        &[
            [0.95, 0.62, 0.56, 5.25],
            [0.83, 0.75, 0.43, 5.28],
            [0.64, 0.64, -0.25, 5.36],
        ],
    ),
];

/// A grand landscape in a gilt frame with rosettes on its corners: mountains under a pale sky,
/// green hills before them, a river winding down through the land to the foot.
fn grand_painting() -> Made {
    let paints = [
        GILT,
        Paint::Fixed("#a8b8c8"),
        Paint::Fixed("#4a6a3a"),
        Paint::Fixed("#6a7a8a"),
    ];
    let [wood, sky, ground, hill] = paints;
    let mut pieces = frame([7., 5.], 0.5, 0.4, [5.5, 0.], wood, OLD_GILT);
    for x in [-3.25, 3.25] {
        for y in [3.25, 7.75] {
            pieces.push(sphere([0.6, 0.6, 0.25], [x, y, 0.25], OLD_GILT));
        }
    }
    pieces.extend([
        cuboid([6., 4., 0.1], [0., 5.5, 0.05], sky),
        pyramid([2.4, 1.6, 0.1], [-1.6, 5.4, 0.07], Paint::Fixed("#8a96a6")),
        pyramid([2.0, 1.3, 0.1], [1.9, 5.3, 0.07], Paint::Fixed("#8a96a6")),
        pyramid([0.8, 0.5, 0.1], [-1.6, 5.95, 0.08], Paint::Fixed("#e8eef4")),
        sphere([3.24, 1.7, 0.1], [-0.8, 4.94, 0.08], hill),
        sphere([3.06, 1.6, 0.1], [0.4, 4.94, 0.08], hill),
        cuboid([6., 1.5, 0.1], [0., 4.25, 0.1], ground),
        tubes(
            &[tube(vec![
                [0.3, 4.95, 0.11, 0.08],
                [-0.4, 4.6, 0.12, 0.12],
                [0.5, 4.1, 0.13, 0.16],
                [-0.2, 3.6, 0.14, 0.2],
            ])],
            Paint::Fixed("#7aa0b8"),
            Section::POLE,
        ),
        sphere([0.5, 0.6, 0.1], [2.3, 4.6, 0.14], Paint::Fixed("#2e4a26")),
        sphere([0.4, 0.5, 0.1], [2.7, 4.5, 0.14], Paint::Fixed("#2e4a26")),
    ]);
    made("grand painting", pieces).first(&paints)
}

/// A portrait: a sitter in a dark coat with a white collar against a dark ground, in a
/// grained frame; the second wears a hat and the third has long hair.
fn portrait(k: usize) -> Made {
    let paints = [DARK, Paint::Fixed("#2a2622"), Paint::Fixed("#6a2a2a"), SKIN];
    let [wood, ground, coat, skin] = paints;
    let z = if k == 2 { -0.06 } else { -0.04 };
    let b = z + 0.05;
    let mut pieces = frame([2., 2.59], 0.25, 0.25, [5.5, z], wood, Paint::Fixed("#3a2a1c"));
    pieces.extend([
        cuboid([1.5, 2.1, 0.1], [0., 5.5, b], ground),
        sphere([1.06, 0.94, 0.1], [0., 4.66, b + 0.05], coat),
        cuboid([1.04, 0.25, 0.1], [0., 4.58, b + 0.05], coat),
        sphere([0.5, 0.2, 0.1], [0., 5.12, b + 0.1], Paint::Cloth),
        cuboid([0.18, 0.2, 0.1], [0., 5.25, b + 0.08], skin),
        sphere([0.42, 0.58, 0.1], [0., 5.64, b + 0.1], skin),
        sphere([0.36, 0.12, 0.1], [0., 5.42, b + 0.12], Paint::Fixed("#b08878")),
        sphere([0.1, 0.1, 0.1], [-0.09, 5.7, b + 0.13], INK),
        sphere([0.1, 0.1, 0.1], [0.09, 5.7, b + 0.13], INK),
    ]);
    match k {
        2 => pieces.extend([
            cuboid([0.55, 0.12, 0.1], [0., 5.88, b + 0.13], coat),
            cuboid([0.38, 0.22, 0.1], [0., 6.03, b + 0.13], coat),
        ]),
        3 => pieces.push(sphere(
            [0.62, 0.8, 0.1],
            [0., 5.58, b + 0.06],
            Paint::Fixed("#4a3424"),
        )),
        _ => pieces.push(sphere(
            [0.46, 0.22, 0.1],
            [0., 5.88, b + 0.11],
            Paint::Fixed("#4a3424"),
        )),
    }
    made(&format!("portrait {k}"), pieces).first(&paints)
}

/// A grand portrait in a gilt frame on a ledge: a crowned ruler in a purple robe with an ermine
/// collar and a chain of office, holding a sceptre, a nameplate on the ledge, rosettes on the
/// frame's corners.
fn grand_portrait() -> Made {
    let paints = [GILT, Paint::Fixed("#2a2a3a"), Paint::Fixed("#4a2a6a"), SKIN];
    let [wood, ground, robe, skin] = paints;
    let mut pieces = frame([4., 6.4], 0.45, 0.4, [5.8, -0.15], wood, OLD_GILT);
    let mut collar = vec![];
    for i in 0..=8 {
        let a = PI * (1.1 + 0.8 * i as f64 / 8.);
        collar.push([a.cos() * 0.62, 6.55 + a.sin() * 0.55, 0.0, 0.06]);
    }
    pieces.extend([
        cuboid([3.6, 0.3, 0.5], [0., 2.45, -0.05], wood),
        cuboid([1.2, 0.25, 0.1], [0., 2.45, 0.22], OLD_GILT),
        cuboid([3.1, 5.5, 0.1], [0., 5.8, -0.1], ground),
        sphere([2., 4.6, 0.1], [0., 4.6, -0.05], robe),
        cuboid([1.8, 2., 0.1], [0., 4.05, -0.05], robe),
        sphere([1.5, 0.45, 0.1], [0., 6.75, 0.], Paint::Cloth),
        tubes(&[tube(collar)], GILT, Section::POLE),
        cuboid([0.25, 0.3, 0.1], [0., 6.92, -0.02], skin),
        sphere([0.7, 0.85, 0.1], [0., 7.3, 0.], skin),
        sphere([0.12, 0.12, 0.1], [-0.14, 7.38, 0.04], INK),
        sphere([0.12, 0.12, 0.1], [0.14, 7.38, 0.04], INK),
        post(0.72, 0.22, [0., 7.75, 0.], GILT),
        cone([0.8, 0.5, 0.8], [0., 7.95, 0.], wood),
        sphere([0.15, 0.15, 0.1], [0., 7.78, 0.36], Paint::Red),
        tubes(
            &[tube(vec![[0.75, 4.6, 0.05, 0.06], [0.95, 6.6, 0.06, 0.06]])],
            GILT,
            Section::POLE,
        ),
        sphere([0.26, 0.26, 0.2], [0.96, 6.7, 0.06], GILT),
        sphere([0.32, 0.25, 0.12], [0.75, 5.1, 0.02], skin),
    ]);
    for x in [-1.77, 1.77] {
        for y in [2.83, 8.78] {
            pieces.push(sphere([0.5, 0.5, 0.25], [x, y, 0.08], OLD_GILT));
        }
    }
    made("grand portrait", pieces).first(&paints)
}

/// An axe standing upright, its haft's foot at `foot` high, its blade on the `side` (-1 or 1):
/// a grained haft with a leather grip, a bearded blade on a cheek, a short spike behind.
fn axe(foot: f64, side: f64) -> Vec<Piece> {
    let head = foot + 3.05;
    vec![
        post(0.18, 3.4, [0., foot + 1.7, 0.], DARK).wearing(Material::Grain, 0.6),
        post(0.22, 0.7, [0., foot + 0.45, 0.], Paint::Leather),
        cuboid([0.4, 0.6, 0.14], [side * 0.12, head, 0.], STEEL),
        sphere([0.95, 1.05, 0.1], [side * 0.55, head - 0.05, 0.], STEEL),
        sphere([0.5, 0.2, 0.11], [side * 0.82, head - 0.05, 0.], Paint::Worn),
        cone([0.2, 0.35, 0.12], [-side * 0.28, head, 0.], STEEL).turned([0., 0., side * 90.]),
    ]
}

/// Two axes crossed on a round wooden mount, their blades turned out.
fn crossed_axes() -> Made {
    let pivot = [0., 5.69];
    let mut pieces = vec![
        zrod(1.3, 0.15, [0., 5.69, -0.18], Paint::DarkWood),
        sphere([0.3, 0.3, 0.2], [0., 5.69, 0.12], STEEL),
    ];
    pieces.extend(tip(axe(3.99, -1.), 30., pivot));
    pieces.extend(tip(axe(3.99, 1.), -30., pivot));
    made("crossed axes", pieces).first(&[STEEL, DARK])
}

/// A sword standing upright, its pommel at `foot` high: a blade with a fuller and a point, a
/// crossguard with ball ends, a wrapped grip, a round pommel.
fn sword(foot: f64) -> Vec<Piece> {
    let guard = foot + 0.95;
    vec![
        sphere([0.24, 0.24, 0.2], [0., foot, 0.], BRASS),
        post(0.15, 0.75, [0., foot + 0.5, 0.], Paint::Leather),
        cuboid([1.1, 0.16, 0.2], [0., guard, 0.], BRASS),
        sphere([0.2, 0.2, 0.2], [-0.56, guard, 0.], BRASS),
        sphere([0.2, 0.2, 0.2], [0.56, guard, 0.], BRASS),
        cuboid([0.28, 2.6, 0.1], [0., guard + 1.38, 0.], STEEL),
        cuboid([0.1, 2.3, 0.12], [0., guard + 1.25, 0.], Paint::Worn),
        pyramid([0.28, 0.35, 0.1], [0., guard + 2.85, 0.], STEEL),
    ]
}

/// Two swords crossed point up behind a brass boss.
fn crossed_swords() -> Made {
    let pivot = [0., 5.55];
    let mut pieces = vec![sphere([0.35, 0.35, 0.25], [0., 5.55, 0.12], BRASS)];
    pieces.extend(tip(sword(4.1), 35., pivot));
    pieces.extend(tip(sword(4.1), -35., pivot));
    made("crossed swords", pieces).first(&[STEEL, BRASS])
}

/// A bolted wall plate with a ring through it, for a chain to hang from at `[x, y]`.
fn ring_bolt([x, y]: [f64; 2], plate: [f64; 2]) -> (Vec<Piece>, Tube) {
    let ring = tube(
        (0..=10)
            .map(|j| {
                let (s, c) = (j as f64 * TAU / 10.).sin_cos();
                [x, y - 0.12 + c * 0.14, 0.1 + s * 0.14, 0.04]
            })
            .collect(),
    );
    (
        vec![
            cuboid([plate[0], plate[1], 0.15], [x, y, -0.21], IRON).wearing(Material::Grain, 0.4),
            sphere([0.22, 0.22, 0.2], [x, y, -0.08], IRON),
        ],
        ring,
    )
}

/// A shackle hung at `[x, y]`: an open iron loop with a pin across its mouth.
fn shackle([x, y]: [f64; 2]) -> Vec<Tube> {
    vec![
        tube(
            (0..=8)
                .map(|j| {
                    let a = PI * j as f64 / 8.;
                    [x + a.cos() * 0.2, y - 0.1 - a.sin() * 0.3, 0.1, 0.05]
                })
                .collect(),
        ),
        tube(vec![
            [x - 0.26, y - 0.08, 0.1, 0.04],
            [x + 0.26, y - 0.08, 0.1, 0.04],
        ]),
    ]
}

/// A chain hanging from a ring bolt, a shackle at its end.
fn dangling_chain() -> Made {
    let (mut pieces, ring) = ring_bolt([0., 7.9], [0.6, 0.6]);
    let mut links = vec![ring];
    links.extend(chain([0., 7.62, 0.1], 14, 0.38, 0.045));
    links.extend(shackle([0., 7.62 - 14. * 0.304 - 0.1]));
    pieces.push(tubes(&links, IRON, Section::POLE));
    made("dangling chain", pieces).first(&[IRON])
}

/// Two chains hung from ring bolts on an iron bar, hooks at their ends.
fn hanging_chains() -> Made {
    let mut pieces = vec![cuboid([3., 0.6, 0.15], [0., 6.9, -0.21], IRON)];
    let mut links = vec![];
    for x in [-1., 1.] {
        let (bolt, ring) = ring_bolt([x, 6.9], [0.1, 0.1]);
        pieces.push(bolt[1].clone());
        links.push(ring);
        links.extend(chain([x, 6.62, 0.1], 10, 0.38, 0.045));
        let y = 6.62 - 10. * 0.304;
        links.push(tube(vec![
            [x, y, 0.1, 0.05],
            [x, y - 0.35, 0.1, 0.05],
            [x + 0.15, y - 0.5, 0.1, 0.05],
            [x + 0.28, y - 0.35, 0.1, 0.04],
        ]));
    }
    for x in [-1.4, 1.4] {
        pieces.push(sphere([0.14, 0.14, 0.12], [x, 6.9, -0.1], Paint::Worn));
    }
    pieces.push(tubes(&links, IRON, Section::POLE));
    made("hanging chains", pieces).first(&[IRON])
}

/// A heraldic crest: a shield on a wooden board cut to its shape, its blue field crossed by a
/// gold band with a gold roundel below, a gilt rim round its edge, studs at the board's corners.
fn heraldic_crest() -> Made {
    let rim: Vec<[f64; 4]> = [
        [-1.2, 7.1],
        [1.2, 7.1],
        [1.2, 5.6],
        [0.75, 4.85],
        [0., 4.2],
        [-0.75, 4.85],
        [-1.2, 5.6],
        [-1.2, 7.1],
    ]
    .map(|[x, y]| [x, y, 0.08, 0.06])
    .to_vec();
    let field = Paint::Fixed("#2a3a6a");
    let mut pieces = vec![
        cuboid([2.8, 1.8, 0.12], [0., 6.4, -0.1], DARK).wearing(Material::Grain, 0.8),
        pyramid([2.8, 1.6, 0.12], [0., 4.7, -0.1], DARK).turned([0., 0., 180.]),
        cuboid([2.4, 1.5, 0.12], [0., 6.35, 0.01], field),
        pyramid([2.4, 1.4, 0.12], [0., 4.9, 0.01], field).turned([0., 0., 180.]),
        cuboid([2.4, 0.4, 0.1], [0., 6.4, 0.08], GILT),
        sphere([0.8, 0.9, 0.1], [0., 5.35, 0.1], GILT),
        sphere([0.4, 0.45, 0.1], [0., 5.35, 0.14], Paint::Red),
        tubes(&[tube(rim)], GILT, Section::POLE),
    ];
    for x in [-1.25, 1.25] {
        pieces.push(sphere([0.16, 0.16, 0.12], [x, 7.15, -0.02], BRASS));
    }
    made("heraldic crest", pieces).first(&[field, GILT, DARK])
}

/// What a tapestry shows.
#[derive(Clone, Copy)]
enum Weave {
    /// A tree on a hill.
    Tree,
    /// One medallion.
    Medallion,
    /// Three medallions over a ground line.
    Three,
}

/// A tapestry hung by cloth loops from a rod with knobbed ends: a field inside a border,
/// lozenges woven along the border, its picture, a fringe along its foot.
fn tapestry(name: &str, weave: Weave) -> Made {
    let (cloth, [w, h], y, top) = match weave {
        Weave::Tree => (Paint::Fixed("#2a3a6a"), [5., 10.], 6., 11.1),
        Weave::Medallion => (Paint::Fixed("#7a2a2a"), [4., 5.], 5.5, 8.1),
        Weave::Three => (Paint::Fixed("#5a3a2a"), [11., 6.], 7., 10.1),
    };
    let wood = if matches!(weave, Weave::Medallion) {
        MID
    } else {
        DARK
    };
    let rod_long = w + 0.8;
    let mut pieces = vec![
        rod(0.25, rod_long, [0., top, 0.], wood, 0., 0.),
        sphere([0.42, 0.42, 0.42], [-rod_long / 2., top, 0.], wood),
        sphere([0.42, 0.42, 0.42], [rod_long / 2., top, 0.], wood),
        cuboid([w, h, 0.1], [0., y, -0.1], cloth).wearing(Material::Burlap, 1.5),
        cuboid([w - 0.8, h - 0.8, 0.1], [0., y, -0.05], BORDER),
        cuboid([w - 1.2, h - 1.2, 0.1], [0., y, 0.], cloth).wearing(Material::Burlap, 1.5),
    ];
    let mut loops = vec![];
    let n = (w / 1.2).round() as usize;
    for i in 0..n {
        let x = -w / 2. + 0.4 + i as f64 * (w - 0.8) / (n - 1) as f64;
        loops.push(tube(
            (0..=8)
                .map(|j| {
                    let a = PI * j as f64 / 8. - PI / 2.;
                    [x, top + a.sin() * 0.25, a.cos() * 0.22 - 0.1, 0.06]
                })
                .collect(),
        ));
    }
    pieces.push(tubes(&loops, cloth, Section::POLE));
    let fringe: Vec<_> = (0..(w / 0.25) as usize)
        .map(|i| {
            let x = -w / 2. + 0.12 + i as f64 * 0.25;
            tube(vec![
                [x, y - h / 2. + 0.05, -0.1, 0.05],
                [x + 0.02, y - h / 2. - 0.35, -0.06, 0.04],
            ])
        })
        .collect();
    pieces.push(tubes(&fringe, BORDER, Section::POLE));
    let edge = [-(w - 1.0) / 2., (w - 1.0) / 2.];
    for k in 0..3 {
        let f = (k as f64 + 0.5) / 3.;
        for x in edge {
            pieces.push(
                cuboid(
                    [0.22, 0.22, 0.1],
                    [x, y - h / 2. + 0.6 + f * (h - 1.2), 0.01],
                    cloth,
                )
                .turned([0., 0., 45.]),
            );
        }
    }
    match weave {
        Weave::Tree => pieces.extend([
            sphere([2., 2.4, 0.1], [0., 7.4, 0.05], BORDER),
            sphere([1.2, 1.4, 0.1], [0., 7.6, 0.08], Paint::Fixed("#4a6a3a")),
            cuboid([0.4, 3.4, 0.1], [0., 4.3, 0.05], BORDER),
            sphere([3., 0.9, 0.1], [0., 2.6, 0.05], Paint::Fixed("#4a6a3a")),
            tubes(
                &[
                    tube(vec![[0., 5.6, 0.07, 0.1], [-0.7, 6.4, 0.07, 0.07]]),
                    tube(vec![[0., 5.9, 0.07, 0.1], [0.7, 6.7, 0.07, 0.07]]),
                ],
                BORDER,
                Section::POLE,
            ),
        ]),
        Weave::Medallion => pieces.extend([
            sphere([1.4, 1.6, 0.1], [0., 5.5, 0.05], BORDER),
            sphere([0.8, 0.95, 0.1], [0., 5.5, 0.08], cloth),
            cuboid([0.35, 0.35, 0.1], [0., 5.5, 0.11], BORDER).turned([0., 0., 45.]),
        ]),
        Weave::Three => {
            for x in [-3.5, 0., 3.5] {
                pieces.push(sphere([2.4, 2.6, 0.1], [x, 7., 0.05], BORDER));
                pieces.push(sphere([1.5, 1.7, 0.1], [x, 7., 0.08], cloth));
            }
            pieces.push(cuboid([9.6, 0.3, 0.1], [0., 5.35, 0.05], BORDER));
        }
    }
    made(name, pieces).first(&[cloth, BORDER, wood])
}

/// A banner hung from a rod: a green cloth inside a gold border, pointed at its foot, a gold
/// lozenge on it, tasselled cords from the rod's ends.
fn narrow_hanging() -> Made {
    let cloth = Paint::Fixed("#3a5a3a");
    made(
        "narrow hanging",
        vec![
            rod(0.2, 2.6, [0., 9.1, 0.05], MID, 0., 0.),
            sphere([0.3, 0.3, 0.3], [-1.35, 9.1, 0.05], MID),
            sphere([0.3, 0.3, 0.3], [1.35, 9.1, 0.05], MID),
            cuboid([2., 5.5, 0.1], [0., 6.35, 0.], cloth).wearing(Material::Burlap, 1.2),
            cuboid([1.4, 4.9, 0.1], [0., 6.35, 0.05], BORDER),
            cuboid([1.1, 4.6, 0.1], [0., 6.35, 0.1], cloth).wearing(Material::Burlap, 1.2),
            pyramid([2., 1., 0.1], [0., 3.1, 0.], cloth).turned([0., 0., 180.]),
            cuboid([0.7, 0.7, 0.1], [0., 6.6, 0.14], BORDER).turned([0., 0., 45.]),
            cuboid([0.35, 0.35, 0.1], [0., 6.6, 0.18], Paint::Red).turned([0., 0., 45.]),
            tubes(
                &[
                    tube(vec![[-1.35, 9.0, 0., 0.04], [-1.3, 6.5, 0.14, 0.04]]),
                    tube(vec![[1.35, 9.0, 0., 0.04], [1.3, 6.5, 0.14, 0.04]]),
                ],
                BORDER,
                Section::POLE,
            ),
            cone([0.25, 0.6, 0.25], [-1.3, 6.25, 0.1], BORDER),
            cone([0.25, 0.6, 0.25], [1.3, 6.25, 0.1], BORDER),
        ],
    )
    .first(&[cloth, BORDER, MID])
}

/// A trophy board: a shield of grained wood with a darker bevelled edge, `[w, h]` at `y`, `z` deep.
fn trophy_board([w, h]: [f64; 2], y: f64, z: f64) -> Vec<Piece> {
    vec![
        cuboid([w, h * 0.65, 0.2], [0., y + h * 0.175, z], MID).wearing(Material::Grain, 0.6),
        pyramid([w, h * 0.45, 0.2], [0., y - h * 0.375, z], MID).turned([0., 0., 180.]),
        cuboid(
            [w * 0.8, h * 0.5, 0.1],
            [0., y + h * 0.15, z + 0.12],
            Paint::DarkWood,
        ),
    ]
}

/// One antler rising from `[x, y]` on the `side` (-1 or 1) to `top`: a beam curving out and up,
/// a brow tine forward, two tines up from it.
fn antler(side: f64, [y, z]: [f64; 2], top: f64) -> Vec<Tube> {
    let s = side;
    let rise = top - y;
    vec![
        tube(vec![
            [s * 0.2, y, z, 0.1],
            [s * 0.6, y + rise * 0.25, z, 0.09],
            [s * 0.95, y + rise * 0.55, z - 0.05, 0.07],
            [s * 1.1, top - 0.05, z, 0.05],
        ]),
        tube(vec![
            [s * 0.35, y + rise * 0.1, z, 0.06],
            [s * 0.4, y + rise * 0.25, z + 0.45, 0.04],
        ]),
        tube(vec![
            [s * 0.65, y + rise * 0.28, z, 0.06],
            [s * 0.45, y + rise * 0.6, z + 0.05, 0.04],
        ]),
        tube(vec![
            [s * 0.95, y + rise * 0.55, z - 0.05, 0.05],
            [s * 0.72, y + rise * 0.85, z, 0.035],
        ]),
    ]
}

/// Antlers on a trophy board, still on the skull's bony cap.
fn mounted_antlers() -> Made {
    let mut pieces = trophy_board([1.2, 1.8], 5.95, -0.3);
    let mut horns = antler(-1., [6.1, 0.1], 8.12);
    horns.extend(antler(1., [6.1, 0.1], 8.12));
    pieces.extend([
        sphere([0.7, 0.55, 0.5], [0., 6.0, 0.05], Paint::Bone),
        cone([0.5, 0.6, 0.4], [0., 5.65, 0.1], Paint::Bone).turned([0., 0., 180.]),
        tubes(&horns, ANTLER, Section::POLE),
    ]);
    made("mounted antlers", pieces).first(&[MID, ANTLER])
}

/// A boar's head on a trophy board: a bristled head and snout with a pink nose, curling tusks,
/// pricked ears, dark eyes.
fn mounted_boar_head() -> Made {
    let hide = Paint::Fixed("#5a4638");
    let tusk = Paint::Fixed("#e8e0c8");
    let mut pieces = trophy_board([1.8, 2.0], 5.3, -0.9);
    let bristles: Vec<_> = (0..6)
        .map(|i| {
            let z = -0.55 + i as f64 * 0.17;
            tube(vec![
                [0., 5.85 - 0.06 * i as f64, z, 0.07],
                [0., 6.05 - 0.07 * i as f64, z - 0.05, 0.03],
            ])
        })
        .collect();
    pieces.extend([
        sphere([1.5, 1.3, 1.2], [0., 5.3, -0.2], hide),
        sphere([0.8, 0.7, 1.], [0., 5.1, 0.5], hide),
        zrod(0.55, 0.12, [0., 5.08, 1.0], Paint::Fixed("#c88a80")),
        sphere([0.12, 0.12, 0.1], [-0.12, 5.08, 1.06], INK),
        sphere([0.12, 0.12, 0.1], [0.12, 5.08, 1.06], INK),
        sphere([0.15, 0.15, 0.12], [-0.42, 5.55, 0.25], INK),
        sphere([0.15, 0.15, 0.12], [0.42, 5.55, 0.25], INK),
        cone([0.3, 0.5, 0.3], [-0.45, 6.05, -0.2], hide).turned([0., 0., 15.]),
        cone([0.3, 0.5, 0.3], [0.45, 6.05, -0.2], hide).turned([0., 0., -15.]),
        tubes(&bristles, Paint::Fixed("#3a2e24"), Section::POLE),
        tubes(
            &[-1., 1.].map(|s: f64| {
                tube(vec![
                    [s * 0.28, 4.92, 0.72, 0.06],
                    [s * 0.4, 5.1, 0.92, 0.05],
                    [s * 0.38, 5.35, 0.96, 0.03],
                ])
            }),
            tusk,
            Section::POLE,
        ),
    ]);
    made("mounted boar head", pieces).first(&[MID, hide, tusk])
}

/// A stag's head on a trophy board: neck, head and muzzle with a dark nose and eyes, ears out to
/// the sides, a full spread of antlers.
fn mounted_stag_head() -> Made {
    let hide = Paint::Fixed("#8a6a4a");
    let mut pieces = trophy_board([1.6, 2.2], 5.4, -0.93);
    let mut horns = antler(-1., [6.05, -0.33], 7.94);
    horns.extend(antler(1., [6.05, -0.33], 7.94));
    pieces.extend([
        sphere([1.3, 1.6, 0.8], [0., 5.1, -0.6], hide),
        sphere([1.2, 1.4, 1.2], [0., 5.4, -0.23], hide),
        sphere([0.7, 0.8, 1.1], [0., 5.2, 0.47], hide),
        sphere([0.6, 0.35, 0.6], [0., 4.95, 0.55], Paint::Fixed("#d8c8b0")),
        sphere([0.3, 0.22, 0.2], [0., 5.3, 1.0], INK),
        sphere([0.14, 0.14, 0.12], [-0.38, 5.65, 0.2], INK),
        sphere([0.14, 0.14, 0.12], [0.38, 5.65, 0.2], INK),
        sphere([0.25, 0.5, 0.15], [-0.55, 6.05, -0.15], hide).turned([0., 0., 40.]),
        sphere([0.25, 0.5, 0.15], [0.55, 6.05, -0.15], hide).turned([0., 0., -40.]),
        tubes(&horns, ANTLER, Section::POLE),
    ]);
    made("mounted stag head", pieces).first(&[MID, hide, ANTLER])
}

/// A plaque: a round-ended board with a brass plate on it, lines engraved on the plate, brass
/// pins at its corners.
fn plaque() -> Made {
    let mut pieces = vec![
        cuboid([1.6, 1.2, 0.15], [0., 5.6, -0.04], DARK).wearing(Material::Grain, 0.6),
        zrod(1.2, 0.15, [-0.8, 5.6, -0.04], DARK),
        zrod(1.2, 0.15, [0.8, 5.6, -0.04], DARK),
        cuboid([1.6, 0.8, 0.1], [0., 5.6, 0.06], BRASS),
    ];
    for (y, w) in [(5.8, 1.1), (5.58, 0.9), (5.38, 0.6)] {
        pieces.push(cuboid([w, 0.1, 0.1], [0., y, 0.1], Paint::Fixed("#6a5420")));
    }
    for x in [-0.7, 0.7] {
        for y in [5.28, 5.92] {
            pieces.push(sphere([0.1, 0.1, 0.1], [x, y, 0.12], Paint::Gold));
        }
    }
    made("plaque", pieces).first(&[DARK, BRASS])
}

/// A ring `r` round standing flat against the wall at `[x, y]`, `z` out.
fn wall_ring([x, y, z]: [f64; 3], r: f64, t: f64) -> Tube {
    tube(
        (0..=16)
            .map(|i| {
                let (s, c) = (i as f64 * TAU / 16.).sin_cos();
                [x + c * r, y + s * r, z, t]
            })
            .collect(),
    )
}

/// A sea chart: a parchment sheet curling at top and foot, a blue sea with two islands, a
/// compass rose with its north point, a little ship under sail.
fn sea_chart() -> Made {
    let sea = Paint::Fixed("#5a7a9a");
    let land = Paint::Fixed("#a89060");
    made(
        "sea chart",
        vec![
            cuboid([4.4, 3.1, 0.1], [0., 5.4, -0.12], PARCHMENT),
            rod(0.22, 4.4, [0., 6.88, -0.06], PARCHMENT, 0., 0.),
            rod(0.22, 4.4, [0., 3.92, -0.06], PARCHMENT, 0., 0.),
            cuboid([4., 2.8, 0.1], [0., 5.4, -0.07], sea),
            sphere([1.6, 1., 0.1], [-1.1, 6.1, -0.01], land),
            sphere([1., 1.4, 0.1], [1.2, 4.5, -0.01], land),
            sphere([0.5, 0.4, 0.1], [-0.4, 6.35, 0.], land),
            cuboid([0.8, 0.1, 0.1], [0.4, 5.35, 0.01], PARCHMENT),
            cuboid([0.1, 0.8, 0.1], [0.4, 5.3, 0.01], PARCHMENT),
            cuboid([0.5, 0.1, 0.1], [0.4, 5.33, 0.02], PARCHMENT).turned([0., 0., 45.]),
            cuboid([0.5, 0.1, 0.1], [0.4, 5.33, 0.02], PARCHMENT).turned([0., 0., -45.]),
            cone([0.3, 0.3, 0.3], [0.4, 5.85, 0.01], Paint::Red),
            tubes(
                &[wall_ring([0.4, 5.33, 0.02], 0.32, 0.05)],
                PARCHMENT,
                Section::POLE,
            ),
            sphere([0.6, 0.2, 0.1], [-1.3, 4.6, 0.], Paint::DarkWood),
            pyramid([0.35, 0.45, 0.1], [-1.3, 4.9, 0.], Paint::Cloth),
        ],
    )
    .first(&[PARCHMENT, sea, land])
}

/// A wall map: a parchment sheet on wooden rollers, lands with a range of mountains, a lake and
/// a winding river, a road between red-marked towns, pins at its corners.
fn wall_map() -> Made {
    let land = Paint::Fixed("#a89060");
    let water = Paint::Fixed("#7a8a9a");
    let mut pieces = vec![
        cuboid([4.4, 3.0, 0.1], [0., 5.4, -0.04], PARCHMENT),
        rod(0.24, 4.7, [0., 6.88, 0.], DARK, 0., 0.),
        rod(0.24, 4.7, [0., 3.92, 0.], DARK, 0., 0.),
        sphere([1.6, 1.2, 0.1], [-0.8, 5.6, 0.01], land),
        sphere([1.4, 1.6, 0.1], [0.9, 5., 0.01], land),
        sphere([0.9, 0.6, 0.1], [-0.6, 4.4, 0.04], water),
        tubes(
            &[tube(vec![
                [-0.6, 4.55, 0.06, 0.05],
                [-0.2, 5.0, 0.06, 0.05],
                [-0.5, 5.6, 0.07, 0.05],
                [-0.1, 6.2, 0.07, 0.05],
            ])],
            water,
            Section::POLE,
        ),
        tubes(
            &[tube(vec![
                [-1.3, 5.8, 0.07, 0.05],
                [0.1, 5.3, 0.06, 0.05],
                [1.2, 4.6, 0.07, 0.05],
            ])],
            Paint::Fixed("#7a5a3a"),
            Section::POLE,
        ),
    ];
    for x in [-1.1, -0.8, -0.5] {
        pieces.push(pyramid([0.3, 0.3, 0.1], [x, 6.0, 0.05], Paint::Fixed("#7a6a48")));
    }
    for [x, y] in [[-1.3, 5.8], [1.2, 4.6]] {
        pieces.push(cuboid([0.14, 0.14, 0.1], [x, y, 0.09], Paint::Red));
    }
    for [x, y] in [[-2.05, 6.7], [2.05, 6.7], [-2.05, 4.1], [2.05, 4.1]] {
        pieces.push(sphere([0.15, 0.15, 0.15], [x, y, 0.05], Paint::Red));
    }
    made("wall map", pieces).first(&[PARCHMENT, land, water])
}

/// A spear standing upright, its foot at `foot`: a shaft with a binding below a socketed
/// leaf-shaped head.
fn spear(foot: f64, long: f64) -> Vec<Piece> {
    let head = foot + long;
    vec![
        post(0.16, long, [0., foot + long / 2., 0.], MID).wearing(Material::Grain, 0.6),
        post(0.2, 0.3, [0., head - 0.2, 0.], Paint::Leather),
        post(0.18, 0.25, [0., head + 0.05, 0.], STEEL),
        sphere([0.32, 0.9, 0.1], [0., head + 0.6, 0.], STEEL),
        sphere([0.1, 0.7, 0.12], [0., head + 0.6, 0.], Paint::Worn),
    ]
}

/// A round shield over crossed spears: planked and painted with a band, a steel rim and boss.
fn shield_and_spears() -> Made {
    let paint = Paint::Fixed("#7a2a2a");
    let pivot = [0., 5.68];
    let mut pieces = vec![];
    pieces.extend(tip(spear(3.18, 5.), 35., pivot).into_iter().map(|p| Piece {
        at: [p.at[0], p.at[1], p.at[2] - 0.2],
        ..p
    }));
    pieces.extend(tip(spear(3.18, 5.), -35., pivot).into_iter().map(|p| Piece {
        at: [p.at[0], p.at[1], p.at[2] - 0.2],
        ..p
    }));
    pieces.extend([
        zrod(2.4, 0.2, [0., 5.4, 0.06], paint).wearing(Material::Planks, 0.4),
        cuboid([2.1, 0.4, 0.1], [0., 5.4, 0.18], Paint::Cloth),
        tubes(&[wall_ring([0., 5.4, 0.17], 1.18, 0.07)], STEEL, Section::POLE),
        sphere([0.6, 0.6, 0.35], [0., 5.4, 0.2], STEEL),
    ]);
    made("shield and spears", pieces).first(&[STEEL, MID, paint])
}

/// A candle shelf: a board on scrolled iron brackets, three candles of different heights in
/// brass dishes, wax run down their sides.
fn candle_shelf() -> Made {
    let brackets: Vec<_> = [-1.2, 1.2]
        .into_iter()
        .map(|x: f64| {
            tube(
                (0..=8)
                    .map(|i| {
                        let a = PI * 0.5 * i as f64 / 8.;
                        [x, 5.0 - a.sin() * 0.5, -0.35 + (1. - a.cos()) * 0.6, 0.04]
                    })
                    .collect(),
            )
        })
        .collect();
    let mut pieces = vec![
        cuboid([2.8, 0.15, 0.7], [0., 5.08, 0.], MID).wearing(Material::Grain, 0.8),
        tubes(&brackets, IRON, Section::POLE),
    ];
    for (x, h) in [(-0.9, 0.5), (0., 0.7), (0.9, 0.4)] {
        pieces.extend([
            post(0.36, 0.1, [x, 5.2, 0.05], BRASS),
            post(0.2, h, [x, 5.15 + h / 2., 0.05], WAX),
            sphere([0.1, 0.18, 0.1], [x + 0.08, 5.15 + h * 0.7, 0.13], WAX),
        ]);
    }
    pieces.push(flame(
        [1.98, 0.7, 0.27],
        [0., 5.8, 0.1],
        "#ffc23a",
        4,
        0.03,
        1.6,
        &CANDLE_SHELF,
    ));
    made("candle shelf", pieces).first(&[MID, WAX]).with(
        "light",
        json!({"color": "#ffad5c", "motion": "flicker", "radius": 16, "strength": 0.45, "at": [-0.9, 5.8, 0.05], "also": [[0, 6, 0.05], [0.9, 5.7, 0.05]]}),
    )
}

/// A wall candle: a backplate with a scrolled iron arm out to a drip pan, a candle with wax run
/// down it.
fn wall_candle() -> Made {
    made(
        "wall candle",
        vec![
            cuboid([0.3, 0.7, 0.12], [0., 5.15, -0.42], IRON),
            sphere([0.3, 0.3, 0.12], [0., 5.5, -0.42], IRON),
            tubes(
                &[
                    tube(vec![
                        [0., 5.0, -0.36, 0.05],
                        [0., 5.05, -0.05, 0.05],
                        [0., 5.32, 0.28, 0.05],
                    ]),
                    tube(vec![
                        [0., 5.05, -0.05, 0.04],
                        [0., 4.85, 0.05, 0.035],
                        [0., 4.9, 0.18, 0.03],
                    ]),
                ],
                IRON,
                Section::POLE,
            ),
            post(0.42, 0.1, [0., 5.37, 0.28], IRON),
            post(0.2, 0.6, [0., 5.72, 0.28], WAX),
            sphere([0.1, 0.2, 0.1], [0.08, 5.6, 0.35], WAX),
            flame(
                [0.18, 0.3, 0.18],
                [0., 6.1, 0.3],
                "#ffc23a",
                4,
                0.03,
                1.6,
                &WALL_CANDLE,
            ),
        ],
    )
    .first(&[IRON, WAX])
    .with(
        "light",
        json!({"color": "#ffad5c", "motion": "flicker", "radius": 16, "strength": 0.9, "at": [0, 6, 0.28]}),
    )
}

/// A wall lamp: a brass backplate and arm holding an oil lamp in an open brass cage, a smoke
/// bell over it.
fn wall_lamp() -> Made {
    let glass = Paint::Shining("#f0d8a0", 80);
    let cage: Vec<_> = [[0.17, 0.5], [-0.17, 0.5], [-0.17, 0.16], [0.17, 0.16]]
        .map(|[x, z]| {
            tube(vec![
                [x, 5.3, z, 0.04],
                [x * 1.2, 5.65, z + (z - 0.33) * 0.2, 0.04],
                [x, 6.0, z, 0.04],
            ])
        })
        .to_vec();
    made(
        "wall lamp",
        vec![
            cuboid([0.4, 1., 0.12], [0., 5.3, -0.57], BRASS),
            sphere([0.4, 0.3, 0.12], [0., 5.85, -0.57], BRASS),
            tubes(
                &[tube(vec![
                    [0., 5.66, -0.52, 0.06],
                    [0., 5.7, -0.2, 0.06],
                    [0., 5.25, 0.2, 0.05],
                ])],
                BRASS,
                Section::POLE,
            ),
            post(0.6, 0.15, [0., 5.22, 0.33], BRASS),
            sphere([0.36, 0.25, 0.36], [0., 5.38, 0.33], BRASS),
            tubes(&cage, BRASS, Section::POLE),
            cone([0.6, 0.3, 0.6], [0., 6.15, 0.33], glass),
            flame(
                [0.2, 0.45, 0.27],
                [0., 5.6, 0.3],
                "#ffc23a",
                4,
                0.03,
                1.6,
                &WALL_LAMP,
            ),
        ],
    )
    .first(&[BRASS, glass])
    .with(
        "light",
        json!({"color": "#ffb86b", "motion": "steady", "radius": 24, "strength": 1, "at": [0, 5.5, 0.33]}),
    )
}

/// Wall manacles: two ring bolts, a short chain from each to an open iron cuff.
fn wall_manacles() -> Made {
    let mut pieces = vec![];
    let mut links = vec![];
    for x in [-1.6, 1.6] {
        let (bolt, ring) = ring_bolt([x, 5.65], [0.5, 0.5]);
        pieces.extend(bolt);
        links.push(ring);
        links.extend(chain([x, 5.4, 0.1], 3, 0.38, 0.045));
        let y = 5.4 - 3. * 0.304 - 0.12;
        links.push(tube(
            (0..=12)
                .map(|i| {
                    let a = 0.5 + i as f64 * (TAU - 1.0) / 12.;
                    [x + a.sin() * 0.22, y, 0.1 + a.cos() * 0.22, 0.06]
                })
                .collect(),
        ));
    }
    pieces.push(tubes(&links, IRON, Section::POLE));
    made("wall manacles", pieces).first(&[IRON])
}

/// A wall weapon rack: two grained rails on pegs, holding two spears, a sword and an axe.
fn wall_weapon_rack() -> Made {
    let mut pieces = vec![
        cuboid([4.4, 0.3, 0.3], [0., 7.55, -0.1], MID).wearing(Material::Grain, 0.8),
        cuboid([4.4, 0.3, 0.6], [0., 2.75, -0.1], MID).wearing(Material::Grain, 0.8),
    ];
    for x in [-2.0, 2.0] {
        pieces.push(sphere([0.16, 0.16, 0.12], [x, 7.55, 0.07], DARK));
    }
    for x in [-1.5, -0.5] {
        pieces.extend(spear(2.6, 5.05).into_iter().map(|p| Piece {
            at: [p.at[0] + x, p.at[1], p.at[2] + 0.24],
            ..p
        }));
    }
    for p in sword(2.85) {
        pieces.push(Piece {
            at: [p.at[0] + 0.5, p.at[1], p.at[2] + 0.24],
            ..p
        });
    }
    for p in axe(2.95, -1.) {
        pieces.push(Piece {
            at: [p.at[0] + 1.6, p.at[1], p.at[2] + 0.24],
            ..p
        });
    }
    made("wall weapon rack", pieces).first(&[MID, STEEL, DARK])
}
const CANDLE_SHELF: [&str; 9] = [
    "AAf3f-gAAHf3f_f_AJf3gAf_AFf3gBf_ADf3gCf_AA",
    "AAf3f-f_AGf3f_f_AGf3gAf_ADf3gAf_ACf3gBf_AA",
    "AAf3f-gAAFf3f_gAAGf3gAgAADf3gAgAACf3gBgAAA",
    "AAgAgAgAAHgAgBgAAJgAgCgAAFgAgDgAADgAgEgAAA",
    "AAgAgAgAAGgAgBgAAGgAgCgAADgAgCgAACgAgDgAAA",
    "AAgAgAgAAFgAgBgAAGgAgCgAADgAgCgAACgAgDgAAA",
    "AAgJf9gAAHgJf-gAAJgJf_gAAFgJgAgAADgJgBgAAA",
    "AAgJf9f_AGgJf-f_AGgJf_f_ADgJf_f_ACgJgAf_AA",
    "AAgJf9gAAFgJf-gAAGgJf_gAADgJf_gAACgJgAgAAA",
];
const WALL_CANDLE: [&str; 3] = [
    "AAgAf-gAAHgAf_gAAJgAgAgAAFgAgBgAADgAgBgAAA",
    "AAgAf-gAAGgAf_gAAGgAf_gAADgAgAgAACgAgBgAAA",
    "AAgAf-gAAFgAf_gAAGgAf_gAADgAgAgAACgAgAgAAA",
];
const WALL_LAMP: [&str; 6] = [
    "AAgAf-gAAHgAf_gAAIgAgAgAAEgAgAgAADgAgBgAAA",
    "AAgAf-gAAFgAf_gAAGgAf_gAADgAgAgAACgAgAgAAA",
    "AAgAf-gBAFgAf-gBAGgAf_gAADgAf_gAACgAgAgAAA",
    "AAgAf-gAAIgAf_gAAKgAgAgAAFgAgBgAADgAgCgAAA",
    "AAgAf-gBAGgAf_gAAHgAf_gAAEgAgAgAACgAgBgAAA",
    "AAgAf-gBAGgAf_gBAHgAf_gBAEgAgAgAACgAgAgBAA",
];
