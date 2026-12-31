//! Waterfalls: falls of every shape and height, their lips, pools, mist and rapids. The water is
//! kept as it was tuned, read from `waterfalls.json` with the rock each fall had. The rock is
//! dressed to the style guide: weathered rock, moss along the dry ends of a fall's lip and on its
//! high stones, dark wet boulders round its pool. Step cascades are new: low steps across a river,
//! in 8 ft sections and 24 ft wide stretches of uneven chutes, mixed along a row to its width.

use crate::kit::*;
use serde_json::{Map, Value, json};

const OLD: &str = include_str!("waterfalls.json");

const WATER: Paint = Paint::Fixed("#4f7f8f");
const FOAM: Paint = Paint::Fixed("#eef3f2");
const ROCK: Paint = Paint::Fixed("#6f6a62");
const MOUTH: Paint = Paint::Fixed("#1c1f21");
const WET: Paint = Paint::Fixed("#55514b");

pub fn build() -> Vec<Made> {
    let old: Map<String, Value> = serde_json::from_str(OLD).expect("waterfalls.json parses");
    let mut all: Vec<Made> = old.iter().map(|(name, o)| fall(name, o)).collect();
    all.extend(step_cascades());
    all
}

/// The drops step cascades are made for, feet.
pub const STEPS: [u8; 3] = [2, 4, 6];
/// How many variants each step cascade has, to alternate along a row.
pub const VARIANTS: usize = 3;
/// How wide a step cascade's section is, and how far apart its sections repeat, feet.
pub const SECTION_FT: f64 = 8.0;

/// How wide a wide step cascade is: three sections.
pub const WIDE_FT: f64 = 24.0;
/// The most a stone on a step cascade's top lip stands over the water above it, feet. The river
/// tool scales a fall by its water, so stones may stand clear.
const STONE_OVER_FT: f64 = 0.9;

/// Every step cascade, a variant set of sections and one of wide stretches for each drop.
fn step_cascades() -> Vec<Made> {
    let mut all = vec![];
    for &h in &STEPS {
        let h = f64::from(h);
        let narrow = set("waterfalls", &format!("step cascade {h} ft"), VARIANTS, |r, _| {
            step_cascade(h, r)
        });
        let wide = set(
            "waterfalls",
            &format!("wide step cascade {h} ft"),
            VARIANTS,
            |r, _| wide_step_cascade(h, r),
        );
        all.extend(narrow.into_iter().map(|m| stepped(m, SECTION_FT)));
        all.extend(wide.into_iter().map(|m| stepped(m, WIDE_FT)));
    }
    all
}

/// A step cascade `wide` feet across, as a row lays them side by side.
fn stepped(m: Made, wide: f64) -> Made {
    let pieces = m.pieces.into_iter().map(Piece::each).collect();
    made(&m.name, pieces)
        .first(&[WATER, FOAM, ROCK])
        .see_through()
        .walk_through()
        .repeating([wide, 0.0, 0.0])
        .tagged(&["water", "waterfall", "step"])
}

/// A stone about `big` feet across, of a shape and size picked by `r`: a rounded boulder, a
/// tilted block or slab, a sharp wedge, a squat point or a smooth flat river stone, from half to
/// nearly twice `big`, leaning a little. Its middle's at `at`.
fn stone(r: &mut Steady, big: f64, at: [f64; 3], paint: Paint) -> Piece {
    let k = big * r.next(0.5, 1.8);
    let lean = [r.next(0.0, 360.0), r.next(-18.0, 18.0), r.next(-18.0, 18.0)];
    let shape = r.next(0.0, 5.0) as u8;
    let piece = match shape {
        0 => dodecahedron(
            [k * r.next(1.0, 1.6), k * r.next(0.6, 1.1), k * r.next(0.9, 1.4)],
            at,
            paint,
        ),
        1 => cuboid(
            [k * r.next(1.0, 1.8), k * r.next(0.35, 0.8), k * r.next(0.8, 1.4)],
            at,
            paint,
        ),
        2 => wedge(
            [k * r.next(0.9, 1.5), k * r.next(0.6, 1.1), k * r.next(0.9, 1.5)],
            at,
            paint,
        ),
        3 => pyramid(
            [k * r.next(1.0, 1.5), k * r.next(0.6, 1.0), k * r.next(1.0, 1.5)],
            at,
            paint,
        ),
        _ => sphere(
            [k * r.next(1.1, 1.7), k * r.next(0.4, 0.7), k * r.next(0.9, 1.4)],
            at,
            paint,
        ),
    };
    piece.turned(lean).wearing(Material::Rock, 2.0)
}

/// `p` lowered as far as it takes so its top, however it leans, stands no higher than `top`.
fn under(mut p: Piece, top: f64) -> Piece {
    // How far its box's corners reach up once pitched and rolled.
    let (px, rz) = (p.turn[1].to_radians(), p.turn[2].to_radians());
    let up = [px.cos() * rz.sin(), px.cos() * rz.cos(), px.sin()];
    let reach = (0..3).map(|i| up[i].abs() * p.size[i]).sum::<f64>() * 0.5;
    p.at[1] = p.at[1].min(top - reach);
    p
}

/// A low fall `h` feet high across a stream, one section of it: water sliding over a lip of uneven
/// stones and down a tier or more of broken ledges to a band of foam, with a little spray. A drop
/// of 3 ft or more comes down in tiers, never in one sheer face. Its foot's at its origin on the
/// water below, its front (+z) downstream; the water starts a little upstream of the lip, so it
/// covers where the river's surface steps down.
fn step_cascade(h: f64, r: &mut Steady) -> Vec<Piece> {
    let w = SECTION_FT + 0.6;
    let back = 2.0 + h * 0.4;
    let tiers = if h < 3.0 {
        1
    } else if h < 5.0 {
        2
    } else {
        3
    };
    let d = h / f64::from(tiers);
    // The sheet down its middle, [y, z] from the water above to the water below.
    let mut line = vec![[h + 0.05, -back], [h, -1.0]];
    let mut lips = vec![];
    let mut z = -1.0;
    for t in 0..tiers {
        let top = h - f64::from(t) * d;
        lips.push((top, z));
        line.push([top - d * 0.3, z + 0.35 + d * 0.1]);
        line.push([top - d * 0.75, z + 0.7 + d * 0.2]);
        z += 1.0 + d * 0.3;
        line.push([top - d + 0.04, z]);
        if t + 1 < tiers {
            z += r.next(1.2, 1.9);
            line.push([top - d, z]);
        }
    }
    line.push([0.06, z + 0.4]);
    line.push([0.06, z + 1.4]);
    let foot = z + 1.4;
    let mid_z = (-back + foot) / 2.0;
    let sheet = Piece::new(
        "flowingSurface",
        [w, h + 0.1, foot + back],
        [0.0, h / 2.0, mid_z],
        FOAM,
    )
    .with("surface", json!("whitewater"))
    .with(
        "over",
        json!({"color": 0, "sharp": 0.4, "slow": 0.6, "start": 0.8, "surface": "water"}),
    )
    .with("quicken", json!(2.0))
    .with("ripple", json!(0.12))
    .with("speed", json!(6))
    .with(
        "strips",
        json!([line
            .iter()
            .map(|[y, z]| [0.0, y - h / 2.0, z - mid_z, w])
            .collect::<Vec<_>>()]),
    );
    // The foam band below thins out downstream, eaten away by its own pattern into a ragged edge.
    // Exactly a section wide, so neighbours' foam doesn't double up where they meet.
    let fw = SECTION_FT;
    let foam = Piece::new("flowingSurface", [fw, 0.1, 5.0], [0.0, 0.08, foot + 2.3], FOAM)
        .with("surface", json!("whitewater"))
        .with(
            "over",
            json!({"color": 0, "cover": 0.3, "end": 0.6, "sharp": 0.4, "surface": "water"}),
        )
        .with("ripple", json!(0.3))
        .with("speed", json!(5))
        .with("dissolve", json!({"end": 1.0}))
        .with(
            "strips",
            json!([[[0.0, 0.0, -2.5, fw], [0.0, 0.0, 0.0, fw], [0.0, 0.0, 2.5, fw]]]),
        );
    let spray = Piece::new(
        "cloud",
        [SECTION_FT, d * 0.6 + 0.8, 2.6],
        [0.0, d * 0.3 + 0.4, foot - 0.6],
        FOAM,
    )
    .with("count", json!((6.0 + h * 1.5).round() as u64))
    .with("cycle", json!(2.2))
    .with("motion", json!("spread"))
    .with("opacity", json!(0.25))
    .with("puff", json!("soft"))
    .with("sizes", json!([0.6, 1.5 + d * 0.2]));
    // The rock under the sheet, its top just below the water, stepping down with each tier.
    let mut pieces = vec![sheet, foam, spray];
    for &(top, z) in &lips {
        pieces.push(
            cuboid(
                [SECTION_FT, d + 1.0, 2.2],
                [0.0, top - (d + 1.0) / 2.0 - 0.4, z - 0.9],
                ROCK,
            )
            .wearing(Material::Rock, 2.0),
        );
    }
    let big = (d / 2.0).clamp(0.6, 1.1);
    // Stones along each tier's lip, uneven and spaced at random, poking out of the water as it
    // parts round them; moss on the biggest of the top ones.
    for (t, &(top, z)) in lips.iter().enumerate() {
        let count = if t == 0 { 4 } else { 3 };
        let mut x = -SECTION_FT / 2.0 + r.next(0.3, 1.2);
        for k in 0..count {
            // On a lower tier a stone stands out of the water it parts; on the top one, no higher
            // than the water above.
            let at = [x, top + 0.35, z + r.next(-0.5, 0.2)];
            let rock = under(stone(r, big * 1.3, at, ROCK), h + STONE_OVER_FT);
            if t == 0 && k == 1 {
                let [sx, sy, sz] = rock.size;
                let moss = sphere(
                    [sx * 0.5, 0.25, sz * 0.45],
                    [x, rock.at[1] + sy * 0.4, rock.at[2]],
                    Paint::Moss,
                );
                pieces.push(under(moss, h + STONE_OVER_FT));
            }
            pieces.push(rock);
            x += r.next(1.6, 2.8);
            if x > SECTION_FT / 2.0 - 0.4 {
                break;
            }
        }
    }
    // Wet stones in the foam at its foot.
    for _ in 0..2 {
        let at = [r.next(-3.4, 3.4), 0.3, foot + r.next(0.2, 1.6)];
        pieces.push(under(stone(r, big * 1.6, at, WET), h * 0.8));
    }
    pieces
}

/// A wide step cascade `h` feet high, 24 ft across: the water comes down in four to six chutes of
/// uneven width, each its own way. One's lip sits forward and the next's back; one drops in two
/// steps and its neighbour in three, broken at different heights; now and then a chute is bare
/// rock round a boulder the water parts for. Stones of every shape and size stand between the
/// chutes and along their lips. Its foot's at its origin on the water below, its front (+z)
/// downstream, as a section's is.
fn wide_step_cascade(h: f64, r: &mut Steady) -> Vec<Piece> {
    // Far enough upstream that a lip set back still has a run of flat water before it.
    let back = 3.5 + h * 0.4;
    let half = WIDE_FT / 2.0;
    // The chutes' widths, uneven, filling the width.
    let mut widths = vec![];
    while widths.iter().sum::<f64>() < WIDE_FT - 3.0 {
        widths.push(r.next(3.0, 7.0));
    }
    let sum: f64 = widths.iter().sum();
    widths.iter_mut().for_each(|w| *w *= WIDE_FT / sum);
    let dry = (widths.len() > 4 && r.next(0.0, 1.0) < 0.6)
        .then(|| 1 + r.next(0.0, (widths.len() - 2) as f64) as usize);
    let big = (h / 4.0).clamp(0.6, 1.1);
    let (most, least) = (2.4, 0.8);
    let mut strips = vec![];
    let mut foams = vec![];
    let mut rock = vec![];
    let mut feet = vec![];
    let mut lips = vec![];
    let mut x0 = -half;
    for (c, &cw) in widths.iter().enumerate() {
        let x = x0 + cw / 2.0;
        x0 += cw;
        // How many steps it comes down, none taller than `most`, and where they break.
        let fewest = (h / most).ceil().max(1.0) as usize;
        let tiers = fewest + r.next(0.0, 1.6) as usize;
        let tiers = tiers.min((h / least).floor().max(1.0) as usize).max(fewest);
        let shares: Vec<f64> = (0..tiers).map(|_| r.next(0.6, 1.4)).collect();
        let total: f64 = shares.iter().sum();
        let mut z = -1.0 + r.next(-1.5, 1.5);
        let mut line = vec![[x, h + 0.05, -back, cw + 0.4], [x, h, z, cw + 0.4]];
        let mut top = h;
        for (t, share) in shares.iter().enumerate() {
            let d = h * share / total;
            rock.push((c, x, cw, top, d, z));
            lips.push((x, cw, top, z, t == 0));
            line.push([x, top - d * 0.3, z + 0.35 + d * 0.1, cw + 0.4]);
            line.push([x, top - d * 0.75, z + 0.7 + d * 0.2, cw + 0.4]);
            z += 1.0 + d * 0.3;
            top -= d;
            line.push([x, top + 0.04, z, cw + 0.4]);
            if t + 1 < tiers {
                z += r.next(0.8, 2.0);
                line.push([x, top, z, cw + 0.4]);
            }
        }
        line.push([x, 0.06, z + 0.4, cw + 0.4]);
        line.push([x, 0.06, z + 1.4, cw + 0.4]);
        let foot = z + 1.4;
        feet.push(foot);
        if dry == Some(c) {
            continue;
        }
        strips.push(line);
        let long = r.next(3.5, 6.5);
        foams.push(vec![
            [x, 0.0, foot - 0.6, cw],
            [x, 0.0, foot + long * 0.4, cw],
            [x, 0.0, foot + long, cw],
        ]);
    }
    let foot = feet.iter().sum::<f64>() / feet.len() as f64;
    let last = feet.iter().copied().fold(0.0, f64::max);
    // Strips are kept from their piece's middle.
    let from = |all: &[Vec<[f64; 4]>], o: [f64; 2]| -> Vec<Vec<[f64; 4]>> {
        all.iter()
            .map(|l| l.iter().map(|&[x, y, z, w]| [x, y - o[0], z - o[1], w]).collect())
            .collect()
    };
    let mid = [h / 2.0, (last - back) / 2.0];
    let strips = from(&strips, mid);
    let foams = from(&foams, [0.0, last + 1.0]);
    let sheet = Piece::new(
        "flowingSurface",
        [WIDE_FT, h + 0.1, last + back],
        [0.0, mid[0], mid[1]],
        FOAM,
    )
    .with("surface", json!("whitewater"))
    .with(
        "over",
        json!({"color": 0, "sharp": 0.4, "slow": 0.6, "start": 0.8, "surface": "water"}),
    )
    .with("quicken", json!(2.0))
    .with("ripple", json!(0.12))
    .with("speed", json!(6))
    .with("strips", json!(strips));
    let foam = Piece::new(
        "flowingSurface",
        [WIDE_FT, 0.1, 8.0],
        [0.0, 0.08, last + 1.0],
        FOAM,
    )
    .with("surface", json!("whitewater"))
    .with(
        "over",
        json!({"color": 0, "cover": 0.3, "end": 0.6, "sharp": 0.4, "surface": "water"}),
    )
    .with("ripple", json!(0.3))
    .with("speed", json!(5))
    .with("dissolve", json!({"end": 1.0}))
    .with("strips", json!(foams));
    let spray = Piece::new(
        "cloud",
        [WIDE_FT, h * 0.4 + 0.8, 3.0],
        [0.0, h * 0.2 + 0.4, foot - 0.6],
        FOAM,
    )
    .with("count", json!((12.0 + h * 3.0).round() as u64))
    .with("cycle", json!(2.2))
    .with("motion", json!("spread"))
    .with("opacity", json!(0.25))
    .with("puff", json!("soft"))
    .with("sizes", json!([0.6, 1.5 + h * 0.1]));
    let mut pieces = vec![sheet, foam, spray];
    // The rock under each chute's sheet, its top just below the water, stepping down with each tier.
    for &(c, x, cw, top, d, z) in &rock {
        if dry == Some(c) {
            continue;
        }
        pieces.push(
            cuboid(
                [cw + 0.2, d + 1.0, 2.2],
                [x, top - (d + 1.0) / 2.0 - 0.4, z - 0.9],
                ROCK,
            )
            .wearing(Material::Rock, 2.0),
        );
    }
    // The dry chute's rocks, stepping down its tiers, the water parting round them.
    if let Some(c) = dry {
        for &(_, x, cw, top, d, z) in rock.iter().filter(|t| t.0 == c) {
            for side in [-1.0, 1.0] {
                let at = [x + side * cw * r.next(0.1, 0.3), top - d * 0.6, z - 0.8];
                pieces.push(under(stone(r, cw * 0.5, at, ROCK), h + STONE_OVER_FT));
            }
        }
    }
    // A stone standing where each pair of chutes meet, at the higher one's lip.
    let mut x0 = -half;
    for (c, cw) in widths.iter().enumerate().take(widths.len() - 1) {
        x0 += cw;
        let z = lips
            .iter()
            .filter(|l| l.4)
            .map(|l| l.3)
            .take(c + 2)
            .skip(c)
            .fold(f64::MAX, f64::min);
        let at = [x0 + r.next(-0.4, 0.4), h + 0.1, z + r.next(-0.3, 0.5)];
        pieces.push(under(stone(r, big * 1.5, at, ROCK), h + STONE_OVER_FT));
    }
    // Wet stones in the foam, then stones along the lips while there's room, moss on one.
    for _ in 0..3 {
        let at = [r.next(-half + 1.0, half - 1.0), 0.3, foot + r.next(0.0, 2.5)];
        pieces.push(under(stone(r, big * 1.6, at, WET), h * 0.8));
    }
    let mut mossed = false;
    while pieces.len() < MOST_PIECES - 1 {
        let &(x, cw, top, z, first) = &lips[r.next(0.0, lips.len() as f64) as usize];
        let at = [x + r.next(-cw / 2.0, cw / 2.0), top + 0.35, z + r.next(-0.5, 0.2)];
        let rock = under(
            stone(r, big * (if first { 1.2 } else { 0.9 }), at, ROCK),
            h + STONE_OVER_FT,
        );
        if first && !mossed {
            mossed = true;
            let [sx, sy, sz] = rock.size;
            pieces.push(under(
                sphere(
                    [sx * 0.5, 0.25, sz * 0.45],
                    [rock.at[0], rock.at[1] + sy * 0.4, rock.at[2]],
                    Paint::Moss,
                ),
                h + STONE_OVER_FT,
            ));
        }
        pieces.push(rock);
    }
    pieces.truncate(MOST_PIECES);
    pieces
}

/// A piece type from the old file, as the kit names it.
fn kind(t: &str) -> &'static str {
    match t {
        "flowingSurface" => "flowingSurface",
        "cloud" => "cloud",
        "sphere" => "sphere",
        "box" => "box",
        "dodecahedron" => "dodecahedron",
        _ => panic!("no piece type {t}"),
    }
}

fn three(v: &[Value]) -> [f64; 3] {
    [0, 1, 2].map(|i| v[i].as_f64().expect("a number"))
}

/// The old fall `name`: its water as it was, its rock dressed, its palette and flags kept.
fn fall(name: &str, o: &Value) -> Made {
    let h = o["height"].as_f64().expect("a height");
    let palette = o["palette"].as_array().expect("a palette");
    let paints: Vec<Paint> = [WATER, FOAM, ROCK, MOUTH][..palette.len()].to_vec();
    let water: Vec<Piece> = o["water"]
        .as_array()
        .expect("water")
        .iter()
        .map(|p| {
            let get = |k: &str| p[k].as_array().expect("three numbers").as_slice();
            let mut piece = Piece::new(
                kind(p["type"].as_str().expect("a type")),
                three(get("size")),
                three(get("at")),
                paints[p["color"].as_u64().expect("a colour") as usize],
            )
            .turned(three(get("turn")));
            for (k, v) in p.as_object().expect("a piece") {
                if !["type", "size", "at", "turn", "color"].contains(&k.as_str()) {
                    piece = piece.with(k, v.clone());
                }
            }
            piece
        })
        .collect();
    let mut rocks: Vec<Piece> = o["rock"]
        .as_array()
        .expect("rock")
        .iter()
        .map(|r| {
            let r = r.as_array().expect("a rock");
            let size = three(&r[1..4]);
            let every = (size.iter().cloned().fold(0., f64::max) / 6.).clamp(2., 5.);
            Piece::new(kind(r[0].as_str().expect("a type")), size, three(&r[4..7]), ROCK)
                .turned(three(&r[7..10]))
                .wearing(Material::Rock, every)
        })
        .collect();
    let room = 32 - water.len();
    while rocks.len() > room {
        let smallest = (0..rocks.len())
            .min_by(|&a, &b| {
                let v = |p: &Piece| p.size.iter().product::<f64>();
                v(&rocks[a]).total_cmp(&v(&rocks[b]))
            })
            .expect("a rock");
        rocks.remove(smallest);
    }
    let mut extra = vec![];
    let wide = water
        .iter()
        .filter(|p| p.kind == "flowingSurface")
        .map(|p| p.size[0])
        .fold(0., f64::max);
    for r in &rocks {
        let top = r.at[1] + r.size[1] / 2.;
        if r.kind == "box" && top >= 0.75 * h && r.size[0] > wide + 0.8 {
            let end = (r.size[0] - wide) / 2.;
            for s in [-1., 1.] {
                extra.push(
                    cuboid(
                        [end * 0.9, 0.25, r.size[2] * 0.92],
                        [r.at[0] + s * (r.size[0] / 2. - end * 0.45), top + 0.05, r.at[2]],
                        Paint::Moss,
                    )
                    .turned(r.turn),
                );
            }
        }
    }
    if h > 6. {
        let mut high: Vec<&Piece> = rocks
            .iter()
            .filter(|r| r.kind == "dodecahedron" && r.at[1] + r.size[1] / 2. >= 0.6 * h)
            .collect();
        high.sort_by(|a, b| (b.at[1] + b.size[1] / 2.).total_cmp(&(a.at[1] + a.size[1] / 2.)));
        for r in high.into_iter().take(2) {
            let top = r.at[1] + r.size[1] / 2.;
            extra.push(sphere(
                [r.size[0] * 0.6, 0.3, r.size[2] * 0.6],
                [r.at[0], top - 0.1, r.at[2]],
                Paint::Moss,
            ));
        }
    }
    let pool = water
        .iter()
        .find(|p| p.kind == "flowingSurface" && p.at[1] < 1.5 && p.fields.contains_key("patch"));
    if let (Some(pool), true) = (pool, h > 6.) {
        let radius = pool.fields["patch"]["radius"]
            .as_f64()
            .unwrap_or(pool.size[0] / 2.);
        for (k, (a, share)) in [(15., 1.), (165., 0.75), (200., 0.85), (340., 0.6)]
            .into_iter()
            .enumerate()
        {
            let (sa, ca) = f64::to_radians(a).sin_cos();
            let s = (radius * 0.4 * share).clamp(0.9, 6.);
            let [x, z] = [pool.at[0] + ca * radius * 0.95, pool.at[2] + sa * radius * 0.95];
            extra.push(
                dodecahedron([s, s * 0.7, s * 0.9], [x, s * 0.2, z], WET)
                    .turned([a, 0., 0.])
                    .wearing(Material::Rock, 2.),
            );
            if k == 0 {
                extra.push(sphere([s * 0.6, 0.25, s * 0.55], [x, s * 0.53, z], Paint::Moss));
            }
        }
    }
    let mut pieces = water;
    pieces.extend(rocks);
    let room = 32 - pieces.len();
    pieces.extend(extra.into_iter().take(room));
    let mut m = made(name, pieces).first(&paints);
    for (k, v) in o["fields"].as_object().expect("fields") {
        m = m.with(k, v.clone());
    }
    let drawn = m.definition().expect("a definition");
    let mut kept = palette.clone();
    kept.extend(
        drawn["palette"].as_array().expect("a palette")[palette.len()..]
            .iter()
            .cloned(),
    );
    m.with("palette", Value::Array(kept))
}
