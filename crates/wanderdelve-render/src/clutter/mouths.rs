//! Clutter round cave mouths, as the old client grows it (`create/mouthClutter.js`): pebbles,
//! stones and twigs on the ground outside and the floor just in, rock jutting from the hill face and
//! the mouth's walls and roof, and in forest and swamp, vines. It's worked out from the mouth's
//! faces, never stored, so it's the same every time. Each face is ground or hill face (the ground
//! round a mouth, flat or steep), or floor, wall or ceiling (the rock, by the way it faces), and
//! each rule puts `per` of a kind on each 100 sq ft of one of those ("earth" for ground or hill
//! face) at the lip, thinning out to none `reach` ft off, in biomes with its tags. All but vines
//! and the plants by an entrance's base are gathered into patches about PATCH_FT across. Vines go
//! one of three ways for each entrance, by a hash of it: loops along its roof, or strands down one
//! side, or over one corner, all from the upper part of the mouth. Most entrances, by the hash,
//! have bushes or ferns by one side of their base.

use std::f64::consts::{PI, TAU};

use wanderdelve_ground::{CaveEntrance, TILE_FT};

use super::KINDS;
use super::place::{Clutter, color_in, fbm};
use crate::ground::cliffs::hash2;

/// What a face is, for rules' `on`.
#[derive(Debug, Clone, Copy, PartialEq)]
enum On {
    Ground,
    Face,
    Floor,
    Wall,
    Ceiling,
    /// Ground or hill face.
    Earth,
    /// Wall or ceiling, for vines.
    Upper,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Vines {
    Loops,
    Side,
    Corner,
}

const VINES: [Vines; 3] = [Vines::Loops, Vines::Side, Vines::Corner];

/// A few tufts of dead grass round the foot of crags on ground that isn't rock and isn't steep, in
/// biomes tagged plains or rocky: up to `most`, for `share` of the crags.
struct Feet {
    kind: &'static str,
    share: f64,
    most: f64,
    flat: f64,
    tags: &'static [&'static str],
}

const TUFTS: Feet = Feet {
    kind: "deadGrass",
    share: 0.8,
    most: 4.0,
    flat: 0.5,
    tags: &["plains", "rocky"],
};

struct Rule {
    kind: &'static str,
    on: On,
    per: f64,
    reach: f64,
    tags: &'static [&'static str],
    feet: Option<&'static Feet>,
    /// The least up share of its face's normal.
    flat: Option<f64>,
    /// Only on ground that isn't rock.
    bare: bool,
    flank: bool,
    vines: Option<Vines>,
}

const fn rule(kind: &'static str, on: On, per: f64, reach: f64) -> Rule {
    Rule {
        kind,
        on,
        per,
        reach,
        tags: &[],
        feet: None,
        flat: None,
        bare: false,
        flank: false,
        vines: None,
    }
}

const PLAINS_ROCKY: &[&str] = &["plains", "rocky"];
const FOREST_SWAMP: &[&str] = &["forest", "swamp"];

const RULES: [Rule; 19] = [
    rule("pebble", On::Ground, 4.0, 15.0),
    rule("stone", On::Ground, 1.0, 12.0),
    Rule {
        tags: FOREST_SWAMP,
        ..rule("twig", On::Ground, 1.0, 15.0)
    },
    Rule {
        tags: &["forest"],
        ..rule("litter", On::Ground, 0.5, 12.0)
    },
    Rule {
        feet: Some(&TUFTS),
        ..rule("crag", On::Face, 3.0, 12.0)
    },
    Rule {
        feet: Some(&TUFTS),
        ..rule("crag", On::Ground, 1.0, 12.0)
    },
    // Dead grass, on ground that isn't rock and no steeper than `flat`: a little anywhere near,
    // more along the seam where the ground meets the mouth's rock.
    Rule {
        flat: Some(0.87),
        bare: true,
        tags: PLAINS_ROCKY,
        ..rule("deadGrass", On::Ground, 3.0, 15.0)
    },
    Rule {
        flat: Some(0.5),
        bare: true,
        tags: PLAINS_ROCKY,
        ..rule("deadGrass", On::Earth, 24.0, 3.0)
    },
    rule("pebble", On::Floor, 5.0, 20.0),
    rule("stone", On::Floor, 1.5, 18.0),
    Rule {
        tags: FOREST_SWAMP,
        ..rule("twig", On::Floor, 0.7, 12.0)
    },
    rule("crag", On::Wall, 3.0, 8.0),
    rule("crag", On::Ceiling, 0.5, 6.0),
    Rule {
        tags: &["plains", "forest"],
        flank: true,
        ..rule("bush", On::Earth, 5.0, 12.0)
    },
    Rule {
        tags: &["forest"],
        flank: true,
        ..rule("fern", On::Earth, 7.0, 12.0)
    },
    Rule {
        tags: &["swamp"],
        flank: true,
        ..rule("swampFern", On::Earth, 5.0, 12.0)
    },
    Rule {
        tags: FOREST_SWAMP,
        vines: Some(Vines::Loops),
        ..rule("vineLoop", On::Upper, 8.0, 5.0)
    },
    Rule {
        tags: FOREST_SWAMP,
        vines: Some(Vines::Side),
        ..rule("vine", On::Upper, 12.0, 5.0)
    },
    Rule {
        tags: FOREST_SWAMP,
        vines: Some(Vines::Corner),
        ..rule("vine", On::Upper, 18.0, 4.0)
    },
];

/// Kinds that hang straight down, whichever way their face looks, and that grow straight up.
const HANGS: [&str; 2] = ["vineLoop", "vine"];
const STANDS: [&str; 3] = ["bush", "fern", "swampFern"];
const SEED: i32 = 0x6d6f_7574;
const PATCH_FT: f64 = 10.0;
const UP: [f64; 3] = [0.0, 1.0, 0.0];
const DOWN: [f64; 3] = [0.0, -1.0, 0.0];

/// JS's Math.round.
fn js_round(v: f64) -> i32 {
    (v + 0.5).floor() as i64 as i32
}

/// An entrance as the rules read it: the entrance, which way its vines go, the side they grow
/// down, the side its plants grow by (0 for none), and its right along the ground.
struct Near<'a> {
    e: &'a CaveEntrance,
    vines: Vines,
    side: f64,
    flank: f64,
    right: [f64; 2],
}

fn nearest<'a>(entrances: &'a [CaveEntrance], p: [f64; 3]) -> Option<Near<'a>> {
    let mut best: Option<(&CaveEntrance, f64)> = None;
    for e in entrances {
        let d = (e.mouth[0] - p[0]).hypot(e.mouth[2] - p[2]);
        if best.is_none_or(|(_, b)| d < b) {
            best = Some((e, d));
        }
    }
    let (e, _) = best?;
    let a = e.yaw * PI / 180.0;
    let id = e.id.encode_utf16().fold(0x811c_9dc5_u32 as i32, |h, c| {
        (h ^ i32::from(c)).wrapping_mul(0x0100_0193)
    });
    let roll = |q: i32| hash2(id, q, SEED);
    Some(Near {
        e,
        vines: VINES[((roll(0) * 3.0).floor() as usize).min(2)],
        side: if roll(1) < 0.5 { 1.0 } else { -1.0 },
        flank: if roll(2) < 2.0 / 3.0 {
            if roll(3) < 0.5 { 1.0 } else { -1.0 }
        } else {
            0.0
        },
        right: [a.cos(), -a.sin()],
    })
}

/// Whether vines by `vines` grow on the face at `middle`, facing `normal`, as its nearest
/// entrance's go, from the mouth's upper part: loops along it, or strands down one side, or over
/// its corner.
fn vines_here(vines: Vines, near: Option<&Near<'_>>, middle: [f64; 3], normal: [f64; 3]) -> bool {
    let Some(near) = near.filter(|n| n.vines == vines) else {
        return false;
    };
    let e = near.e;
    // Its upper part: over halfway up the tube, which is as tall as it's wide.
    let up = (middle[1] - e.mouth[1]) / e.width;
    if up < 0.5 || normal[1] > 0.2 {
        return false;
    }
    let across = ((middle[0] - e.mouth[0]) * near.right[0] + (middle[2] - e.mouth[2]) * near.right[1])
        / (e.width / 2.0);
    match vines {
        Vines::Loops => true,
        Vines::Side => across * near.side > 0.3,
        Vines::Corner => across * near.side > 0.4 && up > 0.6,
    }
}

/// Whether `middle` is by the side of its nearest entrance's base that its bushes and ferns grow
/// on, where it has them.
fn flank_here(near: Option<&Near<'_>>, middle: [f64; 3]) -> bool {
    let Some(near) = near.filter(|n| n.flank != 0.0) else {
        return false;
    };
    let e = near.e;
    let across = ((middle[0] - e.mouth[0]) * near.right[0] + (middle[2] - e.mouth[2]) * near.right[1])
        / (e.width / 2.0);
    (middle[1] - e.mouth[1]) / e.width < 0.5 && across * near.flank > 0.4
}

/// The colours of each of a kind's parts, None for those it hasn't, from roll(n), 0 to 1 each.
fn colors_of(kind: &str, roll: impl Fn(i32) -> f64) -> Vec<Option<[f64; 3]>> {
    KINDS[kind]
        .parts
        .iter()
        .enumerate()
        .map(|(p, part)| {
            let p = p as i32;
            let left_out = part.chance.is_some_and(|c| roll(p * 4) >= c);
            (!left_out).then(|| color_in(&part.colors, |q| roll(1 + p * 4 + q)))
        })
        .collect()
}

/// A mesh round a mouth: three numbers a corner, in feet from its tile's northwest corner, and
/// three corners a triangle.
pub struct Faces<'a> {
    pub positions: &'a [f64],
    pub indices: &'a [u32],
}

/// What clutter round a tile's mouths grows from: the ground the mouths cut round, if any, the
/// rock in them, the lip round them (where ground meets rock, continent feet), the cave layout's
/// entrances, the tags of the biome at (x, z), and whether the ground at (x, z) is bare rock.
pub struct Mouths<'a> {
    pub ground: Option<Faces<'a>>,
    pub rock: Faces<'a>,
    pub lips: &'a [[f64; 3]],
    pub entrances: &'a [CaveEntrance],
    pub tags_at: &'a dyn Fn(f64, f64) -> Vec<String>,
    pub rock_at: &'a dyn Fn(f64, f64) -> bool,
}

/// Tile (tx, tz)'s clutter round its mouths.
pub fn mouth_clutter(tx: i64, tz: i64, mouths: &Mouths<'_>) -> Vec<Clutter> {
    let lips = mouths.lips;
    if lips.is_empty() {
        return Vec::new();
    }
    let (ox, oz) = (tx as f64 * TILE_FT, tz as f64 * TILE_FT);
    let from_lip = |p: [f64; 3]| {
        lips.iter()
            .map(|l| (l[0] - p[0]).powi(2) + (l[1] - p[1]).powi(2) + (l[2] - p[2]).powi(2))
            .fold(f64::INFINITY, f64::min)
            .sqrt()
    };
    let reach = RULES.iter().map(|r| r.reach).fold(0.0, f64::max);
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for l in lips {
        for m in 0..3 {
            lo[m] = lo[m].min(l[m] - reach);
            hi[m] = hi[m].max(l[m] + reach);
        }
    }
    let mut out: Vec<Clutter> = Vec::new();
    let mut place = |faces: &Faces<'_>, surface: &dyn Fn([f64; 3]) -> On| {
        let corner = |i: u32| {
            let k = i as usize * 3;
            [
                faces.positions[k] + ox,
                faces.positions[k + 1],
                faces.positions[k + 2] + oz,
            ]
        };
        for t in faces.indices.as_chunks::<3>().0 {
            let [a, b, c] = [corner(t[0]), corner(t[1]), corner(t[2])];
            let middle: [f64; 3] = std::array::from_fn(|m| (a[m] + b[m] + c[m]) / 3.0);
            if (0..3).any(|m| middle[m] < lo[m] || middle[m] > hi[m]) {
                continue;
            }
            let u: [f64; 3] = std::array::from_fn(|m| b[m] - a[m]);
            let v: [f64; 3] = std::array::from_fn(|m| c[m] - a[m]);
            let cross = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let area = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt() / 2.0;
            if area == 0.0 {
                continue;
            }
            let normal = cross.map(|n| n / (2.0 * area));
            let near = from_lip(middle);
            if near > reach {
                continue;
            }
            let on = surface(normal);
            let entrance = nearest(mouths.entrances, middle);
            let tags = (mouths.tags_at)(middle[0], middle[2]);
            let (qi, qj) = (
                js_round(middle[0] * 8.0),
                js_round(middle[2] * 8.0) ^ js_round(middle[1] * 8.0 * 4099.0),
            );
            for (r, rule) in RULES.iter().enumerate() {
                let r = r as i32;
                if near > rule.reach
                    || (!rule.tags.is_empty() && !rule.tags.iter().any(|t| tags.iter().any(|o| o == t)))
                {
                    continue;
                }
                if let Some(vines) = rule.vines
                    && !vines_here(vines, entrance.as_ref(), middle, normal)
                {
                    continue;
                }
                if rule.flank && !flank_here(entrance.as_ref(), middle) {
                    continue;
                }
                if rule.flat.is_some_and(|f| normal[1] < f) {
                    continue;
                }
                if rule.bare && (mouths.rock_at)(middle[0], middle[2]) {
                    continue;
                }
                let fits = rule.on == on
                    || (rule.on == On::Upper && matches!(on, On::Wall | On::Ceiling))
                    || (rule.on == On::Earth && matches!(on, On::Ground | On::Face));
                if !fits {
                    continue;
                }
                let fade = (1.0 - near / rule.reach).powi(2);
                let patch = if rule.vines.is_some() || rule.flank {
                    1.0
                } else {
                    let seed = SEED ^ (r + 1).wrapping_mul(0x632b_e5ab);
                    2.0 * (fbm(middle[0], middle[2], seed, PATCH_FT, 2) * 2.5 + 0.5).clamp(0.0, 1.0)
                };
                let per = rule.per * area * fade * patch / 100.0;
                let roll = |m: i32, q: i32| {
                    hash2(
                        qi,
                        qj,
                        SEED ^ (r * 1024 + m * 32 + q + 1).wrapping_mul(0x2545_f491),
                    )
                };
                let count = per.floor() as i32 + i32::from(roll(0, 0) < per % 1.0);
                let spec = &KINDS[rule.kind];
                for m in 0..count {
                    // A point on the face, evenly.
                    let (mut s, mut w) = (roll(m, 1), roll(m, 2));
                    if s + w > 1.0 {
                        (s, w) = (1.0 - s, 1.0 - w);
                    }
                    let at: [f64; 3] = std::array::from_fn(|k| a[k] + u[k] * s + v[k] * w);
                    let scale = spec.size[0] + (spec.size[1] - spec.size[0]) * roll(m, 4);
                    out.push(Clutter {
                        kind: rule.kind,
                        x: at[0],
                        y: at[1],
                        z: at[2],
                        yaw: roll(m, 3) * TAU,
                        scale,
                        normal: if HANGS.contains(&rule.kind) {
                            DOWN
                        } else if STANDS.contains(&rule.kind) {
                            UP
                        } else {
                            normal
                        },
                        colors: colors_of(rule.kind, |q| roll(m, 5 + q)),
                    });
                    let Some(feet) = rule.feet else {
                        continue;
                    };
                    if roll(m, 20) >= feet.share
                        || normal[1] < feet.flat
                        || !feet.tags.iter().any(|t| tags.iter().any(|o| o == t))
                        || (mouths.rock_at)(at[0], at[2])
                    {
                        continue;
                    }
                    let tuft = &KINDS[feet.kind];
                    for f in 0..(roll(m, 21) * feet.most).ceil() as i32 {
                        let turn = roll(m, 22 + f) * TAU;
                        let reach = scale * (0.45 + 0.35 * roll(m, 26 + f));
                        let (dx, dz) = (turn.cos() * reach, turn.sin() * reach);
                        out.push(Clutter {
                            kind: feet.kind,
                            x: at[0] + dx,
                            y: at[1] - (normal[0] * dx + normal[2] * dz) / normal[1],
                            z: at[2] + dz,
                            yaw: turn * 3.0,
                            scale: tuft.size[0] + (tuft.size[1] - tuft.size[0]) * roll(m, 30 + f),
                            normal: UP,
                            colors: colors_of(feet.kind, |q| roll(m, 34 + f * 8 + q)),
                        });
                    }
                }
            }
        }
    };
    if let Some(ground) = &mouths.ground {
        place(ground, &|n| if n[1] > 0.75 { On::Ground } else { On::Face });
    }
    place(&mouths.rock, &|n| {
        if n[1] > 0.6 {
            On::Floor
        } else if n[1] < -0.5 {
            On::Ceiling
        } else {
            On::Wall
        }
    });
    out
}
