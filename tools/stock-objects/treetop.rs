//! What forest elves build up in their great trees: decks ringing a trunk, half-decks on brackets
//! against one, little round huts on their own decks, a canopy walk between, rope ladders, and
//! lanterns hanging from the boughs.
//!
//! Everything is their dark violet timber, pale rope, a teal shingle roof that sweeps up at its
//! eaves, and cool blue lantern light, with crescent finials. A deck's top is at y = 0, so it's
//! placed at the height it stands at, and what holds it up reaches down from there. A ring deck's
//! trunk stands at its middle; a half-deck's back is on its trunk at x = 0 and it reaches along +x.
//! A hanging lantern hangs down from its origin, every piece at or below it.

use crate::kit::*;
use serde_json::json;
use std::f64::consts::{PI, TAU};
use wanderdelve_render::objects::tubes::Tube;

const NAME: &str = "treetop";

/// Their timber, dark violet, and its trim, darker.
const TIMBER: Paint = Paint::Fixed("#4a3d52");
const TRIM: Paint = Paint::Fixed("#2e2636");
/// A board a shade lighter than the timber.
const TONE: Paint = Paint::Fixed("#5a4a62");
/// Their rope, pale.
const CORD: Paint = Paint::Fixed("#c8c0a8");
/// Their roofs' shingle.
const SHINGLE: Paint = Paint::Fixed("#3f8a84");
const SHINGLE_DARK: Paint = Paint::Fixed("#347670");
/// Their pale stone, inlaid.
const INLAY: Paint = Paint::Fixed("#b8c8b0");
/// Their cushions' cloth.
const TEAL_CLOTH: Paint = Paint::Fixed("#5fa8a0");
const VIOLET_CLOTH: Paint = Paint::Fixed("#8a6a9a");
/// Their lanterns' glass, and the light it gives.
const LAMP: Paint = Paint::Shining("#9fd6ff", 85);
const LIGHT: &str = "#9fd6ff";
/// A lantern's hood, pale wood.
const HOOD: Paint = Paint::PaleWood;
/// A rope ladder's rungs apart.
const RUNG_FT: f64 = 1.2;

pub fn build() -> Vec<Made> {
    let mut all = vec![];
    all.extend(set(NAME, "ring deck", 3, |s, k| {
        ring_deck(s, [5., 9., 14.][k - 1], [13., 19., 26.][k - 1])
    }));
    all.extend(set(NAME, "half deck", 2, |s, k| half_deck(s, [10., 15.][k - 1])));
    all.extend(set(NAME, "tree hut", 2, |s, k| tree_hut(s, [7., 9.][k - 1])));
    // Each collar fits a deck: ring decks 1 to 3, then structures' 42, 34, 24 and 30 ft decks.
    for m in set(NAME, "deck collar", 7, |_, k| {
        let [trunk, rim] = [
            [5., 13.],
            [9., 19.],
            [14., 26.],
            [12., 42.],
            [8.5, 34.],
            [5.5, 24.],
            [5.5, 30.],
        ][k - 1];
        deck_collar(trunk, rim)
    }) {
        all.push(m.walk_through());
    }
    all.extend(set(NAME, "elven round table", 2, |_, k| {
        round_table([4.6, 6.4][k - 1], 2.85)
    }));
    all.push(made("elven low table", round_table(3.6, 1.3)));
    all.push(made("elven chair", chair()).see_through());
    all.push(made("elven bench", bench(7.)).see_through());
    for m in set(NAME, "elven cushion", 2, |_, k| {
        cushion([TEAL_CLOTH, VIOLET_CLOTH][k - 1])
    }) {
        all.push(m.walk_through().see_through());
    }
    all.push(lantern_post());
    all.push(made("elven bed", bed()));
    all.push(made("elven counter", counter(8.)));
    all.push(canopy_walk());
    all.push(rope_ladder());
    all.push(bough_lantern());
    all.push(jetty());
    all.push(jetty_head());
    for m in &mut all {
        let tags: &[&'static str] = match m.name.as_str() {
            n if n.starts_with("ring deck") || n.starts_with("half deck") => &["elven", "treehouse", "deck"],
            n if n.starts_with("deck collar") => &["elven", "treehouse", "deck"],
            n if n.starts_with("elven jetty") => &["elven", "treehouse", "harbour", "dock", "jetty", "light"],
            n if n.starts_with("tree hut") => &["elven", "treehouse", "hut"],
            n if n.starts_with("elven") && !n.ends_with("ladder") => &["elven", "treehouse", "furniture"],
            "lantern post" => &["elven", "treehouse", "lantern", "light"],
            "canopy walk" => &["elven", "treehouse", "bridge"],
            "elven rope ladder" => &["elven", "treehouse", "ladder"],
            _ => &["elven", "treehouse", "lantern"],
        };
        *m = std::mem::replace(m, made("", vec![])).tagged(tags);
    }
    all
}

/// `[x, z]` turned `yaw` degrees about y.
fn yawed([x, z]: [f64; 2], yaw: f64) -> [f64; 2] {
    let (s, c) = yaw.to_radians().sin_cos();
    [x * c + z * s, -x * s + z * c]
}

/// A closed ring of points round y's axis at height `y`, radius `r`, its tube `t` thick, over
/// `from` to `to` of a turn.
fn arc(y: f64, r: f64, t: f64, [from, to]: [f64; 2]) -> Tube {
    let n = (((to - from) * 24.).ceil() as usize).max(2);
    tube(
        (0..=n)
            .map(|i| {
                let a = (from + (to - from) * i as f64 / n as f64) * TAU;
                [a.cos() * r, y, a.sin() * r, t]
            })
            .collect(),
    )
}

/// Boards laid round a ring from `inner` to `outer` ft from the middle, over `from` to `to` of a
/// turn, their tops at y = 0: each a curved length of the ring, edge to edge with the next, in
/// three tones of the timber by turns.
fn boards(_: &mut Steady, inner: f64, outer: f64, [from, to]: [f64; 2], count: usize) -> Vec<Piece> {
    const THICK: f64 = 0.45;
    let mid = (inner + outer) / 2.;
    // A plank section lies flat round a level tube: half its thickness its radius, as wide as the
    // ring for its aspect.
    let section = Section::plank((outer - inner) / THICK);
    let board = |i: usize| {
        let (a0, a1) = (
            from + (to - from) * i as f64 / count as f64,
            from + (to - from) * (i + 1) as f64 / count as f64,
        );
        tube(
            (0..=3)
                .map(|k| {
                    let a = (a0 + (a1 - a0) * k as f64 / 3.) * TAU;
                    [a.cos() * mid, -THICK / 2., a.sin() * mid, THICK / 2.]
                })
                .collect(),
        )
    };
    [TIMBER, TONE, TRIM]
        .into_iter()
        .enumerate()
        .map(|(tone, paint)| {
            let these: Vec<Tube> = (tone..count).step_by(3).map(board).collect();
            tubes(&these, paint, section).wearing(Material::Grain, 1.5)
        })
        .collect()
}

/// A crescent finial standing on a post top at `[x, y, z]`: two horns curving up and out.
fn crescent([x, y, z]: [f64; 3], size: f64, yaw: f64) -> Vec<Tube> {
    [-1., 1.]
        .into_iter()
        .map(|side| {
            tube(
                (0..=6)
                    .map(|i| {
                        let f = i as f64 / 6.;
                        let a = f * PI * 0.55;
                        let [dx, dz] = yawed([side * a.sin() * size * 0.6, 0.], yaw);
                        [
                            x + dx,
                            y + (1. - a.cos()) * size + f * size * 0.4,
                            z + dz,
                            0.12 * (1. - f * 0.7),
                        ]
                    })
                    .collect(),
            )
        })
        .collect()
}

/// A lantern hung from `[x, y, z]` on a cord `drop` ft long: its hood, its glass, its foot.
fn lantern([x, y, z]: [f64; 3], drop: f64) -> Vec<Piece> {
    let low = y - drop;
    vec![
        tubes(
            &[tube(vec![[x, y, z, 0.05], [x, low, z, 0.05]])],
            CORD,
            Section::POLE,
        ),
        cone([0.9, 0.5, 0.9], [x, low - 0.25, z], HOOD),
        sphere([0.6, 0.8, 0.6], [x, low - 0.85, z], LAMP),
        cone([0.5, 0.35, 0.5], [x, low - 1.35, z], TRIM).turned([0., 0., 180.]),
    ]
}

/// A rail round a deck's edge `r` ft out, over `span` of a turn, its posts every `every` ft with
/// crescents on some, its top `high` up.
fn rail(r: f64, span: [f64; 2], high: f64, every: f64) -> Vec<Piece> {
    let posts_n = (((span[1] - span[0]) * TAU * r / every).round() as usize).max(2);
    let mut posts = vec![];
    let mut horns = vec![];
    for i in 0..=posts_n {
        let a = (span[0] + (span[1] - span[0]) * i as f64 / posts_n as f64) * TAU;
        let (x, z) = (a.cos() * r, a.sin() * r);
        posts.push(tube(vec![[x, 0., z, 0.16], [x, high + 0.3, z, 0.14]]));
        if i % 2 == 0 {
            horns.extend(crescent([x, high + 0.3, z], 0.8, -a.to_degrees() + 90.));
        }
    }
    vec![
        tubes(&posts, TRIM, Section::POLE),
        tubes(
            &[arc(high, r, 0.12, span), arc(high * 0.5, r, 0.06, span)],
            CORD,
            Section::POLE,
        ),
        tubes(&horns, TRIM, Section::POLE),
    ]
}

/// Curved struts from under a deck's edge `out` ft from the trunk back down to it, `n` of them over
/// `span` of a turn, the trunk `inner` ft round.
fn struts(inner: f64, out: f64, span: [f64; 2], n: usize) -> Piece {
    let all: Vec<Tube> = (0..n)
        .map(|i| {
            let a = (span[0] + (span[1] - span[0]) * (i as f64 + 0.5) / n as f64) * TAU;
            tube(
                (0..=6)
                    .map(|k| {
                        let f = k as f64 / 6.;
                        let r = inner + (out - inner) * (1. - (1. - f).powi(2));
                        let y = -0.45 - (1. - f) * (out - inner) * 0.7;
                        [a.cos() * r, y, a.sin() * r, 0.35 - f * 0.1]
                    })
                    .collect(),
            )
        })
        .collect();
    tubes(&all, TIMBER, Section::POLE)
}

/// A deck ringing a trunk `inner` ft round, out to `outer`: boards on curved struts, a rail with
/// an opening on its +z side where a ladder comes up, and two lanterns under it.
fn ring_deck(s: &mut Steady, inner: f64, outer: f64) -> Vec<Piece> {
    let full = [0., 1.];
    let mut pieces = boards(s, inner, outer, full, 18);
    pieces.push(tubes(&[arc(-0.3, outer, 0.3, full)], TRIM, Section::POLE));
    pieces.push(struts(inner, outer - 1., full, 8));
    // The gap in the rail faces +z, a quarter turn round from +x.
    pieces.extend(rail(outer - 0.5, [0.29, 1.21], 3.4, 4.));
    for a in [0.6f64, 1.1] {
        let (x, z) = ((a * TAU).cos() * (outer - 2.), (a * TAU).sin() * (outer - 2.));
        pieces.extend(lantern([x, -0.5, z], 1.0));
    }
    pieces
}

/// A half-deck on brackets against a trunk: its back at x = 0, out `out` ft along +x, its rail
/// round its front, a lantern hung under it.
fn half_deck(s: &mut Steady, out: f64) -> Vec<Piece> {
    // The half turn facing +x: from a quarter back round through +x.
    let span = [-0.25, 0.25];
    let mut pieces = boards(s, 1.0, out, span, 10);
    pieces.push(tubes(&[arc(-0.3, out, 0.3, span)], TRIM, Section::POLE));
    pieces.push(struts(0.6, out - 1., span, 4));
    pieces.extend(rail(out - 0.5, span, 3.4, 4.));
    pieces.extend(lantern([out * 0.6, -0.5, 0.], 1.0));
    pieces
}

/// A little round hut `wide` ft across on a deck of its own: dark boarded walls, a round door on
/// +z and a glowing window either side, a teal roof sweeping up at its eaves with a crescent on
/// top, struts down to the trunk it stands round, and a lantern by its door.
fn tree_hut(s: &mut Steady, wide: f64) -> Vec<Piece> {
    let r = wide / 2.;
    let deck = r + 4.;
    let wall = 8.;
    let mut pieces = boards(s, 0.5, deck, [0., 1.], 12);
    pieces.push(tubes(&[arc(-0.3, deck, 0.3, [0., 1.])], TRIM, Section::POLE));
    pieces.push(struts(1.5, deck - 1., [0., 1.], 6));
    // The walls, a drum of boards, and a darker band round their foot and head.
    pieces.push(post(wide, wall, [0., wall / 2., 0.], TIMBER).wearing(Material::Grain, 2.));
    pieces.push(post(wide + 0.4, 0.6, [0., 0.3, 0.], TRIM));
    pieces.push(post(wide + 0.4, 0.5, [0., wall - 0.25, 0.], TRIM));
    // A round-headed door on +z, and a window each side.
    pieces.push(cuboid([2.8, 5.0, 0.3], [0., 2.5, r + 0.05], TRIM));
    pieces.push(post(2.8, 0.3, [0., 5.0, r + 0.05], TRIM).turned([0., 90., 0.]));
    for side in [-1., 1.] {
        let a = side * 55f64.to_radians();
        let (x, z) = (a.sin() * (r + 0.05), a.cos() * (r + 0.05));
        pieces.push(cuboid([1.1, 2.4, 0.25], [x, 5.0, z], LAMP).turned([side * 55., 0., 0.]));
    }
    // The roof: a low cone over the eaves sweeping up, a steep one over it, and a crescent on top.
    let eave = r + 2.4;
    pieces.push(cone([eave * 2., 1.6, eave * 2.], [0., wall + 0.6, 0.], SHINGLE).tapered(0.55));
    pieces.push(cone(
        [wide * 0.95, wide * 0.9, wide * 0.95],
        [0., wall + 1.3 + wide * 0.45, 0.],
        SHINGLE,
    ));
    let up: Vec<Tube> = (0..8)
        .map(|i| {
            let a = i as f64 / 8. * TAU + PI / 8.;
            let (c, sn) = (a.cos(), a.sin());
            tube(vec![
                [c * (eave - 1.2), wall + 0.3, sn * (eave - 1.2), 0.25],
                [c * (eave + 0.2), wall + 0.15, sn * (eave + 0.2), 0.2],
                [c * (eave + 0.7), wall + 0.9, sn * (eave + 0.7), 0.1],
            ])
        })
        .collect();
    pieces.push(tubes(&up, SHINGLE, Section::POLE));
    let top = wall + 1.3 + wide * 0.9;
    pieces.push(tubes(
        &[
            vec![tube(vec![[0., top - 0.4, 0., 0.15], [0., top + 0.4, 0., 0.12]])],
            crescent([0., top + 0.4, 0.], 1.4, 0.),
        ]
        .concat(),
        TRIM,
        Section::POLE,
    ));
    pieces.extend(lantern([2.4, 7.0, r + 1.0], 0.8));
    pieces
}

/// A length of canopy walk between two trees, running east: the jungle's rope bridge in elven
/// timber and pale rope.
fn canopy_walk() -> Made {
    crate::jungle::rope_bridge()
        .named("canopy walk")
        .recoloured(&[
            (Paint::Weathered, TIMBER),
            (Paint::Rope, CORD),
            (Paint::Wood, TRIM),
            (Paint::DarkWood, TRIM),
            (Paint::PaleWood, TRIM),
        ])
        .repeating([crate::jungle::BRIDGE_FT, 0., 0.])
        .see_through()
}

/// A rope ladder a rung a segment: two pale ropes and a dark rung, its front +z.
fn rope_ladder() -> Made {
    made(
        "elven rope ladder",
        vec![
            tubes(
                &[
                    tube(vec![[-0.9, 0., 0., 0.07], [-0.9, RUNG_FT, 0., 0.07]]),
                    tube(vec![[0.9, 0., 0., 0.07], [0.9, RUNG_FT, 0., 0.07]]),
                ],
                CORD,
                Section::POLE,
            )
            .each(),
            cuboid([1.9, 0.18, 0.35], [0., RUNG_FT / 2., 0.], TIMBER).each(),
        ],
    )
    .repeating([0., RUNG_FT, 0.])
    .ladder([0., 0., 1.5], [0., 0., -2.])
    .walk_through()
}

/// How high a deck collar's eave is over its deck, feet: headroom under its hangers' tops.
const EAVE_FT: f64 = 11.;
/// How steeply a deck collar's roof falls from the trunk to its eave, degrees.
const COLLAR_PITCH: f64 = 22.;

/// A roof ringing a trunk `trunk` ft round over a deck, out past its rim `rim` ft out: shingles
/// falling from a collar on the trunk to an eave that sweeps up at its edge, ropes hanging
/// straight down from the eave to the deck's rim, and stays from a second collar higher up out
/// over the roof to the eave, so the roof and the deck hang from the trunk and nothing crosses the
/// deck. Its origin is the deck's top at the trunk's middle, so it's placed on the deck.
fn deck_collar(trunk: f64, rim: f64) -> Vec<Piece> {
    let round = trunk + 0.5;
    let eave = rim + 1.5;
    let top = EAVE_FT + (eave - round) * COLLAR_PITCH.to_radians().tan();
    let high = top + 6.;
    let full = [0., 1.];
    let n = ((eave * TAU / 7.).round() as usize).clamp(12, 40);
    let at = |i: usize, half: bool| (i as f64 + if half { 0.5 } else { 0. }) / n as f64 * TAU;
    // Shingle boards from the collar down to the eave, wider at the eave, overlapping a little,
    // in two tones by turns; each turns up at its end.
    let board = |i: usize| {
        let a = at(i, false);
        let (c, sn) = (a.cos(), a.sin());
        let wide = |r: f64| r * TAU / n as f64 * 1.15;
        let aspect = 6.;
        let point = |r: f64, y: f64| [c * r, y, sn * r, wide(r) / aspect / 2.];
        tube(vec![
            point(round, top),
            point((round + eave) / 2., (top + EAVE_FT) / 2.),
            point(eave - 1., EAVE_FT + 0.1),
            point(eave + 0.4, EAVE_FT + 0.6),
        ])
    };
    let shingles = |tone: usize| -> Vec<Tube> { (tone..n).step_by(2).map(board).collect() };
    let rope_r = rim - 0.6;
    let hangers: Vec<Tube> = (0..n)
        .map(|i| {
            let a = at(i, true);
            let (c, sn) = (a.cos(), a.sin());
            tube(vec![
                [c * rope_r, 0.2, sn * rope_r, 0.09],
                [c * rope_r, EAVE_FT - 0.2, sn * rope_r, 0.09],
            ])
        })
        .collect();
    let stays: Vec<Tube> = (0..n)
        .step_by(2)
        .map(|i| {
            let a = at(i, true);
            let (c, sn) = (a.cos(), a.sin());
            let up = 0.9;
            tube(vec![
                [c * round, high - 0.5, sn * round, 0.09],
                [c * rope_r, EAVE_FT + up, sn * rope_r, 0.09],
            ])
        })
        .collect();
    let toggles: Vec<Tube> = (0..n)
        .map(|i| {
            let a = at(i, true);
            let (c, sn) = (a.cos(), a.sin());
            tube(vec![
                [c * rope_r, 0., sn * rope_r, 0.2],
                [c * rope_r, 0.45, sn * rope_r, 0.16],
            ])
        })
        .collect();
    let lashing: Vec<Tube> = [top + 0.9, top + 1.4, high - 1.1, high - 0.6]
        .into_iter()
        .map(|y| arc(y, round + 0.15, 0.07, full))
        .collect();
    vec![
        tubes(&shingles(0), SHINGLE, Section::plank(6.)),
        tubes(&shingles(1), SHINGLE_DARK, Section::plank(6.)),
        tubes(&[arc(EAVE_FT + 0.05, eave - 1., 0.25, full)], TRIM, Section::POLE),
        tubes(
            &[arc(top + 0.4, round, 0.5, full), arc(high, round, 0.45, full)],
            TIMBER,
            Section::POLE,
        ),
        tubes(&lashing, CORD, Section::POLE),
        tubes(&hangers, CORD, Section::POLE),
        tubes(&stays, CORD, Section::POLE),
        tubes(&toggles, TRIM, Section::POLE),
    ]
}

/// A lantern hanging from a bough by a long cord, with its light.
fn bough_lantern() -> Made {
    made("bough lantern", lantern([0., 0., 0.], 3.0))
        .see_through()
        .walk_through()
        .with(
            "light",
            json!({"color": LIGHT, "motion": "pulse", "radius": 28, "strength": 0.9, "at": [0, -3.85, 0]}),
        )
}

/// A leg curving like a tendril from under a top at `[x, z]`, `high` up, down to the floor,
/// swept out `out` ft further from the middle at its foot and curled back up a little there.
fn tendril([x, z]: [f64; 2], high: f64, out: f64, thick: f64) -> Tube {
    let r = x.hypot(z).max(0.01);
    let (c, sn) = (x / r, z / r);
    tube(
        (0..=6)
            .map(|i| {
                let f = i as f64 / 6.;
                let reach = r + out * f.powf(1.6);
                let y = high * (1. - f);
                [c * reach, y.max(0.12), sn * reach, thick * (1. - f * 0.45)]
            })
            .chain(std::iter::once([
                c * (r + out + 0.25),
                0.3,
                sn * (r + out + 0.25),
                thick * 0.45,
            ]))
            .collect(),
    )
}

/// A round table `wide` ft across and `high` tall: a dark top with a pale stone inlay and a
/// darker rim, on three tendril legs.
fn round_table(wide: f64, high: f64) -> Vec<Piece> {
    let r = wide / 2.;
    let legs: Vec<Tube> = (0..3)
        .map(|i| {
            let a = i as f64 / 3. * TAU + PI / 6.;
            tendril(
                [a.cos() * r * 0.45, a.sin() * r * 0.45],
                high - 0.25,
                r * 0.35,
                0.16,
            )
        })
        .collect();
    vec![
        post(wide, 0.25, [0., high - 0.125, 0.], TIMBER).wearing(Material::Grain, 1.5),
        post(wide * 0.6, 0.1, [0., high - 0.03, 0.], INLAY),
        tubes(&[arc(high - 0.18, r, 0.1, [0., 1.])], TRIM, Section::POLE),
        tubes(&legs, TIMBER, Section::POLE),
    ]
}

/// A chair, its back at -z: a cushioned seat on four slender curving legs, and a tall back of two
/// rods sweeping up and out to a crescent.
fn chair() -> Vec<Piece> {
    let seat = 1.55;
    let legs: Vec<Tube> = [[-0.55, -0.55], [0.55, -0.55], [-0.55, 0.55], [0.55, 0.55]]
        .into_iter()
        .map(|at| tendril(at, seat - 0.1, 0.18, 0.09))
        .collect();
    let back: Vec<Tube> = [-1., 1.]
        .into_iter()
        .map(|side| {
            tube(
                (0..=5)
                    .map(|i| {
                        let f = i as f64 / 5.;
                        [side * (0.5 + 0.3 * f * f), seat + f * 2.4, -0.6 - 0.25 * f, 0.08]
                    })
                    .collect(),
            )
        })
        .collect();
    let mut pieces = vec![
        cuboid([1.5, 0.22, 1.5], [0., seat - 0.05, 0.], TIMBER),
        sphere([1.4, 0.3, 1.4], [0., seat + 0.12, 0.], TEAL_CLOTH),
        tubes(&legs, TIMBER, Section::POLE),
        tubes(&back, TRIM, Section::POLE),
        cuboid([1.0, 0.9, 0.12], [0., seat + 1.1, -0.72], TIMBER).turned([0., -6., 0.]),
    ];
    pieces.push(tubes(
        &crescent([0., seat + 2.2, -0.82], 0.6, 0.),
        TRIM,
        Section::POLE,
    ));
    pieces
}

/// A bench `long` ft along x, its back at -z: a cushioned seat on tendril legs, and a low back
/// rail that sweeps up at each end to a crescent.
fn bench(long: f64) -> Vec<Piece> {
    let seat = 1.55;
    let half = long / 2.;
    let legs: Vec<Tube> = [-half + 0.5, 0., half - 0.5]
        .into_iter()
        .flat_map(|x| [[x, -0.5], [x, 0.5]])
        .map(|[x, z]| {
            let t = tendril([0.01, z], seat - 0.1, 0.25, 0.1);
            tube(t.points.iter().map(|p| [p[0] + x, p[1], p[2], p[3]]).collect())
        })
        .collect();
    let rail = tube(
        (0..=8)
            .map(|i| {
                let f = i as f64 / 8. * 2. - 1.;
                [f * (half - 0.2), seat + 1.6 + 0.45 * f.powi(6), -0.65, 0.1]
            })
            .collect(),
    );
    let posts: Vec<Tube> = [-half + 0.3, -half / 3., half / 3., half - 0.3]
        .into_iter()
        .map(|x| tube(vec![[x, seat, -0.6, 0.08], [x, seat + 1.6, -0.65, 0.08]]))
        .collect();
    vec![
        cuboid([long, 0.22, 1.5], [0., seat - 0.05, 0.], TIMBER).wearing(Material::Grain, 1.5),
        cuboid([long - 0.3, 0.25, 1.3], [0., seat + 0.12, 0.], VIOLET_CLOTH),
        tubes(&legs, TIMBER, Section::POLE),
        tubes(&[vec![rail], posts].concat(), TRIM, Section::POLE),
        tubes(
            &[
                crescent([-half + 0.2, seat + 2.05, -0.65], 0.3, 0.),
                crescent([half - 0.2, seat + 2.05, -0.65], 0.3, 0.),
            ]
            .concat(),
            TRIM,
            Section::POLE,
        ),
    ]
}

/// A floor cushion in `cloth`, tufted, a pale tassel at each corner.
fn cushion(cloth: Paint) -> Vec<Piece> {
    let mut pieces = vec![
        sphere([2.2, 0.55, 2.2], [0., 0.27, 0.], cloth),
        post(0.3, 0.1, [0., 0.52, 0.], INLAY),
    ];
    for [x, z] in [[0.8, 0.8], [-0.8, 0.8], [0.8, -0.8], [-0.8, -0.8]] {
        pieces.push(sphere([0.22, 0.22, 0.22], [x, 0.2, z], INLAY));
    }
    pieces
}

/// A slender post with a crescent hook at its head, a lantern hanging from it, and its light.
fn lantern_post() -> Made {
    let high = 9.;
    let hook = tube(
        (0..=6)
            .map(|i| {
                let a = i as f64 / 6. * PI * 0.8;
                [(1. - a.cos()) * 0.9, high + a.sin() * 0.9, 0., 0.09]
            })
            .collect(),
    );
    let mut pieces = vec![
        tubes(
            &[tube(vec![[0., 0., 0., 0.28], [0., high, 0., 0.16]])],
            TIMBER,
            Section::POLE,
        ),
        post(1.2, 0.3, [0., 0.15, 0.], TRIM),
        tubes(&[hook], TRIM, Section::POLE),
    ];
    let x = (1. - (PI * 0.8).cos()) * 0.9;
    let tip = high + (PI * 0.8).sin() * 0.9;
    pieces.extend(lantern([x, tip, 0.], 0.6));
    made("lantern post", pieces).see_through().with(
        "light",
        json!({"color": LIGHT, "motion": "pulse", "radius": 26, "strength": 0.9, "at": [x, tip - 1.45, 0.]}),
    )
}

/// A bed, its head at -z: a low frame on tendril legs, a teal cover over it, a pale pillow, and a
/// headboard of two rods sweeping up to a crescent.
fn bed() -> Vec<Piece> {
    let [w, l] = [3.8, 6.8];
    let legs: Vec<Tube> = [[-1., -1.], [1., -1.], [-1., 1.], [1., 1.]]
        .into_iter()
        .map(|[x, z]| tendril([x * (w / 2. - 0.3), z * (l / 2. - 0.3)], 0.9, 0.15, 0.12))
        .collect();
    let head: Vec<Tube> = [-1., 1.]
        .into_iter()
        .map(|side| {
            tube(
                (0..=5)
                    .map(|i| {
                        let f = i as f64 / 5.;
                        [
                            side * (w / 2. - 0.2 - 0.6 * f * f),
                            1.0 + f * 2.6,
                            -l / 2. + 0.1,
                            0.1,
                        ]
                    })
                    .collect(),
            )
        })
        .collect();
    vec![
        cuboid([w, 0.3, l], [0., 1.0, 0.], TIMBER).wearing(Material::Grain, 1.5),
        cuboid([w - 0.3, 0.5, l - 1.6], [0., 1.4, 0.7], TEAL_CLOTH),
        sphere([w - 0.8, 0.45, 1.3], [0., 1.45, -l / 2. + 1.0], INLAY),
        tubes(&legs, TIMBER, Section::POLE),
        tubes(&head, TRIM, Section::POLE),
        cuboid([w - 0.6, 1.2, 0.15], [0., 2.2, -l / 2. + 0.1], TIMBER),
        tubes(&crescent([0., 3.6, -l / 2. + 0.1], 0.6, 0.), TRIM, Section::POLE),
    ]
}

/// A counter `long` ft along x, its front +z where people are served: a dark boarded front, a pale
/// stone top, and a crescent at each end.
fn counter(long: f64) -> Vec<Piece> {
    let high = 3.3;
    let half = long / 2.;
    vec![
        cuboid([long, high - 0.2, 2.0], [0., (high - 0.2) / 2., 0.], TIMBER).wearing(Material::Grain, 2.),
        cuboid([long + 0.4, 0.2, 2.4], [0., high - 0.1, 0.], INLAY),
        cuboid([long + 0.1, 0.4, 2.1], [0., 0.2, 0.], TRIM),
        tubes(
            &[
                crescent([-half, high, 0.], 0.45, 90.),
                crescent([half, high, 0.], 0.45, 90.),
            ]
            .concat(),
            TRIM,
            Section::POLE,
        ),
    ]
}

/// How long a jetty section is, and how wide its deck, feet.
pub const JETTY_FT: [f64; 2] = [16., 10.];
/// How tall a jetty's light poles stand over its deck, and how far down its piles reach under it.
const POLE_FT: f64 = 10.;
const PILE_FT: f64 = 12.;

/// A string of lights from `[x0, y, z]` to `[x1, y, z]`, sagging `sag` ft in the middle: its cord,
/// and a glowing bulb every 2 ft along it.
fn string_lights(x0: f64, x1: f64, y: f64, z: f64, sag: f64) -> (Tube, Vec<Tube>) {
    let n = 12;
    let at = |f: f64| [x0 + (x1 - x0) * f, y - sag * 4. * f * (1. - f), z];
    let cord = tube(
        (0..=n)
            .map(|i| at(i as f64 / n as f64))
            .map(|[x, y, z]| [x, y, z, 0.04])
            .collect(),
    );
    let bulbs = ((x1 - x0).abs() / 2.).round() as usize;
    let lights = (1..bulbs)
        .map(|i| {
            let [x, y, z] = at(i as f64 / bulbs as f64);
            tube(vec![
                [x, y - 0.1, z, 0.16],
                [x, y - 0.45, z, 0.2],
                [x, y - 0.7, z, 0.08],
            ])
        })
        .collect();
    (cord, lights)
}

/// A light pole on a jetty's edge at `[x, z]`: a slender pole with a crescent finial.
fn light_pole([x, z]: [f64; 2], tubes_out: &mut Vec<Tube>, horns: &mut Vec<Tube>) {
    tubes_out.push(tube(vec![[x, -0.2, z, 0.2], [x, POLE_FT, z, 0.13]]));
    horns.extend(crescent([x, POLE_FT, z], 0.7, 90.));
}

/// An elven jetty, a section a segment along +x: a deck of dark boards on edge beams and four
/// piles reaching down into the water, a light pole at each side of its start, and a string of
/// lights sagging from each to the next section's. Its deck's top is at y = 0. The last section's
/// strings reach a jetty head's poles.
fn jetty() -> Made {
    let [long, wide] = JETTY_FT;
    let side = wide / 2. - 0.4;
    let mut poles = vec![];
    let mut horns = vec![];
    let mut cords = vec![];
    let mut bulbs = vec![];
    for z in [-side, side] {
        light_pole([-long / 2., z], &mut poles, &mut horns);
        let (cord, lights) = string_lights(-long / 2., long / 2., POLE_FT - 0.4, z, 1.6);
        cords.push(cord);
        bulbs.extend(lights);
    }
    let piles: Vec<Tube> = [-long / 4., long / 4.]
        .into_iter()
        .flat_map(|x| [-side, side].map(|z| tube(vec![[x, -0.4, z, 0.5], [x, -PILE_FT, z, 0.45]])))
        .collect();
    let pieces = vec![
        cuboid([long, 0.4, wide], [0., -0.2, 0.], TIMBER).wearing(Material::Planks, 1.),
        cuboid([long, 0.5, 0.5], [0., -0.55, -side], TRIM),
        cuboid([long, 0.5, 0.5], [0., -0.55, side], TRIM),
        tubes(&piles, TRIM, Section::POLE).wearing(Material::Grain, 1.5),
        tubes(&poles, TRIM, Section::POLE),
        tubes(&horns, TRIM, Section::POLE),
        tubes(&cords, CORD, Section::POLE),
        tubes(&bulbs, LAMP, Section::POLE),
    ];
    made("elven jetty", pieces.into_iter().map(Piece::each).collect())
        .first(&[TIMBER, TRIM])
        .repeating([long, 0., 0.])
        .with(
            "light",
            json!({"color": LIGHT, "motion": "pulse", "radius": 22, "strength": 0.6, "at": [0., POLE_FT - 2., 0.]}),
        )
}

/// An elven jetty's head, where it ends at sea: a square deck wider than the jetty, light poles at
/// its near corners for the last section's strings, a tall arch of two poles and a crescent over its
/// far edge with a lantern hanging in it, and mooring posts. Its near edge is at x = 0, so it's
/// placed where the jetty's last section ends; its deck's top is at y = 0.
fn jetty_head() -> Made {
    let [_, wide] = JETTY_FT;
    let size = 16.;
    let side = wide / 2. - 0.4;
    let mut poles = vec![];
    let mut horns = vec![];
    for z in [-side, side] {
        light_pole([0.4, z], &mut poles, &mut horns);
    }
    let far = size - 1.;
    let arch_top = POLE_FT + 4.;
    for z in [-side, side] {
        poles.push(tube(vec![[far, -0.2, z, 0.26], [far, arch_top, z, 0.18]]));
    }
    let beam = tube(
        (0..=8)
            .map(|i| {
                let f = i as f64 / 8.;
                [far, arch_top + (f * PI).sin() * 1.4, -side + 2. * side * f, 0.16]
            })
            .collect(),
    );
    horns.extend(crescent([far, arch_top + 1.4, 0.], 1.1, 90.));
    let piles: Vec<Tube> = [
        [2., -size / 2. + 1.],
        [2., size / 2. - 1.],
        [far, -size / 2. + 1.],
        [far, size / 2. - 1.],
    ]
    .into_iter()
    .map(|[x, z]| tube(vec![[x, -0.4, z, 0.55], [x, -PILE_FT, z, 0.5]]))
    .collect();
    let mut bollards = vec![];
    for z in [-size / 2. + 0.8, size / 2. - 0.8] {
        bollards.push(tube(vec![
            [size / 2., 0., z, 0.45],
            [size / 2., 2.2, z, 0.4],
            [size / 2., 2.5, z, 0.55],
        ]));
    }
    let mut pieces = vec![
        cuboid([size, 0.4, size], [size / 2., -0.2, 0.], TIMBER).wearing(Material::Planks, 1.),
        cuboid([size, 0.5, 0.5], [size / 2., -0.55, -size / 2. + 0.3], TRIM),
        cuboid([size, 0.5, 0.5], [size / 2., -0.55, size / 2. - 0.3], TRIM),
        tubes(&piles, TRIM, Section::POLE).wearing(Material::Grain, 1.5),
        tubes(&poles, TRIM, Section::POLE),
        tubes(&[beam], TRIM, Section::POLE),
        tubes(&horns, TRIM, Section::POLE),
        tubes(&bollards, TRIM, Section::POLE),
    ];
    pieces.extend(lantern([far, arch_top + 1.2, 0.], 1.2));
    made("elven jetty head", pieces).first(&[TIMBER, TRIM]).with(
        "light",
        json!({"color": LIGHT, "motion": "pulse", "radius": 30, "strength": 0.9, "at": [far, arch_top - 1.5, 0.]}),
    )
}
