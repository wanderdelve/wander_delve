//! Magic, dungeons and treasure: crystals, runestones and circles, portals and rifts, a mage's
//! gear, cells, cages and the jailer's tools, and gold, gems and chests. Each keeps its old size
//! and how it blocks.

use crate::furniture::yawed;
use crate::kit::*;
use crate::remains::bone;
use serde_json::json;
use std::f64::consts::{PI, TAU};
use wanderdelve_render::objects::tubes::Tube;

const NAME: &str = "arcane";
/// The cold blue of ley light.
const FROST: Paint = Paint::Shining("#70c8f0", 70);
/// The violet of arcane light.
const ARCANE: Paint = Paint::Shining("#9060d8", 60);
/// A crystal's pale heart.
const LILAC: Paint = Paint::Shining("#e8d8ff", 70);
/// A rift's bright edge.
const RIFT_EDGE: Paint = Paint::Shining("#c080ff", 85);
/// The dark beyond a rift.
const VOID: Paint = Paint::Fixed("#30145a");
/// Witchfire's green.
const WITCHFIRE: Paint = Paint::Shining("#40e0a0", 85);
const EMERALD: Paint = Paint::Fixed("#3ab880");
const RUBY: Paint = Paint::Fixed("#c83a50");
const SAPPHIRE: Paint = Paint::Fixed("#4a70d8");
/// A grasping ward's sickly green.
const WARD: Paint = Paint::Shining("#7cf09a", 75);
/// A grasping ward's paler knuckles and nails.
const WARD_PALE: Paint = Paint::Shining("#d4ffd8", 80);
/// The dark under a grate or in a pit.
const DARK: Paint = Paint::Fixed("#1e1a16");
/// Old blood, and the rust on a torturer's iron.
const STAIN: Paint = Paint::Fixed("#6a1a1a");

pub fn build() -> Vec<Made> {
    let mut all = vec![
        alembic_rig(),
        astrolabe().see_through(),
        cell_bars().see_through(),
        cell_door().see_through(),
        drain_pipe(),
        dungeon_pillar(),
        elven_lamp().see_through(),
        executioners_block(),
        floating_crystal(),
        floor_cage().see_through(),
        floor_manacles().walk_through().see_through(),
        golden_idol().walk_through().see_through(),
        grasping_ward().see_through(),
        guillotine(),
        hanging_cage().see_through(),
        iron_maiden(),
        iron_strongbox(),
        iron_bound_door(),
        jailers_desk(),
        jewelled_crown().walk_through().see_through(),
        ley_pylon(),
        mages_staff().see_through(),
        money_sack().walk_through().see_through(),
        open_treasure_chest(),
        orb_on_a_stand().see_through(),
        planar_rift().see_through(),
        portal_arch(),
        pressure_plate().walk_through().see_through(),
        rune_circle().walk_through().see_through(),
        sewer_grate().walk_through().see_through(),
        slop_bucket().walk_through().see_through(),
        spellbook_on_a_stand().see_through(),
        spike_pit_cover().see_through(),
        straw_pallet().walk_through().see_through(),
        summoning_circle().walk_through().see_through(),
        torture_rack(),
        treasure_chest(),
        treasure_hoard().see_through(),
        wall_lever().walk_through().see_through(),
        wall_sconce_skull().walk_through().see_through(),
        wall_shackles().walk_through().see_through(),
        wizards_table(),
    ];
    for m in set(NAME, "arcane shards", 4, |_, k| {
        let mut pieces = vec![
            dodecahedron([1.6, 0.5, 1.4], [0., 0.12, 0.], Paint::Rock).wearing(Material::Rock, 1.),
            dodecahedron([0.8, 0.35, 0.7], [0.7, 0.1, -0.6], Paint::Rock).wearing(Material::Rock, 1.),
        ];
        for &[d, long, x, y, z, yaw, lean, pale] in SHARDS[k - 1] {
            let paint = if pale > 0.5 { LILAC } else { ARCANE };
            pieces.push(
                post(d, long, [x, y, z], paint)
                    .turned([yaw, 0., lean])
                    .tapered(0.15),
            );
            pieces.push(
                post(d * 0.5, long * 0.8, [x, y, z], LILAC)
                    .turned([yaw, 0., lean])
                    .tapered(0.1),
            );
        }
        pieces
    }) {
        all.push(m.first(&[ARCANE, LILAC, Paint::Rock]).see_through());
    }
    for m in set(NAME, "floating stones", 4, |r, k| {
        let mut pieces = vec![
            post(3., 0.1, [0., 0.02, 0.], Paint::Stone).wearing(Material::Stone, 1.),
            tubes(&[ring([0., 0.08, 0.], 1.3, 0.05)], FROST, Section::POLE),
        ];
        for &[w, h, d, x, y, z, yaw] in FLOATING[k - 1] {
            pieces.push(
                dodecahedron([w, h, d], [x, y, z], Paint::Rock)
                    .turned([yaw, r.next(-20., 20.), 0.])
                    .wearing(Material::Rock, 1.),
            );
            pieces.push(sphere([w * 0.4, 0.1, d * 0.4], [x, y - h / 2. - 0.25, z], FROST));
        }
        pieces
    }) {
        all.push(m.first(&[Paint::Rock, FROST, Paint::Stone]).see_through());
    }
    for m in set(NAME, "gem piles", 4, |_, k| {
        let mut pieces = vec![sphere([1.4, 0.2, 1.2], [0., 0.02, 0.], Paint::Leather)];
        for &[w, h, d, x, y, z, yaw, which] in GEMS[k - 1] {
            let paint = [EMERALD, RUBY, SAPPHIRE][which as usize];
            pieces.push(pyramid([w, h, d], [x, y, z], paint).turned([yaw, 0., 0.]));
            pieces.push(pyramid([w, h * 0.5, d], [x, y - h * 0.5, z], paint).turned([yaw, 180., 0.]));
        }
        pieces
    }) {
        all.push(
            m.first(&[EMERALD, RUBY, SAPPHIRE, Paint::Leather])
                .walk_through()
                .see_through(),
        );
    }
    for m in set(NAME, "runestones", 5, |r, k| runestone(r, RUNESTONES[k - 1])) {
        all.push(m.first(&[Paint::Stone, FROST, Paint::Moss]));
    }
    for m in set(NAME, "scattered coins", 4, |r, _| {
        let mut pieces = vec![];
        for i in 0..26 {
            let [x, z] = [r.next(-1.75, 1.75), r.next(-1.75, 1.75)];
            let paint = if i % 3 == 0 { Paint::Bronze } else { Paint::Gold };
            pieces.push(post(r.next(0.27, 0.4), 0.1, [x, 0.05, z], paint).turned([
                0.,
                r.next(-8., 8.),
                r.next(-8., 8.),
            ]));
        }
        let [x, z] = [r.next(-1., 1.), r.next(-1., 1.)];
        pieces.push(post(0.36, 0.1, [x, 0.06, z], Paint::Gold));
        pieces.push(post(0.36, 0.1, [x + 0.03, 0.15, z], Paint::Gold));
        pieces
    }) {
        all.push(
            m.first(&[Paint::Gold, Paint::Bronze])
                .walk_through()
                .see_through(),
        );
    }
    for m in set(NAME, "treasure heap", 5, |r, k| treasure_heap(r, HEAPS[k - 1], k)) {
        all.push(m.first(&[Paint::Gold, Paint::Bronze, RUBY]).see_through());
    }
    all
}

/// A ward of ghostly green arms across a doorway 8 ft wide and 10 ft high, its jambs at x = -4
/// and 4. They reach from both jambs, too long and jointed twice, cross each other and grip the
/// far jamb with six-fingered hands. One splits at its elbow into two forearms, and a small hand
/// sprouts from another's wrist.
fn grasping_ward() -> Made {
    let mut arms = Vec::new();
    let mut pale = Vec::new();
    // [side the arm reaches from, its shoulder's height, its hand's height, how far it bows out]
    let reaches: [[f64; 4]; 6] = [
        [-1., 1.6, 7.6, 0.5],
        [-1., 4.8, 2.4, -0.4],
        [-1., 8.4, 4.6, 0.3],
        [1., 1.2, 5.4, -0.5],
        [1., 5.6, 8.8, 0.4],
        [1., 8.0, 1.4, -0.3],
    ];
    for (i, &[side, from_y, to_y, bow]) in reaches.iter().enumerate() {
        let k = i as f64;
        let x0 = 4.0 * side;
        let x1 = -3.7 * side;
        let at = |f: f64, kink: f64| -> [f64; 3] {
            [
                x0 + (x1 - x0) * f,
                from_y + (to_y - from_y) * f + kink,
                (f * PI).sin() * bow,
            ]
        };
        // Two elbows, each bent the wrong way a little.
        let e1 = at(0.36, 0.35 * wob(k));
        let e2 = at(0.68, -0.35 * wob(k + 7.));
        let wrist = at(0.88, 0.);
        let shoulder = at(-0.04, 0.);
        let swell = |a: [f64; 3], b: [f64; 3], r: f64| {
            [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2., (a[2] + b[2]) / 2., r]
        };
        arms.push(tube(vec![
            [shoulder[0], shoulder[1], shoulder[2], 0.3],
            swell(shoulder, e1, 0.36),
            [e1[0], e1[1], e1[2], 0.2],
            swell(e1, e2, 0.27),
            [e2[0], e2[1], e2[2], 0.19],
            swell(e2, wrist, 0.22),
            [wrist[0], wrist[1], wrist[2], 0.13],
        ]));
        pale.push(knob(e1, 0.24));
        pale.push(knob(e2, 0.21));
        hand(
            &mut arms,
            &mut pale,
            wrist,
            [x1, wrist[1], wrist[2]],
            -side,
            1.7,
            k,
        );
        if i == 1 {
            // A second forearm out of the first elbow, gripping lower down.
            let low = [x1, (to_y - 1.6).max(0.6), -bow];
            let mid = [(e1[0] + low[0]) / 2., (e1[1] + low[1]) / 2. - 0.3, -bow * 0.6];
            arms.push(tube(vec![
                [e1[0], e1[1], e1[2], 0.17],
                [mid[0], mid[1], mid[2], 0.14],
                [low[0] + 0.3 * side, low[1], low[2], 0.11],
            ]));
            hand(
                &mut arms,
                &mut pale,
                [low[0] + 0.3 * side, low[1], low[2]],
                low,
                -side,
                1.5,
                k + 30.,
            );
        }
        if i == 4 {
            // A small hand budding from the wrist, clutching at nothing.
            let bud = [wrist[0] + 0.15 * side, wrist[1] + 0.5, wrist[2] + 0.3];
            arms.push(tube(vec![
                [wrist[0], wrist[1], wrist[2], 0.09],
                [bud[0], bud[1], bud[2], 0.07],
            ]));
            hand(
                &mut arms,
                &mut pale,
                bud,
                [bud[0] - 0.5 * side, bud[1] + 0.3, bud[2] + 0.2],
                -side,
                0.8,
                k + 60.,
            );
        }
    }
    let pieces = vec![
        tubes(&arms, WARD, Section::POLE),
        tubes(&pale, WARD_PALE, Section::POLE),
    ];
    made("grasping ward", pieces)
        .first(&[WARD, WARD_PALE])
        .tagged(&["ward", "demon", "doorway"])
}

/// A hand at `wrist` reaching toward `to` along x (`dir` -1 or 1), `size` times a big one: a
/// broad palm and six long fingers curling round the jamb, pale at their tips, and a thumb.
fn hand(
    arms: &mut Vec<Tube>,
    nails: &mut Vec<Tube>,
    wrist: [f64; 3],
    to: [f64; 3],
    dir: f64,
    size: f64,
    k: f64,
) {
    let palm = [
        wrist[0] + dir * 0.35 * size,
        (wrist[1] + to[1]) / 2.,
        (wrist[2] + to[2]) / 2.,
    ];
    arms.push(tube(vec![
        [wrist[0], wrist[1], wrist[2], 0.09 * size],
        [palm[0], palm[1], palm[2], 0.15 * size],
    ]));
    for f in 0..6 {
        let spread = (f as f64 - 2.5) * 0.085 * size;
        let long = (0.75 + 0.15 * wob(k + f as f64)) * size;
        let y = palm[1] + spread;
        arms.push(tube(vec![
            [palm[0], y, palm[2], 0.05 * size],
            [
                palm[0] + dir * long * 0.5,
                y + spread * 0.3,
                palm[2] + 0.05,
                0.042 * size,
            ],
            [
                palm[0] + dir * long * 0.8,
                y + spread * 0.4,
                palm[2] - 0.2 * size,
                0.036 * size,
            ],
            [
                palm[0] + dir * long * 0.75,
                y + spread * 0.4,
                palm[2] - 0.42 * size,
                0.03 * size,
            ],
        ]));
        nails.push(knob(
            [
                palm[0] + dir * long * 0.75,
                y + spread * 0.4,
                palm[2] - 0.42 * size,
            ],
            0.035 * size,
        ));
    }
    arms.push(tube(vec![
        [palm[0], palm[1], palm[2], 0.055 * size],
        [
            palm[0] + dir * 0.3 * size,
            palm[1] - 0.15 * size,
            palm[2] + 0.3 * size,
            0.04 * size,
        ],
    ]));
}

/// A short bump at `at`, `r` round: a knuckle, a knobbled elbow or a nail.
fn knob([x, y, z]: [f64; 3], r: f64) -> Tube {
    tube(vec![
        [x - r * 0.6, y, z, r * 0.6],
        [x, y, z, r],
        [x + r * 0.6, y, z, r * 0.6],
    ])
}

/// A ring lying flat, `r` round and `t` thick.
fn ring([x, y, z]: [f64; 3], r: f64, t: f64) -> Tube {
    tube(
        (0..=24)
            .map(|i| {
                let (s, c) = (i as f64 * TAU / 24.).sin_cos();
                [x + c * r, y, z + s * r, t]
            })
            .collect(),
    )
}

/// A ring standing up, facing along z, `r` round and `t` thick.
fn hoop([x, y, z]: [f64; 3], r: f64, t: f64) -> Tube {
    tube(
        (0..=16)
            .map(|i| {
                let (s, c) = (i as f64 * TAU / 16.).sin_cos();
                [x + c * r, y + s * r, z, t]
            })
            .collect(),
    )
}

/// A chain of `n` links from `from` straight down, each link `long` long.
pub(crate) fn chain([x, y, z]: [f64; 3], n: usize, long: f64, t: f64) -> Vec<Tube> {
    (0..n)
        .map(|i| {
            let cy = y - long / 2. - i as f64 * long * 0.8;
            let r = long / 2.;
            tube(
                (0..=10)
                    .map(|j| {
                        let (s, c) = (j as f64 * TAU / 10.).sin_cos();
                        if i % 2 == 0 {
                            [x + s * r * 0.55, cy + c * r, z, t]
                        } else {
                            [x, cy + c * r, z + s * r * 0.55, t]
                        }
                    })
                    .collect(),
            )
        })
        .collect()
}

/// An alembic rig: a round flask of brew over a spirit lamp on its tripod, its long neck running
/// down to a receiving flask.
fn alembic_rig() -> Made {
    let mut pieces = vec![
        sphere([1.6, 1.6, 1.6], [-1.6, 1.3, 0.], Paint::Glass),
        sphere([1.3, 0.8, 1.3], [-1.6, 1.0, 0.], Paint::Brew),
        post(0.4, 1., [-1.6, 2.5, 0.], Paint::Glass),
        post(0.5, 0.15, [-1.6, 3.0, 0.], Paint::Bronze),
        post(0.14, 3.2, [0., 3., 0.], Paint::Bronze).turned([0., 0., 72.]),
        sphere([1.2, 1.2, 1.2], [1.6, 0.6, 0.], Paint::Glass),
        sphere([0.9, 0.4, 0.9], [1.6, 0.35, 0.], Paint::Brew),
        post(0.3, 0.5, [1.6, 1.3, 0.], Paint::Glass),
        post(0.5, 0.3, [-1.6, 0.15, 0.], Paint::Bronze),
        sphere([0.2, 0.3, 0.2], [-1.6, 0.42, 0.], Paint::Glow),
        tubes(&[ring([-1.6, 0.62, 0.], 0.62, 0.05)], Paint::Iron, Section::POLE),
    ];
    for [x, z] in [[-0.9, 0.], [-1.95, 0.61], [-1.95, -0.61]] {
        pieces.push(post(0.1, 0.62, [x, 0.31, z], Paint::Iron));
    }
    made("alembic rig", pieces).first(&[Paint::Glass, Paint::Brew, Paint::Iron])
}

/// An astrolabe: three brass rings crossed round a small globe, on a wooden foot and stem.
fn astrolabe() -> Made {
    let ring_at = |yaw: f64, tilt: f64| {
        tube(
            (0..=24)
                .map(|i| {
                    let (s, c) = (i as f64 * TAU / 24.).sin_cos();
                    let [x, y, z] = [c * 1.55, s * 1.55, 0.];
                    let (ts, tc) = tilt.to_radians().sin_cos();
                    let [x, y] = [x * tc - y * ts, x * ts + y * tc];
                    let [x, z] = yawed([x, z], yaw);
                    [x, 4. + y, z, 0.06]
                })
                .collect(),
        )
    };
    made(
        "astrolabe",
        vec![
            post(1.8, 0.2, [0., 0.1, 0.], Paint::DarkWood),
            post(0.9, 0.3, [0., 0.35, 0.], Paint::DarkWood).tapered(0.6),
            post(0.3, 2.4, [0., 1.6, 0.], Paint::DarkWood),
            tubes(
                &[ring_at(0., 0.), ring_at(90., 0.), ring_at(0., 90.)],
                Paint::Bronze,
                Section::POLE,
            ),
            tubes(&[ring_at(45., 23.)], Paint::Gold, Section::POLE),
            sphere([0.7, 0.7, 0.7], [0., 4., 0.], SAPPHIRE),
            post(0.12, 3.3, [0., 4., 0.], Paint::Bronze).turned([0., 0., 23.]),
            sphere([0.25, 0.25, 0.25], [0., 5.55, 0.], Paint::Gold),
        ],
    )
    .first(&[Paint::Bronze, Paint::DarkWood, SAPPHIRE])
}

/// A run of cell bars between two rails, riveted where they pass through.
fn cell_bars() -> Made {
    let mut pieces = vec![
        cuboid([8.1, 0.3, 0.25], [0., 0.46, 0.], Paint::Iron),
        cuboid([8.1, 0.3, 0.25], [0., 8.85, 0.], Paint::Iron),
        cuboid([8.1, 0.2, 0.2], [0., 4.6, 0.], Paint::Iron),
    ];
    for k in 0..9 {
        let x = -4. + k as f64;
        pieces.push(post(0.16, 9., [x, 4.5, 0.], Paint::Worn));
        pieces.push(sphere([0.22, 0.22, 0.32], [x, 4.6, 0.], Paint::Iron));
    }
    made("cell bars", pieces).first(&[Paint::Iron, Paint::Worn])
}

/// A cell door: barred between its rails and its middle bar, hung on rings, its lock box with a
/// key in it.
fn cell_door() -> Made {
    let mut pieces = vec![
        cuboid([4.1, 0.25, 0.25], [0., 0.42, 0.], Paint::Iron),
        cuboid([4.1, 0.25, 0.25], [0., 7.85, 0.], Paint::Iron),
        cuboid([4.1, 0.3, 0.22], [0., 4.15, 0.], Paint::Iron),
        cuboid([0.25, 7.6, 0.25], [-2.05, 4., 0.], Paint::Iron),
        cuboid([0.25, 7.6, 0.25], [2.05, 4., 0.], Paint::Iron),
        cuboid([0.6, 0.8, 0.32], [1.6, 4.15, 0.], Paint::Iron),
        cuboid([0.12, 0.3, 0.12], [1.6, 4.15, 0.22], Paint::Bronze),
        tubes(&[hoop([1.6, 3.8, 0.3], 0.18, 0.05)], Paint::Bronze, Section::POLE),
    ];
    for x in [-1., 0., 1.] {
        pieces.push(post(0.16, 7.6, [x, 4., 0.], Paint::Worn));
    }
    for y in [1.4, 6.8] {
        pieces.push(post(0.3, 0.5, [-2.15, y, 0.], Paint::Iron));
    }
    made("cell door", pieces).first(&[Paint::Iron, Paint::Worn])
}

/// A drain pipe jutting from the ground: its rim and a flange of bolts, slime spilling out and
/// down.
fn drain_pipe() -> Made {
    let mut pieces = vec![
        zrod(1.8, 3., [0., 3., 0.], Paint::Rusty).wearing(Material::Stone, 1.),
        zrod(2.1, 0.3, [0., 3., 1.4], Paint::Iron),
        zrod(1.3, 0.32, [0., 3., 1.42], DARK),
        zrod(2.1, 0.3, [0., 3., -1.0], Paint::Iron),
        sphere([1.2, 0.5, 1.2], [0., 2.2, 1.0], Paint::Brew),
        cuboid([0.6, 2., 0.1], [0., 1.2, 1.5], Paint::Brew),
        sphere([1.6, 0.2, 1.2], [0., 0.05, 1.8], Paint::Brew),
        cuboid([2.4, 2., 1.], [0., 1., -0.4], Paint::Stone).wearing(Material::Stone, 1.),
    ];
    for k in 0..6 {
        let (s, c) = (k as f64 * TAU / 6.).sin_cos();
        pieces.push(sphere(
            [0.16, 0.16, 0.14],
            [c * 0.92, 3. + s * 0.92, 1.56],
            Paint::Iron,
        ));
    }
    made("drain pipe", pieces).first(&[Paint::Rusty, Paint::Brew, Paint::Iron])
}

/// A dungeon pillar of dressed blocks, a stepped base and capital, an iron ring set in it.
fn dungeon_pillar() -> Made {
    made(
        "dungeon pillar",
        vec![
            cuboid([4., 13., 4.], [0., 6.5, 0.], Paint::Stone).wearing(Material::Blocks, 1.5),
            cuboid([4.6, 0.8, 4.6], [0., 0.4, 0.], Paint::Stone).wearing(Material::Stone, 1.),
            cuboid([4.3, 0.4, 4.3], [0., 1.0, 0.], Paint::Stone).wearing(Material::Stone, 1.),
            cuboid([4.6, 0.8, 4.6], [0., 12.6, 0.], Paint::Stone).wearing(Material::Stone, 1.),
            cuboid([4.3, 0.4, 4.3], [0., 12.0, 0.], Paint::Stone).wearing(Material::Stone, 1.),
            sphere([0.4, 0.4, 0.3], [0., 5.6, 2.05], Paint::Iron),
            tubes(&[hoop([0., 5.15, 2.15], 0.4, 0.07)], Paint::Iron, Section::POLE),
            sphere([3.6, 0.8, 1.2], [0.6, 0.15, 2.1], Paint::Moss),
        ],
    )
    .first(&[Paint::Stone, Paint::Iron])
}

/// An elven lamp: a slender pale post curving over at the top, a leaf-shaped hood hanging from
/// its arm over a cold blue light.
fn elven_lamp() -> Made {
    let stem: Vec<[f64; 4]> = (0..=10)
        .map(|i| {
            let f = i as f64 / 10.;
            let a = f * PI * 0.5;
            [
                0.1 * f + (1. - a.cos()) * 0.4 * f * f * 4.,
                8. * f,
                0.,
                0.22 - 0.1 * f,
            ]
        })
        .collect();
    let arm = tube(vec![
        [0.2, 7.9, 0., 0.1],
        [0.9, 8.15, 0., 0.09],
        [1.6, 8.05, 0., 0.08],
        [1.7, 7.9, 0., 0.07],
    ]);
    let mut pieces = vec![
        tubes(&[tube(stem), arm], Paint::PaleWood, Section::POLE),
        cone([0.9, 1.2, 0.9], [1.7, 7.4, 0.], Paint::PaleWood)
            .turned([0., 0., 180.])
            .tapered(0.1),
        sphere([0.5, 0.6, 0.5], [1.7, 6.9, 0.], FROST),
        sphere([0.25, 0.25, 0.25], [1.7, 6.5, 0.], LILAC),
        post(0.7, 0.3, [0., 0.15, 0.], Paint::PaleWood).tapered(0.6),
    ];
    for k in 0..3 {
        let a = k as f64 * 120.;
        let [x, z] = yawed([0.3, 0.], a);
        pieces.push(
            sphere([0.5, 0.1, 0.2], [x, 2.6 + k as f64 * 1.6, z], Paint::PaleLeaves).turned([a, 0., 30.]),
        );
    }
    made("elven lamp", pieces).first(&[Paint::PaleWood, FROST]).with(
        "light",
        json!({"color": "#70c8f0", "motion": "pulse", "radius": 30, "strength": 0.9, "at": [1.7, 7.15, 0]}),
    )
}

/// An executioner's block: a hacked stump stained dark on top, an axe left sunk in it.
fn executioners_block() -> Made {
    made(
        "executioner's block",
        vec![
            post(2.2, 2., [0., 1., 0.], Paint::Bark).wearing(Material::Grain, 1.),
            post(2.1, 0.1, [0., 2.01, 0.], Paint::PaleWood),
            cuboid([2.2, 0.35, 0.5], [0., 1.95, -0.3], Paint::DarkWood),
            sphere([1.1, 0.1, 1.], [0.2, 2.06, 0.25], STAIN),
            cuboid([0.6, 0.1, 0.2], [0.8, 1.6, 0.9], STAIN).turned([0., 0., 80.]),
            cuboid([0.1, 1.4, 1.0], [0.3, 2.5, 0.], Paint::Steel).turned([20., 0., 25.]),
            cuboid([0.12, 0.3, 1.0], [0.5, 3.0, 0.], Paint::Iron).turned([20., 0., 25.]),
            post(0.15, 3., [0.8, 3.6, 0.], Paint::Wood).turned([20., 0., 25.]),
            post(0.2, 0.3, [1.4, 4.9, 0.], Paint::Leather).turned([20., 0., 25.]),
        ],
    )
    .first(&[Paint::Bark, STAIN, Paint::Steel])
}

/// A floating crystal: a glowing double-pointed crystal hung over a carved plinth, two splinters
/// circling it.
fn floating_crystal() -> Made {
    made(
        "floating crystal",
        vec![
            cuboid([3., 0.8, 3.], [0., 0.4, 0.], Paint::Stone).wearing(Material::Stone, 1.),
            post(1.4, 1.4, [0., 1.5, 0.], Paint::Stone)
                .tapered(0.6)
                .wearing(Material::Stone, 1.),
            post(1.1, 0.12, [0., 2.25, 0.], FROST),
            tubes(&[ring([0., 0.82, 0.], 1.2, 0.05)], FROST, Section::POLE),
            cone([1.6, 2.6, 1.6], [0., 4.1, 0.], FROST).turned([0., 0., 180.]),
            cone([1.6, 2.6, 1.6], [0., 6.7, 0.], FROST),
            cone([0.8, 2., 0.8], [0., 6.4, 0.], LILAC),
            cone([0.8, 2., 0.8], [0., 4.4, 0.], LILAC).turned([0., 0., 180.]),
            cone([0.3, 0.8, 0.3], [1.4, 5.6, 0.3], FROST).turned([0., 0., -20.]),
            cone([0.3, 0.8, 0.3], [-1.2, 4.6, -0.6], FROST).turned([30., 0., 25.]),
        ],
    )
    .first(&[FROST, Paint::Stone])
}

/// A square iron cage on the floor: bars between rails, corner posts, a top grid and a hasp.
fn floor_cage() -> Made {
    let mut pieces = vec![cuboid([4.4, 0.2, 4.4], [0., 0.1, 0.], Paint::Iron)];
    let mut rails = vec![];
    for y in [5.1, 2.6] {
        rails.push(tube(vec![
            [-2.15, y, -2.15, 0.1],
            [2.15, y, -2.15, 0.1],
            [2.15, y, 2.15, 0.1],
            [-2.15, y, 2.15, 0.1],
            [-2.15, y, -2.15, 0.1],
        ]));
    }
    for x in [-0.75, 0.75] {
        rails.push(tube(vec![[x, 5.1, -2.15, 0.07], [x, 5.1, 2.15, 0.07]]));
        rails.push(tube(vec![[-2.15, 5.1, x, 0.07], [2.15, 5.1, x, 0.07]]));
    }
    pieces.push(tubes(&rails, Paint::Iron, Section::POLE));
    for [x, z] in [[2.1, 2.1], [-2.1, 2.1], [2.1, -2.1], [-2.1, -2.1]] {
        pieces.push(cuboid([0.25, 5.1, 0.25], [x, 2.6, z], Paint::Iron));
    }
    for [x, z] in [
        [2.1, 0.],
        [2.1, 1.05],
        [2.1, -1.05],
        [-2.1, 0.],
        [-2.1, 1.05],
        [-2.1, -1.05],
        [0., 2.1],
        [1.05, 2.1],
        [-1.05, 2.1],
        [0., -2.1],
        [1.05, -2.1],
        [-1.05, -2.1],
    ] {
        pieces.push(post(0.12, 5., [x, 2.6, z], Paint::Worn));
    }
    pieces.push(cuboid([0.4, 0.6, 0.15], [0.5, 2.6, 2.2], Paint::Bronze));
    made("floor cage", pieces).first(&[Paint::Iron, Paint::Worn])
}

/// Floor manacles: a staple plate, a chain of links, a cuff lying open.
fn floor_manacles() -> Made {
    let links: Vec<_> = (0..4)
        .map(|i| {
            let x = 0.55 + i as f64 * 0.38;
            tube(
                (0..=10)
                    .map(|j| {
                        let (s, c) = (j as f64 * TAU / 10.).sin_cos();
                        if i % 2 == 0 {
                            [x + c * 0.22, 0.06, s * 0.12, 0.05]
                        } else {
                            [x + c * 0.22, 0.06 + s * 0.04, 0., 0.05]
                        }
                    })
                    .collect(),
            )
        })
        .collect();
    let mut pieces = vec![
        cuboid([0.8, 0.12, 0.8], [0., 0.06, 0.], Paint::Iron),
        tubes(&[hoop([0.4, 0.1, 0.], 0.1, 0.05)], Paint::Iron, Section::POLE),
        tubes(&links, Paint::Iron, Section::POLE),
        tubes(&[ring([2.1, 0.07, 0.], 0.3, 0.07)], Paint::Rusty, Section::POLE),
    ];
    for [x, z] in [[-0.28, -0.28], [0.28, -0.28], [-0.28, 0.28], [0.28, 0.28]] {
        pieces.push(sphere([0.12, 0.12, 0.12], [x, 0.14, z], Paint::Worn));
    }
    made("floor manacles", pieces).first(&[Paint::Iron, Paint::Rusty])
}

/// A golden idol: a squat seated figure on a plinth, its arms folded, ruby eyes.
fn golden_idol() -> Made {
    made(
        "golden idol",
        vec![
            post(0.9, 0.3, [0., 0.15, 0.], Paint::Gold),
            post(0.95, 0.1, [0., 0.32, 0.], Paint::Bronze),
            sphere([0.85, 0.5, 0.7], [0., 0.55, 0.05], Paint::Gold),
            post(0.6, 1.0, [0., 1.0, 0.], Paint::Gold).tapered(0.7),
            sphere([0.7, 0.7, 0.7], [0., 1.8, 0.], Paint::Gold),
            cone([0.5, 0.25, 0.5], [0., 2.05, 0.], Paint::Gold),
            rod(0.2, 0.7, [0., 1.15, 0.28], Paint::Gold, 0., 0.),
            sphere([0.3, 0.2, 0.2], [-0.4, 1.3, 0.], Paint::Gold),
            sphere([0.3, 0.2, 0.2], [0.4, 1.3, 0.], Paint::Gold),
            sphere([0.12, 0.1, 0.1], [-0.14, 1.85, 0.32], RUBY),
            sphere([0.12, 0.1, 0.1], [0.14, 1.85, 0.32], RUBY),
            sphere([0.35, 0.12, 0.1], [0., 1.65, 0.33], Paint::Bronze),
        ],
    )
    .first(&[Paint::Gold, RUBY])
}

/// A guillotine: grooved posts on a planked platform, its slanted blade held up under the
/// crossbeam by a rope, the lunette below, a basket in front.
fn guillotine() -> Made {
    made(
        "guillotine",
        vec![
            cuboid([5., 0.5, 3.], [0., 0.25, 0.], Paint::Wood).wearing(Material::Planks, 1.),
            cuboid([0.5, 11., 0.5], [-1.2, 6., 0.], Paint::DarkWood).wearing(Material::Grain, 2.),
            cuboid([0.5, 11., 0.5], [1.2, 6., 0.], Paint::DarkWood).wearing(Material::Grain, 2.),
            cuboid([3.2, 0.5, 0.7], [0., 11.75, 0.], Paint::DarkWood),
            cuboid([0.3, 3., 0.3], [-1.2, 1.8, 1.], Paint::DarkWood).turned([0., -30., 0.]),
            cuboid([0.3, 3., 0.3], [1.2, 1.8, 1.], Paint::DarkWood).turned([0., -30., 0.]),
            wedge([1.9, 0.9, 0.1], [0., 8.45, 0.], Paint::Steel),
            cuboid([1.9, 0.8, 0.3], [0., 9.3, 0.], Paint::Iron),
            post(0.1, 2.0, [0., 10.7, 0.], Paint::Rope),
            zrod(0.4, 0.6, [0.8, 11.75, 0.4], Paint::Wood),
            post(0.1, 8.6, [1.5, 6.9, 0.4], Paint::Rope),
            cuboid([2.4, 0.8, 0.5], [0., 3.4, 0.], Paint::Wood),
            zrod(0.8, 0.6, [0., 3.4, 0.], DARK).hole(),
            post(1.4, 0.9, [0., 0.95, 1.1], Paint::Straw)
                .tapered(1.2)
                .wearing(Material::Thatch, 0.5),
        ],
    )
    .first(&[Paint::DarkWood, Paint::Steel, Paint::Wood])
}

/// A hanging cage: a chain from its hook, a domed top, bars round to a floor ring, bones inside.
fn hanging_cage() -> Made {
    let mut pieces = vec![
        tubes(&chain([0., 12., 0.], 5, 0.8, 0.07), Paint::Iron, Section::POLE),
        tubes(&[hoop([0., 9.0, 0.], 0.25, 0.08)], Paint::Iron, Section::POLE),
        cone([2.9, 0.6, 2.9], [0., 8.3, 0.], Paint::Iron),
        post(2.8, 0.15, [0., 4.08, 0.], Paint::Iron),
        tubes(
            &[ring([0., 7.95, 0.], 1.35, 0.08), ring([0., 6., 0.], 1.33, 0.06)],
            Paint::Iron,
            Section::POLE,
        ),
    ];
    for k in 0..10 {
        let (s, c) = (k as f64 * TAU / 10.).sin_cos();
        pieces.push(post(0.1, 4., [c * 1.3, 6., s * 1.3], Paint::Worn));
    }
    pieces.extend(bone(1.2, 0.12, [0.2, 4.25, 0.1], 30.));
    pieces.push(sphere([0.4, 0.4, 0.45], [-0.4, 4.38, -0.3], Paint::Bone));
    made("hanging cage", pieces).first(&[Paint::Iron, Paint::Worn, Paint::Bone])
}

/// An iron maiden: a tapered iron casket with a carved face, hinged bands and a door seam
/// weeping rust.
fn iron_maiden() -> Made {
    let mut pieces = vec![
        post(3.4, 6.4, [0., 3.2, 0.], Paint::Iron).tapered(0.8),
        sphere([2.4, 1.8, 2.4], [0., 6.6, 0.], Paint::Iron),
        sphere([1.1, 1.3, 0.6], [0., 6.5, 1.0], Paint::Worn),
        sphere([0.2, 0.12, 0.1], [-0.25, 6.65, 1.28], DARK),
        sphere([0.2, 0.12, 0.1], [0.25, 6.65, 1.28], DARK),
        sphere([0.36, 0.1, 0.1], [0., 6.1, 1.27], DARK),
        cuboid([0.1, 7., 0.15], [0., 3.7, 1.66], STAIN),
        cuboid([0.12, 2.6, 0.1], [0.15, 1.9, 1.7], STAIN).turned([0., 0., 3.]),
        post(3.5, 0.25, [0., 0.12, 0.], Paint::Worn),
    ];
    for y in [1.6, 3.4, 5.2] {
        pieces.push(post(3.5 - y * 0.1, 0.22, [0., y, 0.], Paint::Worn));
    }
    for y in [2., 4.5] {
        pieces.push(cuboid([0.3, 0.5, 0.3], [-1.55 + y * 0.03, y, 0.6], Paint::Worn));
    }
    made("iron maiden", pieces).first(&[Paint::Iron, STAIN, Paint::Worn])
}

/// An iron strongbox: banded and riveted, a gold lock plate, ring handles at the ends.
fn iron_strongbox() -> Made {
    let mut pieces = vec![
        cuboid([2.4, 1.5, 1.6], [0., 0.75, 0.], Paint::Iron),
        cuboid([2.45, 0.2, 1.65], [0., 1.5, 0.], Paint::Iron),
        cuboid([2.5, 0.15, 1.7], [0., 1.32, 0.], Paint::Worn),
        cuboid([0.2, 1.62, 1.68], [-0.7, 0.8, 0.], Paint::Worn),
        cuboid([0.2, 1.62, 1.68], [0.7, 0.8, 0.], Paint::Worn),
        cuboid([0.4, 0.5, 0.1], [0., 1.15, 0.83], Paint::Gold),
        cuboid([0.1, 0.2, 0.1], [0., 1.1, 0.88], DARK),
    ];
    let handles: Vec<_> = [-1.3, 1.3]
        .into_iter()
        .map(|x: f64| {
            tube(
                (0..=8)
                    .map(|i| {
                        let (s, c) = (i as f64 * PI / 8.).sin_cos();
                        [x + x.signum() * s * 0.2, 1.05, c * 0.3, 0.05]
                    })
                    .collect(),
            )
        })
        .collect();
    pieces.push(tubes(&handles, Paint::Iron, Section::POLE));
    made("iron strongbox", pieces).first(&[Paint::Iron, Paint::Gold, Paint::Worn])
}

/// An iron-bound door: heavy planks under three straps with rivet heads, a lock plate and a
/// ring pull.
fn iron_bound_door() -> Made {
    let mut pieces = vec![
        cuboid([4., 8., 0.4], [0., 4., 0.], Paint::DarkWood).wearing(Material::Boards, 0.8),
        cuboid([0.5, 0.6, 0.12], [1.5, 3.9, 0.24], Paint::Iron),
        cuboid([0.1, 0.24, 0.1], [1.5, 3.95, 0.3], DARK),
        tubes(&[hoop([1.5, 3.3, 0.32], 0.25, 0.06)], Paint::Iron, Section::POLE),
    ];
    for y in [1.55, 4.15, 6.75] {
        pieces.push(cuboid([4.1, 0.3, 0.5], [0., y, 0.], Paint::Iron));
        pieces.push(sphere([0.5, 0.5, 0.5], [-2.0, y, 0.], Paint::Iron));
        for x in [-1.4, -0.4, 0.6] {
            pieces.push(sphere([0.14, 0.14, 0.1], [x, y, 0.26], Paint::Worn));
        }
    }
    made("iron-bound door", pieces).first(&[Paint::DarkWood, Paint::Iron])
}

/// A jailer's desk: a plank top on legs, a ledger, a ring of keys, and a lit lamp.
fn jailers_desk() -> Made {
    let mut pieces =
        vec![cuboid([4.4, 0.25, 2.4], [0., 2.67, 0.], Paint::DarkWood).wearing(Material::Planks, 1.)];
    for [x, z] in [[-1.95, -0.95], [1.95, -0.95], [-1.95, 0.95], [1.95, 0.95]] {
        pieces.push(cuboid([0.3, 2.55, 0.3], [x, 1.27, z], Paint::DarkWood));
    }
    pieces.extend([
        cuboid([3.9, 0.2, 0.2], [0., 0.5, -0.95], Paint::DarkWood),
        tubes(&[ring([-0.8, 2.84, 0.4], 0.3, 0.05)], Paint::Iron, Section::POLE),
        cuboid([0.5, 0.1, 0.12], [-1.2, 2.84, 0.4], Paint::Iron).turned([20., 0., 0.]),
        cuboid([0.5, 0.1, 0.12], [-0.6, 2.84, 0.75], Paint::Iron).turned([-60., 0., 0.]),
        cuboid([0.5, 0.1, 0.12], [-0.4, 2.84, 0.2], Paint::Bronze).turned([40., 0., 0.]),
        cuboid([1.2, 0.2, 0.9], [0.2, 2.9, -0.4], Paint::Leather).turned([-10., 0., 0.]),
        cuboid([1.1, 0.16, 0.8], [0.22, 2.92, -0.4], Paint::Cloth).turned([-10., 0., 0.]),
        post(0.7, 0.12, [1.3, 2.86, 0.], Paint::Iron),
        post(0.5, 0.6, [1.3, 3.2, 0.], Paint::Shining("#ffd27a", 85)),
        cone([0.6, 0.3, 0.6], [1.3, 3.45, 0.], Paint::Iron),
    ]);
    made("jailer's desk", pieces).first(&[Paint::DarkWood, Paint::Iron, Paint::Shining("#ffd27a", 85)])
}

/// A jewelled crown: a gold band rimmed top and bottom, six points each tipped with a ball, a
/// ruby set under each.
fn jewelled_crown() -> Made {
    let mut pieces = vec![
        post(1., 0.3, [0., 0.15, 0.], Paint::Gold),
        tubes(
            &[ring([0., 0.05, 0.], 0.5, 0.05), ring([0., 0.29, 0.], 0.5, 0.05)],
            Paint::Bronze,
            Section::POLE,
        ),
    ];
    for k in 0..6 {
        let a = k as f64 * TAU / 6.;
        let (s, c) = a.sin_cos();
        pieces.push(cone([0.25, 0.35, 0.25], [c * 0.46, 0.47, s * 0.46], Paint::Gold));
        pieces.push(sphere([0.1, 0.1, 0.1], [c * 0.46, 0.65, s * 0.46], Paint::Gold));
        let paint = if k % 2 == 0 { RUBY } else { SAPPHIRE };
        pieces.push(
            sphere([0.12, 0.12, 0.1], [c * 0.51, 0.16, s * 0.51], paint).turned([-a.to_degrees(), 0., 0.]),
        );
    }
    made("jewelled crown", pieces).first(&[Paint::Gold, RUBY])
}

/// A ley pylon: a metal shaft on a stepped pyramid base, fins at its foot, glowing bands up it
/// and a crystal at its crown held in a ring.
fn ley_pylon() -> Made {
    let mut pieces = vec![
        pyramid([4., 2., 4.], [0., 1., 0.], Paint::Slate),
        cuboid([2.6, 0.4, 2.6], [0., 0.2, 0.], Paint::Slate),
        cuboid([1.2, 12., 1.2], [0., 7., 0.], Paint::Slate),
        cone([1.6, 1.2, 1.6], [0., 13.6, 0.], FROST).turned([0., 0., 180.]),
        cone([1.6, 1.8, 1.6], [0., 15.1, 0.], FROST),
        cone([0.6, 1.2, 0.6], [0., 14.8, 0.], LILAC),
        tubes(&[ring([0., 14.2, 0.], 1.0, 0.08)], Paint::Steel, Section::POLE),
    ];
    for y in [3.2, 6.2, 9.2] {
        pieces.push(cuboid([2., 0.4, 2.], [0., y, 0.], Paint::Steel));
        pieces.push(cuboid([1.3, 1.2, 1.3], [0., y + 1.0, 0.], FROST));
    }
    for k in 0..4 {
        let [x, z] = yawed([0.9, 0.], k as f64 * 90.);
        pieces.push(wedge([1.2, 2.4, 0.15], [x, 2.6, z], Paint::Steel).turned([k as f64 * 90., 0., 0.]));
        pieces.push(cuboid([0.12, 0.12, 1.3], [0., 13.2, 0.], Paint::Steel).turned([
            k as f64 * 90. + 45.,
            0.,
            0.,
        ]));
    }
    made("ley pylon", pieces).first(&[Paint::Slate, FROST, Paint::Steel])
}

/// A mage's staff standing on end: a gnarled shaft wound with a strap, claws holding a glowing
/// orb at its head.
fn mages_staff() -> Made {
    let shaft: Vec<[f64; 4]> = (0..=10)
        .map(|i| {
            let f = i as f64 / 10.;
            [
                0.18 * f + (f * 11.).sin() * 0.03,
                7. * f,
                (f * 7.).cos() * 0.03,
                0.11 - 0.02 * f,
            ]
        })
        .collect();
    let strap: Vec<[f64; 4]> = (0..=16)
        .map(|i| {
            let f = i as f64 / 16.;
            let a = f * TAU * 3.;
            [0.07 + a.cos() * 0.11, 3.6 + f * 1.2, a.sin() * 0.11, 0.04]
        })
        .collect();
    let mut claws = vec![];
    for k in 0..3 {
        let [x, z] = yawed([0.38, 0.], k as f64 * 120.);
        claws.push(tube(vec![
            [0.2, 6.9, 0., 0.06],
            [0.2 + x, 7.15, z, 0.05],
            [0.2 + x * 0.6, 7.55, z * 0.6, 0.04],
        ]));
    }
    made(
        "mage's staff",
        vec![
            tubes(&[tube(shaft)], Paint::DarkWood, Section::POLE),
            tubes(&[tube(strap)], Paint::Leather, Section::POLE),
            tubes(&claws, Paint::DarkWood, Section::POLE),
            sphere([0.6, 0.6, 0.6], [0.2, 7.2, 0.], FROST),
            sphere([0.3, 0.3, 0.3], [0.2, 7.2, 0.], LILAC),
            post(0.24, 0.2, [0., 0.1, 0.], Paint::Bronze),
        ],
    )
    .first(&[Paint::DarkWood, FROST])
}

/// A money sack: a bulging sack tied at the neck with cord, its mouth flared, coins spilled by
/// it.
fn money_sack() -> Made {
    made(
        "money sack",
        vec![
            sphere([1.4, 1.3, 1.4], [0., 0.62, 0.], Paint::Canvas).wearing(Material::Burlap, 0.5),
            post(0.45, 0.4, [0., 1.35, 0.], Paint::Canvas).tapered(1.4),
            cone([0.7, 0.3, 0.7], [0., 1.55, 0.], Paint::Canvas).turned([0., 0., 180.]),
            tubes(&[ring([0., 1.28, 0.], 0.24, 0.05)], Paint::Rope, Section::POLE),
            post(0.3, 0.1, [0.8, 0.04, 0.3], Paint::Gold),
            post(0.3, 0.1, [0.6, 0.04, 0.7], Paint::Gold),
            post(0.3, 0.1, [0.95, 0.12, 0.62], Paint::Gold).turned([0., 30., 0.]),
            post(0.28, 0.1, [-0.3, 0.04, 0.9], Paint::Bronze),
        ],
    )
    .first(&[Paint::Canvas, Paint::Gold])
}

/// A chest's box: banded red wood with gold corner straps.
fn chest_box() -> Vec<Piece> {
    vec![
        cuboid([3.6, 1.8, 2.4], [0., 0.9, 0.], Paint::RedWood).wearing(Material::Boards, 0.6),
        cuboid([0.25, 1.85, 2.45], [-1.3, 0.93, 0.], Paint::Gold),
        cuboid([0.25, 1.85, 2.45], [1.3, 0.93, 0.], Paint::Gold),
        cuboid([3.65, 0.2, 2.45], [0., 0.12, 0.], Paint::Bronze),
    ]
}

/// An open treasure chest: its lid thrown back on its hinges, heaped with coins and a gem or two.
fn open_treasure_chest() -> Made {
    let mut pieces = chest_box();
    pieces.extend([
        sphere([3.2, 0.8, 2.], [0., 1.8, 0.], Paint::Gold),
        cuboid([3.6, 1.8, 0.3], [0., 2.85, -1.45], Paint::RedWood)
            .turned([0., -20., 0.])
            .wearing(Material::Boards, 0.6),
        cuboid([0.25, 1.85, 0.35], [-1.3, 2.85, -1.45], Paint::Gold).turned([0., -20., 0.]),
        cuboid([0.25, 1.85, 0.35], [1.3, 2.85, -1.45], Paint::Gold).turned([0., -20., 0.]),
        cuboid([0.5, 0.6, 0.1], [0., 1.5, 1.25], Paint::Gold),
        sphere([0.3, 0.3, 0.3], [-0.6, 2.18, 0.2], RUBY),
        sphere([0.26, 0.26, 0.26], [0.7, 2.16, -0.2], EMERALD),
        post(0.32, 0.1, [0.3, 2.22, 0.3], Paint::Gold).turned([0., 30., 0.]),
        post(0.3, 0.1, [-0.2, 2.2, -0.4], Paint::Gold).turned([0., -20., 10.]),
        post(0.3, 0.1, [1.9, 0.05, 0.9], Paint::Gold),
    ]);
    made("open treasure chest", pieces).first(&[Paint::RedWood, Paint::Gold, Paint::Bronze])
}

/// An orb on a stand: a turned wooden stem, three claws holding a violet orb with a bright heart.
fn orb_on_a_stand() -> Made {
    let mut claws = vec![];
    for k in 0..3 {
        let [x, z] = yawed([0.5, 0.], k as f64 * 120.);
        claws.push(tube(vec![
            [x * 0.6, 3.15, z * 0.6, 0.06],
            [x * 1.2, 3.5, z * 1.2, 0.05],
            [x, 3.95, z, 0.04],
        ]));
    }
    made(
        "orb on a stand",
        vec![
            post(1.4, 0.2, [0., 0.1, 0.], Paint::DarkWood),
            post(0.9, 0.3, [0., 0.35, 0.], Paint::DarkWood).tapered(0.5),
            post(0.3, 2.6, [0., 1.8, 0.], Paint::DarkWood),
            sphere([0.5, 0.4, 0.5], [0., 1.6, 0.], Paint::DarkWood),
            post(0.9, 0.2, [0., 3.1, 0.], Paint::DarkWood).tapered(1.4),
            tubes(&claws, Paint::Bronze, Section::POLE),
            sphere([1.3, 1.3, 1.3], [0., 3.8, 0.], ARCANE),
            sphere([0.6, 0.6, 0.6], [0., 3.85, 0.], LILAC),
        ],
    )
    .first(&[Paint::DarkWood, ARCANE])
}

/// A planar rift: a tall tear of dark hanging in the air, its edge burning bright, motes
/// drifting off it.
fn planar_rift() -> Made {
    let lean = 8_f64.to_radians();
    let edge: Vec<[f64; 4]> = (0..=24)
        .map(|i| {
            let a = i as f64 * TAU / 24.;
            let wob = 1. + 0.12 * (a * 3.).sin();
            let [y, z] = [
                a.cos() * 5.4 * wob,
                a.sin() * 1.4 * wob * (1. - 0.4 * a.cos().abs()),
            ];
            [-y * lean.sin(), 5.8 + y * lean.cos(), z, 0.16]
        })
        .collect();
    let mut pieces = vec![
        cuboid([0.3, 10., 2.2], [0., 5.8, 0.], VOID).turned([0., 0., 8.]),
        sphere([0.5, 9.6, 2.4], [0., 5.8, 0.], VOID).turned([0., 0., 8.]),
        tubes(&[tube(edge)], RIFT_EDGE, Section::POLE),
        sphere([0.6, 7., 0.8], [0., 5.8, 0.], ARCANE).turned([0., 0., 8.]),
    ];
    for (k, [y, z]) in [[2.4, 1.6], [8.4, -1.4], [5., 1.9], [10.2, 0.6]]
        .into_iter()
        .enumerate()
    {
        pieces.push(sphere([0.2, 0.2, 0.2], [0.3 * (k as f64 - 1.5), y, z], LILAC));
    }
    made("planar rift", pieces).first(&[VOID, RIFT_EDGE, ARCANE])
}

/// A portal arch: two block-built posts on steps, a lintel and keystone, runes glowing up the
/// posts, a violet sheet of light filling the arch.
fn portal_arch() -> Made {
    let mut pieces = vec![
        cuboid([2., 11., 2.], [-5., 5.5, 0.], Paint::Stone).wearing(Material::Blocks, 1.2),
        cuboid([2., 11., 2.], [5., 5.5, 0.], Paint::Stone).wearing(Material::Blocks, 1.2),
        cuboid([12., 2., 2.], [0., 12., 0.], Paint::Stone).wearing(Material::Blocks, 1.2),
        pyramid([2.4, 2.4, 2.4], [0., 14.2, 0.], Paint::Stone).wearing(Material::Stone, 1.),
        cuboid([1.4, 1.8, 2.1], [0., 12., 0.], Paint::LightStone).wearing(Material::Stone, 1.),
        cuboid([2.6, 0.6, 2.6], [-5., 0.3, 0.], Paint::LightStone).wearing(Material::Stone, 1.),
        cuboid([2.6, 0.6, 2.6], [5., 0.3, 0.], Paint::LightStone).wearing(Material::Stone, 1.),
        Piece::new("cylinder", [8., 0.2, 10.], [0., 5.6, 0.], ARCANE).turned([0., 90., 0.]),
        Piece::new("cylinder", [5., 0.22, 7.], [0., 5.6, 0.], LILAC).turned([0., 90., 0.]),
    ];
    for x in [-5., 5.] {
        for (k, y) in [3., 5.5, 8.].into_iter().enumerate() {
            pieces.push(cuboid([0.15, 0.8, 0.1], [x, y, 1.02], ARCANE));
            let tilt = if k % 2 == 0 { 40. } else { -40. };
            pieces.push(cuboid([0.12, 0.5, 0.1], [x + 0.15, y + 0.15, 1.02], ARCANE).turned([0., 0., tilt]));
        }
    }
    made("portal arch", pieces).first(&[Paint::Stone, ARCANE])
}

/// A pressure plate: a worn stone slab sunk in its frame, cracks across it.
fn pressure_plate() -> Made {
    made(
        "pressure plate",
        vec![
            cuboid([3., 0.12, 3.], [0., 0.06, 0.], Paint::Stone).wearing(Material::Stone, 1.),
            cuboid([2.4, 0.2, 2.4], [0., 0.1, 0.], Paint::LightStone).wearing(Material::Stone, 1.),
            cuboid([1.6, 0.21, 0.1], [-0.2, 0.1, 0.3], DARK).turned([30., 0., 0.]),
            cuboid([0.9, 0.21, 0.1], [0.6, 0.1, -0.5], DARK).turned([-50., 0., 0.]),
        ],
    )
    .first(&[Paint::Stone, Paint::LightStone])
}

/// A rune circle inked on the floor: two glowing rings, a ring of inked ground, and six runes
/// between them.
fn rune_circle() -> Made {
    let mut pieces = vec![
        post(9.8, 0.1, [0., 0.01, 0.], Paint::Fixed("#26304a")),
        tubes(
            &[
                ring([0., 0.06, 0.], 4.8, 0.06),
                ring([0., 0.06, 0.], 4.6, 0.05),
                ring([0., 0.06, 0.], 2.6, 0.06),
            ],
            FROST,
            Section::POLE,
        ),
        post(5.0, 0.1, [0., 0.02, 0.], Paint::Fixed("#26304a")),
    ];
    for k in 0..6 {
        let a = k as f64 * 60.;
        let [x, z] = yawed([3.6, 0.], a);
        pieces.push(cuboid([0.9, 0.1, 0.18], [x, 0.08, z], FROST).turned([a + 90., 0., 0.]));
        let [dx, dz] = yawed([0.3, 0.25], a);
        pieces.push(cuboid([0.5, 0.1, 0.14], [x + dx, 0.08, z + dz], FROST).turned([a + 40., 0., 0.]));
    }
    made("rune circle", pieces).first(&[FROST, Paint::Fixed("#26304a")])
}

/// A runestone `[w, h, yaw, pitch, roll]`: a leaning slab with a rough cap, three glowing runes
/// cut in its face, moss staining the ground at its foot.
fn runestone(r: &mut Steady, [w, h, yaw, pitch, roll]: [f64; 5]) -> Vec<Piece> {
    let turn = [yaw, pitch, roll];
    let face = |x: f64, y: f64| {
        let [dx, dz] = yawed([x, 0.58], yaw);
        [dx, y, dz]
    };
    let mut pieces = vec![
        cuboid([w, h * 0.9, 1.2], [0., h * 0.45, 0.], Paint::Stone)
            .turned(turn)
            .wearing(Material::Rock, 1.5),
        sphere([w, h * 0.22, 1.2], [0., h * 0.88, 0.], Paint::Stone)
            .turned(turn)
            .wearing(Material::Rock, 1.5),
        sphere([w * 1.5, 0.1, 2.1], [0.2, 0., 0.1], Paint::Moss).mark(),
    ];
    for (k, f) in [0.3, 0.5, 0.7].into_iter().enumerate() {
        let x = r.next(-0.15, 0.15) * w;
        let y = h * f;
        pieces.push(cuboid([0.12, h * 0.13, 0.1], face(x, y), FROST).turned(turn));
        let slant = [35., -35., 60.][k];
        pieces.push(
            cuboid([0.12, h * 0.09, 0.1], face(x + 0.12, y + 0.08), FROST).turned([yaw, pitch, roll + slant]),
        );
    }
    pieces
}

/// A sewer grate: an iron frame of bars over the dark below.
fn sewer_grate() -> Made {
    let mut pieces = vec![
        cuboid([4., 0.1, 4.], [0., 0.05, 0.], DARK),
        tubes(
            &[tube(vec![
                [-1.95, 0.08, -1.95, 0.07],
                [1.95, 0.08, -1.95, 0.07],
                [1.95, 0.08, 1.95, 0.07],
                [-1.95, 0.08, 1.95, 0.07],
                [-1.95, 0.08, -1.95, 0.07],
            ])],
            Paint::Iron,
            Section::POLE,
        ),
    ];
    for x in [-1.5, -0.75, 0., 0.75, 1.5] {
        pieces.push(cuboid([0.14, 0.14, 3.9], [x, 0.07, 0.], Paint::Iron));
    }
    for z in [-1., 1.] {
        pieces.push(cuboid([3.9, 0.14, 0.14], [0., 0.07, z], Paint::Worn));
    }
    made("sewer grate", pieces).first(&[Paint::Iron, DARK])
}

/// A slop bucket: staves in two hoops, a bail handle, slop at its brim.
fn slop_bucket() -> Made {
    made(
        "slop bucket",
        vec![
            post(1.4, 1.2, [0., 0.6, 0.], Paint::DarkWood)
                .tapered(1.1)
                .wearing(Material::Grain, 0.4),
            post(1.42, 0.1, [0., 0.25, 0.], Paint::Iron),
            post(1.52, 0.1, [0., 1.0, 0.], Paint::Iron),
            post(1.3, 0.1, [0., 1.12, 0.], Paint::Brew),
            tubes(
                &[tube(
                    (0..=10)
                        .map(|i| {
                            let a = i as f64 * PI / 10.;
                            [a.cos() * 0.75, 1.1 + a.sin() * 0.4, 0., 0.05]
                        })
                        .collect(),
                )],
                Paint::Iron,
                Section::POLE,
            ),
        ],
    )
    .first(&[Paint::DarkWood, Paint::Brew, Paint::Iron])
}

/// A spellbook open on an iron lectern: a tripod foot, a stem, a sloped rest, the book's covers
/// and fanned pages, a ribbon hanging.
fn spellbook_on_a_stand() -> Made {
    let slope = [0., 18., 0.];
    let mut pieces = vec![
        post(0.3, 3., [0., 1.5, 0.], Paint::Iron),
        cuboid([1.6, 0.1, 1.2], [0., 3.05, 0.], Paint::Iron).turned(slope),
        cuboid([2., 0.12, 1.5], [0., 3.15, 0.], Paint::Plum).turned(slope),
        cuboid([0.88, 0.14, 1.3], [-0.47, 3.27, 0.], Paint::Cloth).turned([0., 18., 4.]),
        cuboid([0.88, 0.14, 1.3], [0.47, 3.27, 0.], Paint::Cloth).turned([0., 18., -4.]),
        cuboid([0.1, 0.9, 0.1], [0.1, 2.75, 0.55], Paint::Red),
        cuboid([0.6, 0.15, 0.1], [-0.5, 3.36, -0.1], Paint::Char).turned([0., 18., 0.]),
        cuboid([0.5, 0.15, 0.1], [0.45, 3.36, 0.1], Paint::Char).turned([0., 18., 0.]),
    ];
    for k in 0..3 {
        let a = k as f64 * 120.;
        let [x, z] = yawed([0.55, 0.], a);
        pieces.push(cuboid([1.1, 0.12, 0.15], [x, 0.18, z], Paint::Iron).turned([a, 0., -15.]));
    }
    made("spellbook on a stand", pieces).first(&[Paint::Plum, Paint::Cloth, Paint::Iron])
}

/// A spike pit: dark below, sharpened stakes standing in it, broken boards of its cover at the
/// rim.
fn spike_pit_cover() -> Made {
    let mut pieces = vec![
        cuboid([6., 0.1, 6.], [0., 0.03, 0.], DARK),
        cuboid([6.2, 0.25, 0.5], [0., 0.12, 3.], Paint::Weathered).wearing(Material::Grain, 1.),
        cuboid([3.4, 0.25, 0.5], [-1.4, 0.12, -3.], Paint::Weathered).wearing(Material::Grain, 1.),
        cuboid([2.4, 0.2, 0.45], [2.2, 0.35, -2.3], Paint::Weathered).turned([30., 0., 12.]),
    ];
    for k in 0..10 {
        let [x, z] = if k == 9 {
            [0., 0.]
        } else {
            yawed([2., 0.], k as f64 * 40.)
        };
        pieces.push(
            post(0.3, 2., [x, 1., z], Paint::DarkWood)
                .tapered(0.1)
                .turned([k as f64 * 37., 0., 6.]),
        );
    }
    made("spike pit cover", pieces).first(&[DARK, Paint::DarkWood])
}

/// A straw pallet: a flattened tick of straw, a rough blanket thrown over half of it.
fn straw_pallet() -> Made {
    made(
        "straw pallet",
        vec![
            sphere([3.2, 0.5, 6.], [0., 0.1, 0.], Paint::OldStraw).wearing(Material::Thatch, 0.6),
            cuboid([3., 0.1, 2.8], [0.1, 0.3, 1.2], Paint::Patch)
                .turned([8., 0., 0.])
                .wearing(Material::Burlap, 0.6),
            sphere([1.4, 0.3, 0.8], [0., 0.22, -2.2], Paint::Canvas),
        ],
    )
    .first(&[Paint::OldStraw, Paint::Patch])
}

/// A summoning circle in blood: a ring round a five-pointed star, a black candle at each point.
fn summoning_circle() -> Made {
    let mut pieces = vec![
        tubes(
            &[ring([0., 0.05, 0.], 5.4, 0.08), ring([0., 0.05, 0.], 5.1, 0.05)],
            Paint::Blood,
            Section::POLE,
        ),
        post(10.4, 0.1, [0., 0.01, 0.], Paint::Fixed("#2a1a1a")),
    ];
    let points: Vec<[f64; 2]> = (0..5).map(|k| yawed([4.9, 0.], k as f64 * 72.)).collect();
    let mut star = vec![];
    for k in 0..5 {
        let [ax, az] = points[k];
        let [bx, bz] = points[(k + 2) % 5];
        star.push(tube(vec![[ax, 0.05, az, 0.08], [bx, 0.05, bz, 0.08]]));
    }
    pieces.push(tubes(&star, Paint::Blood, Section::POLE));
    for &[x, z] in &points {
        let [x, z] = [x * 1.02, z * 1.02];
        pieces.push(post(0.4, 0.7, [x, 0.35, z], Paint::Char));
        pieces.push(sphere([0.5, 0.12, 0.5], [x, 0.06, z], Paint::Char));
        pieces.push(post(0.1, 0.12, [x, 0.76, z], Paint::Ash));
    }
    made("summoning circle", pieces).first(&[Paint::Blood, Paint::Fixed("#2a1a1a"), Paint::Char])
}

/// A torture rack: a bed on a frame, a roller at each end with its ratchet wheel and spoked
/// handle, ropes running to them.
fn torture_rack() -> Made {
    let mut pieces = vec![
        cuboid([3., 0.3, 8.], [0., 3.15, 0.], Paint::DarkWood).wearing(Material::Planks, 1.),
        cuboid([0.3, 0.4, 7.6], [-1.3, 0.8, 0.], Paint::DarkWood),
        cuboid([0.3, 0.4, 7.6], [1.3, 0.8, 0.], Paint::DarkWood),
    ];
    for [x, z] in [[-1.3, -3.8], [1.3, -3.8], [-1.3, 3.8], [1.3, 3.8]] {
        pieces.push(cuboid([0.4, 3., 0.4], [x, 1.5, z], Paint::DarkWood));
    }
    for z in [-3.6, 3.6] {
        pieces.push(rod(0.45, 3.6, [0., 3.5, z], Paint::Wood, 0., 0.));
        pieces.push(rod(0.9, 0.15, [1.55, 3.5, z], Paint::Iron, 0., 0.));
        pieces.push(rod(0.2, 1.1, [1.75, 3.5, z], Paint::Iron, 90., 0.));
        pieces.push(post(0.2, 1.1, [1.75, 3.5, z], Paint::Iron));
        pieces.push(tubes(
            &[
                tube(vec![
                    [-0.6, 3.5, z, 0.06],
                    [-0.4, 3.35, z * 0.75, 0.06],
                    [-0.35, 3.33, z * 0.45, 0.06],
                ]),
                tube(vec![
                    [0.6, 3.5, z, 0.06],
                    [0.4, 3.35, z * 0.75, 0.06],
                    [0.35, 3.33, z * 0.45, 0.06],
                ]),
            ],
            Paint::Rope,
            Section::POLE,
        ));
    }
    made("torture rack", pieces).first(&[Paint::DarkWood, Paint::Iron])
}

/// A treasure chest: a banded box under a barrel lid, gold straps over both, a lock plate.
fn treasure_chest() -> Made {
    let mut pieces = chest_box();
    pieces.extend([
        rod(2.4, 3.6, [0., 1.8, 0.], Paint::RedWood, 0., 0.).wearing(Material::Boards, 0.6),
        rod(2.5, 0.25, [-1.3, 1.8, 0.], Paint::Gold, 0., 0.),
        rod(2.5, 0.25, [1.3, 1.8, 0.], Paint::Gold, 0., 0.),
        cuboid([0.5, 0.6, 0.1], [0., 1.7, 1.25], Paint::Gold),
        cuboid([0.12, 0.24, 0.1], [0., 1.62, 1.3], DARK),
    ]);
    made("treasure chest", pieces).first(&[Paint::RedWood, Paint::Gold, Paint::Bronze])
}

/// A treasure heap `[w, h, d, tall]`: a mound of gold, coins lying on its slopes, gems in it, and
/// a goblet, crown or ewer on top standing to its full height.
fn treasure_heap(r: &mut Steady, [w, h, d, tall]: [f64; 4], k: usize) -> Vec<Piece> {
    let top = 0.1 + h / 2.;
    let mut pieces = vec![sphere([w, h, d], [0., 0.1, 0.], Paint::Gold)];
    for i in 0..16 {
        let a = r.next(0., TAU);
        let f = r.next(0.2, 0.9);
        let [x, z] = [a.cos() * f * w / 2., a.sin() * f * d / 2.];
        let y = 0.1 + h / 2. * (1. - f * f).max(0.).sqrt();
        let tilt = (f * 50.).min(40.);
        let paint = if i % 4 == 0 { Paint::Bronze } else { Paint::Gold };
        pieces.push(post(r.next(0.3, 0.48), 0.1, [x, y, z], paint).turned([-a.to_degrees(), 0., tilt]));
    }
    for i in 0..3 {
        let a = r.next(0., TAU);
        let f = r.next(0.3, 0.8);
        let [x, z] = [a.cos() * f * w / 2., a.sin() * f * d / 2.];
        let y = 0.1 + h / 2. * (1. - f * f).max(0.).sqrt();
        let paint = [RUBY, EMERALD, SAPPHIRE][i];
        pieces.push(sphere([0.3, 0.26, 0.3], [x, y, z], paint));
    }
    let stand = (tall - top + 0.1).max(0.3);
    match k % 3 {
        0 => {
            pieces.push(post(
                0.4,
                (stand * 0.15).max(0.1),
                [0.2, top + stand * 0.05, 0.],
                Paint::Gold,
            ));
            pieces.push(post(
                0.12,
                stand * 0.45,
                [0.2, top + stand * 0.35, 0.],
                Paint::Gold,
            ));
            pieces.push(post(0.45, stand * 0.4, [0.2, tall - stand * 0.2, 0.], Paint::Gold).tapered(1.3));
        }
        1 => {
            pieces.push(
                post(0.7, stand * 0.6, [-0.3, top + stand * 0.25, 0.2], Paint::Gold).turned([0., 0., 15.]),
            );
            pieces.push(sphere([0.14, 0.14, 0.1], [-0.3, top + stand * 0.6, 0.55], RUBY));
        }
        _ => {
            pieces.push(sphere(
                [0.6, stand * 0.7, 0.6],
                [0., top + stand * 0.3, 0.],
                Paint::Bronze,
            ));
            pieces.push(
                post(
                    0.2,
                    (stand * 0.35).max(0.1),
                    [0., tall - stand * 0.18, 0.],
                    Paint::Bronze,
                )
                .tapered(1.5),
            );
        }
    }
    pieces
}

/// A treasure hoard: a broad mound of gold with a smaller one on it, a goblet, a dropped shield,
/// gems and rubies scattered over it.
fn treasure_hoard() -> Made {
    made(
        "treasure hoard",
        vec![
            sphere([6., 2., 5.], [0., 0.4, 0.], Paint::Gold),
            sphere([3.4, 1.6, 3.], [0.6, 1.2, -0.4], Paint::Gold),
            post(0.8, 0.5, [-1.6, 1.95, 0.8], Paint::Gold).tapered(1.4),
            post(0.15, 0.5, [-1.6, 1.6, 0.8], Paint::Gold),
            post(0.6, 0.12, [-1.6, 1.35, 0.8], Paint::Gold),
            sphere([0.5, 0.5, 0.5], [1.4, 1.8, 0.8], EMERALD),
            sphere([0.4, 0.4, 0.4], [-0.6, 1.9, -0.6], RUBY),
            sphere([0.45, 0.45, 0.45], [2.2, 1., -1.], RUBY),
            sphere([0.4, 0.4, 0.4], [-2.4, 0.8, -0.8], EMERALD),
            post(1.6, 0.15, [2.6, 0.6, 1.2], Paint::Red).turned([0., 70., 0.]),
            post(0.5, 0.18, [2.62, 0.62, 1.26], Paint::Gold).turned([0., 70., 0.]),
            post(0.4, 0.1, [-0.4, 1.36, 1.6], Paint::Gold).turned([0., 30., 0.]),
            post(0.4, 0.1, [1.0, 1.9, 0.3], Paint::Gold).turned([0., -20., 10.]),
            post(0.4, 0.1, [-1.2, 1.2, -1.6], Paint::Bronze).turned([0., 20., -20.]),
        ],
    )
    .first(&[Paint::Gold, EMERALD, RUBY])
}

/// A wall lever: an iron plate with its slot, a lever thrown up with a wooden grip and a knob.
fn wall_lever() -> Made {
    made(
        "wall lever",
        vec![
            cuboid([1., 2., 0.2], [0., 4.4, 0.], Paint::Iron),
            cuboid([0.2, 1.4, 0.21], [0., 4.4, 0.01], DARK),
            zrod(0.4, 0.3, [0., 4.4, 0.2], Paint::Worn),
            post(0.16, 1.6, [0., 5.0, 0.45], Paint::Iron).turned([0., 25., 0.]),
            post(0.24, 0.6, [0., 5.6, 0.75], Paint::Wood).turned([0., 25., 0.]),
            sphere([0.4, 0.4, 0.4], [0., 5.8, 0.9], Paint::Iron),
            sphere([0.12, 0.12, 0.1], [-0.35, 3.55, 0.1], Paint::Worn),
            sphere([0.12, 0.12, 0.1], [0.35, 3.55, 0.1], Paint::Worn),
            sphere([0.12, 0.12, 0.1], [-0.35, 5.25, 0.1], Paint::Worn),
            sphere([0.12, 0.12, 0.1], [0.35, 5.25, 0.1], Paint::Worn),
        ],
    )
    .first(&[Paint::Iron, Paint::Wood])
}

/// A skull sconce: a skull on an iron bracket, its crown cut open to a bowl of witchfire that
/// burns up out of it, its eyes lit from within.
fn wall_sconce_skull() -> Made {
    made(
        "wall sconce skull",
        vec![
            cuboid([0.45, 0.9, 0.1], [0., 4.45, -0.57], Paint::Iron),
            cuboid([0.6, 0.1, 0.62], [0., 4.41, -0.24], Paint::Iron),
            wedge([0.12, 0.3, 0.4], [0., 4.21, -0.33], Paint::Iron).turned([180., 0., 0.]),
            sphere([0.1, 0.1, 0.1], [0., 4.75, -0.5], Paint::Worn),
            sphere([0.1, 0.1, 0.1], [0., 4.15, -0.5], Paint::Worn),
            tubes(&[ring([0., 4.5, -0.02], 0.48, 0.05)], Paint::Iron, Section::POLE),
            sphere([1., 0.9, 1.05], [0., 5.2, -0.02], Paint::Bone),
            sphere([0.82, 0.62, 0.8], [0., 4.92, 0.1], Paint::Bone),
            cuboid([0.56, 0.2, 0.46], [0., 4.56, 0.14], Paint::Bone),
            cuboid([0.46, 0.1, 0.1], [0., 4.68, 0.42], Paint::Antler),
            sphere([0.26, 0.24, 0.4], [-0.19, 5., 0.5], Paint::Bone).hole(),
            sphere([0.16, 0.14, 0.14], [-0.19, 5., 0.22], WITCHFIRE),
            sphere([0.26, 0.24, 0.4], [0.19, 5., 0.5], Paint::Bone).hole(),
            sphere([0.16, 0.14, 0.14], [0.19, 5., 0.22], WITCHFIRE),
            cuboid([0.12, 0.16, 0.3], [0., 4.82, 0.52], Paint::Bone).hole(),
            post(0.5, 0.4, [0., 5.67, -0.02], Paint::Bone).hole(),
            sphere([0.44, 0.2, 0.44], [0., 5.38, -0.02], WITCHFIRE),
            flame([0.59, 0.94, 0.6], [0., 5.7, -0.02], "#40e0a0", 6, 0.05, 0.9935483870967742, &WALL_SCONCE_SKULL_0),
            flame([0.38, 1.2, 0.38], [0., 5.9, -0.02], "#90f0c8", 5, 0.05, 0.9935483870967742, &WALL_SCONCE_SKULL_1),
            flame([0.22, 1.4, 0.18], [0., 6., -0.02], "#e0fff0", 5, 0.05, 0.9935483870967742, &WALL_SCONCE_SKULL_2),
        ],
    )
    .first(&[Paint::Bone, Paint::Iron, WITCHFIRE])
    .with("light", json!({"color": "#40e0a0", "motion": "flicker", "radius": 30, "strength": 1.1, "at": [-0.1, 5.55, 0.25]}))
}

/// Wall shackles: a bar bolted to the wall, a chain hanging from each end to an open cuff.
fn wall_shackles() -> Made {
    let mut links = chain([-1.6, 5.95, 0.], 3, 0.42, 0.05);
    links.extend(chain([1.6, 5.95, 0.], 3, 0.42, 0.05));
    made(
        "wall shackles",
        vec![
            cuboid([4., 0.2, 0.2], [0., 6.1, 0.], Paint::Iron),
            sphere([0.2, 0.2, 0.14], [-1.9, 6.1, 0.1], Paint::Worn),
            sphere([0.2, 0.2, 0.14], [1.9, 6.1, 0.1], Paint::Worn),
            sphere([0.2, 0.2, 0.14], [0., 6.1, 0.1], Paint::Worn),
            tubes(&links, Paint::Iron, Section::POLE),
            tubes(
                &[
                    hoop([-1.6, 4.65, 0.], 0.28, 0.07),
                    hoop([1.6, 4.65, 0.], 0.28, 0.07),
                ],
                Paint::Rusty,
                Section::POLE,
            ),
        ],
    )
    .first(&[Paint::Iron, Paint::Rusty])
}

/// A wizard's table: a plank top on legs, an unrolled chart pinned by a book, an inkpot and
/// quill, a candle, a violet orb on its ring, and a potion.
fn wizards_table() -> Made {
    let mut pieces =
        vec![cuboid([6., 0.25, 3.], [0., 2.77, 0.], Paint::DarkWood).wearing(Material::Planks, 1.)];
    for [x, z] in [[-2.75, -1.25], [2.75, -1.25], [-2.75, 1.25], [2.75, 1.25]] {
        pieces.push(cuboid([0.3, 2.65, 0.3], [x, 1.32, z], Paint::DarkWood));
    }
    pieces.extend([
        cuboid([1.4, 0.1, 1.], [-1.4, 2.92, 0.], Paint::PaleWood).turned([10., 0., 0.]),
        zrod(0.22, 1.0, [-2.1, 2.98, -0.12], Paint::PaleWood).turned([10., 90., 0.]),
        cuboid([1., 0.3, 0.8], [-0.2, 3.05, 0.6], Paint::Plum),
        cuboid([0.95, 0.24, 0.72], [-0.18, 3.06, 0.6], Paint::Cloth),
        post(0.3, 0.6, [0.4, 3.2, -0.6], Paint::Cloth),
        post(0.45, 0.1, [0.4, 2.92, -0.6], Paint::Bronze),
        sphere([0.12, 0.2, 0.12], [0.4, 3.6, -0.6], Paint::Glow),
        tubes(
            &[ring([1.7, 2.98, 0.2], 0.28, 0.06)],
            Paint::Bronze,
            Section::POLE,
        ),
        sphere([0.7, 0.7, 0.7], [1.7, 3.3, 0.2], ARCANE),
        sphere([0.3, 0.3, 0.3], [1.7, 3.32, 0.2], LILAC),
        post(0.25, 0.25, [-0.9, 3.02, -0.8], Paint::Char),
        post(0.1, 0.6, [-0.8, 3.3, -0.8], Paint::Cloth).turned([0., 0., -20.]),
        sphere([0.4, 0.45, 0.4], [2.4, 3.12, -0.9], Paint::Glass),
        sphere([0.32, 0.3, 0.32], [2.4, 3.06, -0.9], Paint::Brew),
    ]);
    made("wizard's table", pieces).first(&[Paint::DarkWood, Paint::PaleWood, ARCANE])
}

/// Each shard set's crystals: across, long, where, yaw, lean and whether pale.
const SHARDS: [&[[f64; 8]]; 4] = [
    &[
        [0.5, 2.529, 0.39, 0.759, 0.438, 292.559, 33.616, 1.0],
        [0.461, 1.048, -0.488, 0.878, -0.687, 3.92, 13.159, 0.0],
        [0.328, 2.601, 0.718, 0.306, 0.244, 162.413, 30.649, 0.0],
    ],
    &[
        [0.479, 1.662, 0.591, 0.797, 0.458, 235.99, 33.456, 1.0],
        [0.477, 1.517, 0.604, 0.493, 0.935, 78.258, 39.077, 0.0],
        [0.396, 2.952, -0.867, 0.667, -0.808, 219.614, 27.822, 0.0],
    ],
    &[
        [0.504, 2.613, 0.165, 0.302, 0.681, 20.501, 37.92, 1.0],
        [0.525, 1.965, -0.484, 0.607, -0.971, 208.466, 29.972, 0.0],
        [0.412, 2.122, -0.647, 0.524, -0.366, 91.063, 48.866, 0.0],
        [0.339, 2.915, 0.287, 0.565, -1.031, 167.317, 28.588, 1.0],
        [0.479, 1.105, 0.732, 0.428, -0.916, 188.757, 43.738, 0.0],
    ],
    &[
        [0.547, 1.308, 0.295, 0.697, 0.477, 105.639, 26.323, 1.0],
        [0.444, 2.377, 0.623, 0.651, -0.605, 35.342, 47.341, 0.0],
        [0.541, 1.757, -0.087, 0.704, -0.367, 164.536, 12.277, 0.0],
        [0.374, 1.651, -0.809, 0.418, 0.277, 170.48, 10.594, 1.0],
        [0.514, 1.606, -0.025, 0.736, -0.305, 237.195, 36.434, 0.0],
        [0.508, 2.917, 0.389, 0.576, -0.194, 52.931, 31.336, 0.0],
    ],
];

/// Each set of floating stones: size, where and yaw.
const FLOATING: [&[[f64; 7]]; 4] = [
    &[
        [1.123, 0.739, 0.673, 0.408, 3.43, -1.087, 159.768],
        [0.841, 0.969, 1.119, 0.269, 2.399, 0.079, 106.702],
        [0.61, 0.572, 0.845, 0.797, 2.04, -0.214, 0.829],
        [1.262, 0.729, 0.864, -0.009, 3.416, 0.243, 19.414],
    ],
    &[
        [0.837, 0.7, 0.621, -0.762, 2.609, 0.589, 23.539],
        [0.876, 0.813, 0.616, -0.594, 4.696, 0.558, 100.618],
        [0.699, 0.827, 1.121, 0.642, 2.484, 0.442, 7.756],
        [1.15, 0.897, 1.01, -0.569, 3.175, 0.759, 82.185],
    ],
    &[
        [0.893, 0.697, 0.692, 0.524, 4.764, 0.826, 173.05],
        [0.703, 0.549, 0.677, 0.856, 5.16, -0.424, 140.122],
        [1.194, 0.562, 0.874, 0.073, 3.436, 0.217, 81.385],
        [1.284, 0.985, 0.891, 0.285, 2.618, -1.146, 177.781],
        [0.874, 0.929, 1.063, -0.514, 2.281, 1.088, 142.743],
    ],
    &[
        [1.037, 0.929, 0.942, -0.32, 2.925, 0.206, 165.426],
        [0.779, 0.925, 0.699, 0.397, 3.519, 1.15, 115.011],
        [0.679, 0.699, 1.112, 0.671, 3.677, 0.531, 164.329],
        [0.868, 0.508, 0.846, -0.175, 2.158, 0.99, 151.434],
        [1.164, 0.818, 1.184, -0.973, 5.019, -0.277, 48.548],
    ],
];

/// Each gem pile's gems: size, where, yaw and which gem.
const GEMS: [&[[f64; 8]]; 4] = [
    &[
        [0.259, 0.494, 0.455, -0.539, 0.418, 0.694, 32.596, 0.0],
        [0.374, 0.527, 0.442, 0.194, 0.305, -0.485, 48.425, 1.0],
        [0.439, 0.499, 0.486, 0.45, 0.378, -0.754, 53.87, 2.0],
        [0.453, 0.442, 0.362, 0.335, 0.321, 0.418, 54.366, 0.0],
        [0.515, 0.328, 0.29, -0.428, 0.311, 0.703, 77.792, 1.0],
    ],
    &[
        [0.376, 0.518, 0.547, -0.72, 0.437, -0.235, 36.103, 0.0],
        [0.526, 0.34, 0.493, 0.571, 0.348, -0.314, 60.663, 1.0],
        [0.356, 0.435, 0.288, 0.595, 0.38, 0.03, 46.766, 2.0],
        [0.36, 0.31, 0.508, 0.036, 0.321, -0.303, 41.023, 0.0],
        [0.406, 0.449, 0.336, 0.251, 0.312, -0.433, 1.76, 1.0],
        [0.284, 0.339, 0.491, -0.021, 0.172, -0.112, 25.346, 2.0],
        [0.36, 0.509, 0.361, 0.286, 0.343, -0.834, 40.66, 0.0],
        [0.37, 0.458, 0.489, 0.031, 0.415, -0.049, 41.889, 1.0],
    ],
    &[
        [0.311, 0.374, 0.436, 0.792, 0.354, -0.353, 43.156, 0.0],
        [0.309, 0.49, 0.321, -0.041, 0.271, 0.558, 23.531, 1.0],
        [0.322, 0.425, 0.504, -0.696, 0.275, 0.155, 7.725, 2.0],
        [0.338, 0.585, 0.403, 0.467, 0.454, -0.096, 58.232, 0.0],
        [0.391, 0.422, 0.43, -0.352, 0.344, -0.809, 52.96, 1.0],
        [0.528, 0.339, 0.364, 0.104, 0.33, 0.834, 42.137, 2.0],
    ],
    &[
        [0.388, 0.311, 0.355, 0.613, 0.253, -0.448, 54.786, 0.0],
        [0.319, 0.522, 0.386, 0.242, 0.282, 0.063, 59.21, 1.0],
        [0.46, 0.416, 0.352, 0.033, 0.296, -0.295, 52.733, 2.0],
        [0.436, 0.424, 0.495, -0.233, 0.326, 0.867, 22.133, 0.0],
        [0.343, 0.517, 0.435, -0.672, 0.454, 0.525, 82.271, 1.0],
        [0.395, 0.395, 0.277, -0.762, 0.261, -0.007, 60.887, 2.0],
        [0.296, 0.336, 0.386, -0.627, 0.301, -0.59, 36.683, 0.0],
        [0.478, 0.55, 0.306, -0.426, 0.294, -0.136, 86.078, 1.0],
    ],
];

/// Each runestone: width, height, yaw, pitch and roll.
const RUNESTONES: [[f64; 5]; 5] = [
    [2.259, 4.454, 35.313, 2.624, 3.171],
    [1.929, 4.513, 13.714, -2.08, 3.851],
    [2.47, 3.782, 38.947, 4.936, -2.9],
    [2.647, 3.548, 32.711, -0.409, -0.405],
    [2.82, 4.626, 26.61, 0.491, 4.093],
];

/// Each treasure heap's mound size and full height.
const HEAPS: [[f64; 4]; 5] = [
    [4.411, 1.553, 4.617, 1.36],
    [3.56, 1.833, 4.694, 1.53],
    [4.156, 1.881, 4.914, 1.35],
    [3.637, 1.206, 4.684, 1.29],
    [3.473, 1.158, 3.071, 1.28],
];

const WALL_SCONCE_SKULL_0: [&str; 7] = [
    "AAgCf8gBAJgCf9gBAKgBf-gBAIgBgAgBAFgBgBgBAEgBgCgBACgBgDgBAA",
    "AAgAf8gCAJgAf9gCAKgAf-gBAIgAf_gBAFgAgBgBAEgAgCgBACgBgDgBAA",
    "AAf_f8gCAJf_f9gCAKgAf_gBAIgAgAgBAFgAgCgBAEgAgDgBACgAgFgBAA",
    "AAf-f8gBAJf-f-gAAKf_f_gAAIf_gBgAAFf_gCgAAEf_gEgAACf_gFgAAA",
    "AAf-f8f_AJf_f-f_AKf_f_f_AIf_gBf_AFf_gCgAAEf_gEgAACf_gFgAAA",
    "AAgAf8f-AJgAf9f-AKgAf-f-AIgAgAf_AFgAgBf_AEgAgCf_ACgAgDf_AA",
    "AAgCf8f_AJgCf9f_AKgBf-f_AIgBgAf_AFgBgBf_AEgBgCf_ACgBgDf_AA",
];
const WALL_SCONCE_SKULL_1: [&str; 5] = [
    "AAgBf6gAAIgBf8gAAJgBf9gAAIgBf_gAAFgBgBgAAEgBgDgAACgBgEgAAA",
    "AAgAf6gBAIgAf8gBAJgAf-gBAIgAgAgBAFgAgCgBAEgAgDgBACgAgFgBAA",
    "AAf_f6gBAIf_f8gBAJf_f9gBAIf_f_gAAFf_gBgBAEf_gCgBACf_gEgBAA",
    "AAf_f6f_AIf_f8f_AJf_f-f_AIf_gAf_AFf_gCf_AEf_gEf_ACf_gGf_AA",
    "AAgBf6f_AIgBf8f_AJgBf-f_AIgBf_gAAFgBgBgAAEgBgDgAACgBgFgAAA",
];
const WALL_SCONCE_SKULL_2: [&str; 3] = [
    "AAgAf5gAAHgAf7gAAIgAf-gAAHgAgAgAAEgAgCgAADgBgFgAACgBgHgAAA",
    "AAgAf5gAAHgAf7gAAIgAf9gAAHgAf_gAAEgAgBgAADgAgDgAACf_gFgAAA",
    "AAgAf5gAAHgAf7gAAIgAf9gAAHgAf_gAAEgAgBgAADgAgEgAACgAgGf_AA",
];
