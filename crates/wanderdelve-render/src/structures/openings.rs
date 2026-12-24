//! How openings look, as their styles say (the old client's `headFill`, `frameFaces`, `windowFaces`,
//! `portcullisFaces` and `leafFaces`): an arched head's wall filling its corners over its curve; a
//! frame round it, square, broken as a ruin's, or a colonnade's columns under a lintel; a window's
//! mullions, lattice or shutters; a raised portcullis; and the leaves of its doors.

use serde_json::Value;
use wanderdelve_ground::{PlanEdge, Structure, StructureFloor, StructureOpening, StructureWall};

use crate::structures::faces::Faces;
use crate::structures::pieces::{Head, along, head_at, head_curve, head_span, out_of_head, wall_piece};
use crate::structures::shapes::prism;
use crate::structures::themes::{Style, is_door, is_window};
use crate::structures::walls::Line;

const EPS: f64 = 1e-9;
/// How far trim stands out from a wall's face.
pub const PROUD_FT: f64 = 0.3;
/// How wide a frame is round an opening, and how far it reaches into it.
pub const FRAME_FT: f64 = 0.6;
const LINING_FT: f64 = 0.05;
/// A colonnade's columns' sides, and their radius at most.
const COLUMN_SIDES: usize = 10;
const COLUMN_FT: f64 = 0.7;
/// How wide a mullion or transom is, about how wide each light between mullions is, and how tall a
/// window is past which it gets a transom too.
const MULLION_FT: f64 = 0.35;
const LIGHT_FT: f64 = 2.0;
const TRANSOM_OVER_FT: f64 = 5.0;
/// A lattice's squares, and its laths' width.
const LATTICE_FT: f64 = 0.5;
const LATH_FT: f64 = 0.12;
/// How thick a shutter is.
const SHUTTER_FT: f64 = 0.2;
/// What a door's leaf wears when its theme's trim gives nothing, and an iron-bound one's bands
/// and a portcullis.
const LEAF_SURFACE: &str = "woodgrain";
const BAND_SURFACE: &str = "ironPlate";
/// How far toward white a leaf's colour is from its trim's, so it stands out from its frame.
const LEAF_LIFT: f64 = 0.18;
/// How thick a door's leaf is.
const LEAF_FT: f64 = 0.3;
/// How tall a leaf's battens and bands are, and how far they stand off it.
const BATTEN_FT: f64 = 0.4;
const BATTEN_OUT_FT: f64 = 0.1;
/// How far a raised portcullis hangs below its head's sides, and its bars' thickness and spacing.
const PORTCULLIS_FT: f64 = 1.5;
const PORTCULLIS_BAR_FT: f64 = 0.15;
const PORTCULLIS_GRID_FT: f64 = 1.0;

/// A number from 0 to 1 that's the same for the same `v`.
fn hashed(v: f64) -> f64 {
    let x = (v * 12.9898).sin() * 43758.5453;
    x - x.floor()
}

/// The height opening `o`'s sill is at, from the top of the floor it's from.
pub fn opening_low(structure: &Structure, floor: &StructureFloor, o: &StructureOpening) -> f64 {
    let base = structure
        .floors
        .iter()
        .find(|f| !o.floor.is_empty() && f.id == o.floor)
        .map_or(floor.y, |f| f.y);
    base + o.sill
}

/// The curve under opening `o`'s head as its style has it.
pub fn curve_of(style: &Style, o: &StructureOpening, low: f64) -> Option<Head> {
    head_curve(&style.head, o.along, o.along + o.width, low + o.height, o.height)
}

/// The wall filling an arched opening's corners over its curve, on each side of its crown, its
/// sides wearing `left` and `right` and its edges `rest`.
pub fn head_fill(
    faces: &mut Faces,
    line: &Line,
    curve: &Head,
    (a, b): (f64, f64),
    high: f64,
    half: f64,
    [left, right, rest]: [&Value; 3],
) {
    let crown = curve.crown;
    let sides = [
        curve.points[..=crown]
            .iter()
            .copied()
            .chain([[a, high]])
            .collect::<Vec<_>>(),
        curve.points[crown..]
            .iter()
            .copied()
            .chain([[b, high]])
            .collect::<Vec<_>>(),
    ];
    for ring in sides {
        let n = ring.len();
        wall_piece(faces, line, &ring, (half, -half), left, right, rest, &|k| {
            k < n - 2
        });
    }
}

/// What dressing opening `o` in `wall` needs: its structure, floor and wall, the wall's line and
/// half its thickness, and its top.
pub struct InWall<'a> {
    pub structure: &'a Structure,
    pub floor: &'a StructureFloor,
    pub wall: &'a StructureWall,
    pub line: &'a Line,
    pub half: f64,
    pub top: f64,
}

/// The frame round opening `o`, as its style says: none; square, a jamb up each side and a head
/// over, with a foot under a window; broken, a ruin's, the same with its pieces snapped off short,
/// the same way every time; or columns, a round column at each side under a lintel. In the style's
/// surface, or else the theme's trim's.
pub fn frame_faces(faces: &mut Faces, w: &InWall<'_>, o: &StructureOpening, style: &Style, trim: &Value) {
    let kind = style.frame.as_str();
    if kind.is_empty() || kind == "none" {
        return;
    }
    let surface = style.surface.as_ref().unwrap_or(trim);
    let line = w.line;
    let low = opening_low(w.structure, w.floor, o);
    let high = low + o.height;
    let (a, b) = (o.along, o.along + o.width);
    let (f0, f1) = (-(w.half + PROUD_FT / 2.0), w.half + PROUD_FT / 2.0);
    let head = w.top.min(high + FRAME_FT);
    let has_head = head > high;
    // An arched head's frame is a band round its curve instead, and the sides stop where it springs.
    let curve = curve_of(style, o, low);
    let rise = curve.as_ref().map_or(high, |c| c.spring);
    let band = |faces: &mut Faces, up_to: f64| {
        let Some(curve) = &curve else {
            return;
        };
        let count = ((curve.points.len() as f64 * up_to).round() as usize).max(2);
        let points = &curve.points[..count.min(curve.points.len())];
        let outs = out_of_head(points);
        let inner = points
            .iter()
            .zip(&outs)
            .map(|([s, y], [os, oy])| [s - os * LINING_FT, y - oy * LINING_FT]);
        let outer: Vec<[f64; 2]> = points
            .iter()
            .zip(&outs)
            .map(|([s, y], [os, oy])| [s + os * FRAME_FT, w.top.min(y + oy * FRAME_FT)])
            .collect();
        let ring: Vec<[f64; 2]> = inner.chain(outer.into_iter().rev()).collect();
        wall_piece(faces, line, &ring, (f1, f0), surface, surface, surface, &|_| true);
    };
    if kind == "columns" {
        let r = COLUMN_FT.min(w.half + PROUD_FT);
        let up = if curve.is_some() {
            rise
        } else if has_head {
            high
        } else {
            w.top
        };
        for (s, there) in [(a + r, a > 0.0), (b - r, b < line.length)] {
            if !there {
                continue;
            }
            let p = line.point_at(s);
            let ring: Vec<[f64; 2]> = (0..COLUMN_SIDES)
                .map(|k| {
                    let t = (k as f64 + 0.5) / COLUMN_SIDES as f64 * std::f64::consts::TAU;
                    [p[0] + t.cos() * r, p[1] + t.sin() * r]
                })
                .collect();
            prism(faces, surface, &[vec![ring]], up, up - low);
        }
        if curve.is_some() {
            band(faces, 1.0);
        } else if has_head {
            let span = ((a - FRAME_FT).max(0.0), (b + FRAME_FT).min(line.length));
            along(
                faces,
                surface,
                line,
                span,
                (f0 - PROUD_FT, f1 + PROUD_FT),
                high,
                head,
            );
        }
        return;
    }
    // A ruin's pieces: each kept to a share of its length, from a hash of where the opening is.
    let broken = kind == "broken";
    let share = |k: f64| {
        if broken {
            0.35 + 0.55 * hashed(o.along * 7.31 + o.width * 3.17 + k)
        } else {
            1.0
        }
    };
    // The head and foot run the width of the frame, over the sides' ends, so its corners meet; and
    // each piece reaches a little into the opening, so it lines it.
    let has_foot = !is_door(&o.kind) && low - FRAME_FT > w.floor.y;
    let (s0, s1) = ((a - FRAME_FT).max(0.0), (b + FRAME_FT).min(line.length));
    let up0 = if has_foot { low + LINING_FT } else { low };
    let up1 = if curve.is_some() {
        rise
    } else if has_head {
        high - LINING_FT
    } else {
        high
    };
    if a > 0.0 {
        along(
            faces,
            surface,
            line,
            (s0, a + LINING_FT),
            (f0, f1),
            up0,
            up0 + (up1 - up0) * share(1.0),
        );
    }
    if b < line.length {
        along(
            faces,
            surface,
            line,
            (b - LINING_FT, s1),
            (f0, f1),
            up0,
            up0 + (up1 - up0) * share(2.0),
        );
    }
    if curve.is_some() {
        if share(3.0) > 0.5 {
            band(faces, if broken { share(4.0) } else { 1.0 });
        }
    } else if has_head && share(3.0) > 0.5 {
        let end = s0 + (s1 - s0) * if broken { share(4.0) } else { 1.0 };
        along(faces, surface, line, (s0, end), (f0, f1), high - LINING_FT, head);
    }
    if has_foot {
        along(
            faces,
            surface,
            line,
            (s0, s1),
            (f0, f1),
            low - FRAME_FT,
            low + LINING_FT,
        );
    }
}

/// What a window's style sets in it: mullions, upright bars between lights about LIGHT_FT wide, and
/// a transom across a tall one; a lattice, a grid of thin laths; and open shutters, a leaf flat on
/// the wall's outside each side, `out_sign` the side that's out (1 left, -1 right, 0 neither). Bars
/// reach up to an arched head's curve. In the style's surface, or else `trim`.
pub fn window_faces(
    faces: &mut Faces,
    w: &InWall<'_>,
    o: &StructureOpening,
    style: &Style,
    trim: &Value,
    out_sign: f64,
) {
    if !is_window(&o.kind) {
        return;
    }
    let bars = style.surface.as_ref().unwrap_or(trim);
    let line = w.line;
    let low = opening_low(w.structure, w.floor, o);
    let high = low + o.height;
    let (a, b) = (o.along, o.along + o.width);
    let curve = curve_of(style, o, low);
    let curve = curve.as_ref();
    if style.mullions {
        let lights = (o.width / LIGHT_FT).round().max(2.0) as usize;
        let deep = w.half * 0.6;
        for k in 1..lights {
            let s = a + o.width * k as f64 / lights as f64;
            let span = (s - MULLION_FT / 2.0, s + MULLION_FT / 2.0);
            along(
                faces,
                bars,
                line,
                span,
                (-deep, deep),
                low,
                head_at(curve, s, high),
            );
        }
        if o.height > TRANSOM_OVER_FT {
            let springs = curve.map_or(high, |c| c.spring);
            let y = low + (o.height * 0.6).min(springs - low - MULLION_FT);
            along(faces, bars, line, (a, b), (-deep, deep), y, y + MULLION_FT);
        }
    }
    if style.lattice {
        let deep = LATH_FT;
        let mut s = a + LATTICE_FT;
        while s < b - EPS {
            let span = (s - LATH_FT / 2.0, s + LATH_FT / 2.0);
            along(
                faces,
                bars,
                line,
                span,
                (-deep, deep),
                low,
                head_at(curve, s, high),
            );
            s += LATTICE_FT;
        }
        let mut y = low + LATTICE_FT;
        while y < high - EPS {
            let (s0, s1) = head_span(curve, a, b, y + LATH_FT / 2.0);
            if s1 - s0 > LATH_FT {
                along(
                    faces,
                    bars,
                    line,
                    (s0, s1),
                    (-deep, deep),
                    y - LATH_FT / 2.0,
                    y + LATH_FT / 2.0,
                );
            }
            y += LATTICE_FT;
        }
    }
    if style.shutters && out_sign != 0.0 {
        // Each leaf half the window wide, as high as its sides, where the wall beside is clear.
        let leaf = o.width / 2.0;
        let top = curve.map_or(high, |c| c.spring);
        let clear = |s0: f64, s1: f64| {
            s0 >= 0.0
                && s1 <= line.length
                && !w.wall.openings.iter().any(|other| {
                    !std::ptr::eq(other, o) && other.along < s1 && other.along + other.width > s0
                })
        };
        let (in0, out1) = (
            out_sign * (w.half + PROUD_FT / 2.0),
            out_sign * (w.half + PROUD_FT / 2.0 + SHUTTER_FT),
        );
        for (s0, s1) in [
            (a - FRAME_FT - leaf, a - FRAME_FT),
            (b + FRAME_FT, b + FRAME_FT + leaf),
        ] {
            if !clear(s0, s1) {
                continue;
            }
            along(faces, trim, line, (s0, s1), (in0, out1), low, top);
            // A batten across it, high and low, standing off it a little.
            let out2 = out1 + out_sign * BATTEN_OUT_FT;
            for y in [low + (top - low) * 0.2, low + (top - low) * 0.8] {
                along(
                    faces,
                    trim,
                    line,
                    (s0 + 0.1, s1 - 0.1),
                    (out1, out2),
                    y - BATTEN_FT / 2.0,
                    y + BATTEN_FT / 2.0,
                );
            }
        }
    }
}

/// A raised portcullis in opening `o`, as its style says: an iron grid in the wall's middle, its
/// bars reaching up into the head and its foot PORTCULLIS_FT below where the head's sides end.
pub fn portcullis_faces(faces: &mut Faces, w: &InWall<'_>, o: &StructureOpening, style: &Style) {
    if !style.portcullis || !is_door(&o.kind) {
        return;
    }
    let iron = Value::from(BAND_SURFACE);
    let line = w.line;
    let low = opening_low(w.structure, w.floor, o);
    let high = low + o.height;
    let (a, b) = (o.along, o.along + o.width);
    let curve = curve_of(style, o, low);
    let curve = curve.as_ref();
    let foot = low.max(curve.map_or(high, |c| c.spring) - PORTCULLIS_FT);
    let t = PORTCULLIS_BAR_FT / 2.0;
    let bars = (o.width / PORTCULLIS_GRID_FT).round().max(1.0) as usize;
    for k in 0..=bars {
        let s = (b - t).min((a + t).max(a + o.width * k as f64 / bars as f64));
        let drop = if k % 2 == 1 { 0.0 } else { 0.3 };
        along(
            faces,
            &iron,
            line,
            (s - t, s + t),
            (-t, t),
            foot - drop,
            head_at(curve, s, high),
        );
    }
    for y in [foot + 0.2, foot + PORTCULLIS_GRID_FT] {
        let (s0, s1) = head_span(curve, a, b, y + t);
        along(faces, &iron, line, (s0, s1), (-t, t), y - t, y + t);
    }
}

/// What a door's leaf wears: its theme's trim a shade lighter, so it stands out from its frame, a
/// preset's own colour lifted, or LEAF_SURFACE for trim it can't read.
pub fn leaf_of(trim: &Value) -> Value {
    let lift = |rgb: [f64; 3]| {
        let byte = |v: f64| ((v + (1.0 - v) * LEAF_LIFT).clamp(0.0, 1.0) * 255.0).round() as u8;
        let [r, g, b] = rgb.map(byte);
        Value::from(format!("#{r:02x}{g:02x}{b:02x}"))
    };
    let preset_color = |name: &str| {
        crate::slabs::pictures::preset_index(name)
            .and_then(|i| crate::slabs::pictures::rgb_of(crate::slabs::pictures::PRESETS[i].1))
    };
    match trim {
        Value::String(name) => match preset_color(name) {
            Some(rgb) => serde_json::json!({"preset": name, "color": lift(rgb)}),
            None => Value::from(LEAF_SURFACE),
        },
        Value::Object(o) => {
            let own = o
                .get("color")
                .and_then(Value::as_str)
                .and_then(crate::slabs::pictures::rgb_of);
            let rgb = own.or_else(|| o.get("preset").and_then(Value::as_str).and_then(preset_color));
            match rgb {
                Some(rgb) => {
                    let mut out = o.clone();
                    out.insert("color".into(), lift(rgb));
                    Value::Object(out)
                }
                None => Value::from(LEAF_SURFACE),
            }
        }
        _ => Value::from(LEAF_SURFACE),
    }
}

/// The leaves of floor `floor`'s doors, as written out on its `doors`, each shaped to its opening's
/// head where it would shut into it: a plank door's with battens across it high and low, an
/// iron-bound one's with iron bands; a double door's are plank. `style_at(w, n)` is the style of
/// the nth opening in wall w.
pub fn leaf_faces(
    faces: &mut Faces,
    structure: &Structure,
    floor: &StructureFloor,
    style_at: &dyn Fn(usize, usize) -> &'static Style,
    trim: &Value,
) {
    let (leaf_surface, band_surface) = (leaf_of(trim), Value::from(BAND_SURFACE));
    let mut seen: Vec<([usize; 2], usize)> = Vec::new();
    for leaf in &floor.doors {
        let Some([wi, n]) = leaf.opening else {
            continue;
        };
        let Some(o) = floor.walls.get(wi).and_then(|w| w.openings.get(n)) else {
            continue;
        };
        let k = match seen.iter_mut().find(|(key, _)| *key == [wi, n]) {
            Some((_, count)) => {
                *count += 1;
                *count - 1
            }
            None => {
                seen.push(([wi, n], 1));
                0
            }
        };
        let style = style_at(wi, n);
        // Where along the opening each point of the leaf would be shut: from its hinge across.
        let from_end = if style.door == "double" {
            k == 1
        } else {
            o.door.as_ref().is_some_and(|d| d.hinge == "end")
        };
        let (a, b) = (o.along, o.along + o.width);
        let (hinge, dir) = if from_end { (b, -1.0) } else { (a, 1.0) };
        let low = opening_low(structure, floor, o);
        let high = low + o.height;
        let curve = curve_of(style, o, low);
        let width = leaf
            .footprint
            .as_ref()
            .and_then(|f| f.rect.first().copied())
            .unwrap_or(o.width);
        let way = [leaf.yaw.cos(), -leaf.yaw.sin()];
        let start = [
            leaf.at[0] - way[0] * width / 2.0,
            leaf.at[1] - way[1] * width / 2.0,
        ];
        let line = Line::along(PlanEdge::new(
            start,
            [start[0] + way[0] * width, start[1] + way[1] * width],
            0.0,
        ));
        let steps = if curve.is_some() { 12 } else { 1 };
        let top: Vec<[f64; 2]> = (0..=steps)
            .map(|i| {
                let s = width - width * i as f64 / steps as f64;
                [s, high.min(head_at(curve.as_ref(), hinge + dir * s, high))]
            })
            .collect();
        let t = LEAF_FT / 2.0;
        let ring: Vec<[f64; 2]> = [[0.0, low], [width, low]]
            .into_iter()
            .chain(top.iter().copied())
            .collect();
        wall_piece(
            faces,
            &line,
            &ring,
            (-t, t),
            &leaf_surface,
            &leaf_surface,
            &leaf_surface,
            &|_| true,
        );
        let iron = style.door == "iron";
        let sides = top.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
        for y in [low + (sides - low) * 0.2, low + (sides - low) * 0.8] {
            for sign in [1.0, -1.0] {
                let (o0, o1) = (sign * (t - 0.01), sign * (t + BATTEN_OUT_FT));
                let (surface, span) = if iron {
                    (&band_surface, (0.0, width))
                } else {
                    (&leaf_surface, (0.1, width - 0.1))
                };
                along(
                    faces,
                    surface,
                    &line,
                    span,
                    (o0, o1),
                    y - BATTEN_FT / 2.0,
                    y + BATTEN_FT / 2.0,
                );
            }
        }
    }
}
