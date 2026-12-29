//! Marks a structure's themes scatter over its walls, floors and ceilings (the old client's
//! `world/structures/scatter.js`, and `markFaces` and `markedFaces` in `render/wallMarks.js` and
//! `render/structureMeshes.js`): cracks, damp, soot, cobwebs and the rest, a few to each 100 sq ft
//! as a theme's densities say. They're worked out from the structure's id and where each surface
//! is, so a structure always comes out the same. Each is one of SCATTER_LOOKS looks painted for its
//! kind (`mark_pixels.rs`) and stretched to its size, and is drawn as its own surface, a mark's.
//! Windows' glass is drawn as marks are, in three looks of its own repeated across each pane.

use std::sync::Arc;

use serde_json::{Value, json};
use wanderdelve_ground::{
    Structure, StructureFloor, StructureMark, StructureWall, outline_points, wall_height,
};

use crate::objects::images::Image;
use crate::structures::cuts::cuts_in;

use crate::structures::faces::Faces;
use crate::structures::mark_pixels::{MarkSpec, Pixels, mark_colours, mark_pixels};
use crate::structures::openings::opening_low;
use crate::structures::themes::Theme;
use crate::structures::walls::{Line, WallContext, in_polygon, rooms_of, theme_at};

/// How many looks each kind of mark has.
pub const SCATTER_LOOKS: usize = 4;
/// Densities are per 100 sq ft.
const PER_FT2: f64 = 1.0 / 100.0;
/// How many places a wall's mark tries before it's left out.
const TRIES: usize = 4;
/// How far a mark stands off what it's on, so it never fights it.
const LIFT_FT: f64 = 0.03;
/// Arcs' marks and panes go in runs this long.
const ARC_STEP_FT: f64 = 1.0;
/// Glass: clear, a pale tint; leaded, diamond quarries LEADED_FT wide and half again as tall
/// between dark cames; and stained, pieces of deep colours STAINED_FT square a repeat, between
/// the same.
const GLASS_KINDS: [&str; 3] = ["clear", "leaded", "stained"];
const LEADED_FT: f64 = 0.5;
const STAINED_FT: f64 = 2.0;
const CAME: [u8; 4] = [40, 38, 36, 255];

/// Where a wall's kind of mark sits on it.
#[derive(Clone, Copy, PartialEq)]
enum Sits {
    Foot,
    Top,
    Eye,
    Any,
}

/// A kind of mark on a surface: its own size, [across, up] on a wall and [across, deep] on a floor
/// or ceiling; where it sits on a wall; whether it only goes on a side facing in; and whether it
/// only turns by quarters.
struct Shape {
    kind: &'static str,
    size: [f64; 2],
    sits: Sits,
    inside: bool,
    square: bool,
}

const fn wall(kind: &'static str, size: [f64; 2], sits: Sits, inside: bool) -> Shape {
    Shape {
        kind,
        size,
        sits,
        inside,
        square: false,
    }
}

const fn flat(kind: &'static str, size: [f64; 2], square: bool) -> Shape {
    Shape {
        kind,
        size,
        sits: Sits::Any,
        inside: false,
        square,
    }
}

/// The surfaces marks go on, and each one's kinds.
const SHAPES: [(&str, &[Shape]); 3] = [
    (
        "walls",
        &[
            wall("fresco", [5.0, 3.5], Sits::Eye, true),
            wall("blood", [2.5, 2.5], Sits::Any, false),
            wall("scrawl", [2.5, 1.5], Sits::Eye, false),
            wall("cracks", [3.0, 3.0], Sits::Any, false),
            wall("soot", [3.0, 5.0], Sits::Foot, false),
            wall("damp", [6.0, 2.5], Sits::Foot, false),
            wall("moss", [4.0, 2.0], Sits::Foot, false),
            wall("cobwebs", [2.5, 2.5], Sits::Top, false),
            wall("seams", [4.0, 3.0], Sits::Any, false),
            wall("runes", [3.0, 1.0], Sits::Eye, false),
            wall("fungus", [3.0, 2.5], Sits::Foot, false),
        ],
    ),
    (
        "floors",
        &[
            flat("cracks", [4.0, 4.0], false),
            flat("stains", [3.0, 3.0], false),
            flat("scorch", [4.0, 4.0], false),
            flat("blood", [3.0, 3.0], false),
            flat("straw", [5.0, 4.0], false),
            flat("seams", [6.0, 5.0], false),
            flat("runes", [4.0, 1.5], false),
            flat("embers", [3.0, 3.0], false),
        ],
    ),
    (
        "ceilings",
        &[
            flat("cracks", [4.0, 4.0], false),
            flat("soot", [5.0, 5.0], false),
            flat("damp", [5.0, 5.0], false),
            flat("cobwebs", [3.0, 3.0], false),
            flat("painted", [8.0, 8.0], true),
            flat("fungus", [4.0, 4.0], false),
        ],
    ),
];

fn shape(surface: &str, kind: &str) -> Option<&'static Shape> {
    SHAPES
        .iter()
        .find(|(s, _)| *s == surface)
        .and_then(|(_, kinds)| kinds.iter().find(|k| k.kind == kind))
}

/// Every look marks and glass can wear, by key: "surface|kind|look", glass's "glass|kind|0", or
/// "glass|kind|1" where it's translucent.
pub fn mark_keys() -> Vec<String> {
    let glass = GLASS_KINDS
        .iter()
        .flat_map(|k| [0, 1].map(|look| format!("glass|{k}|{look}")));
    SHAPES
        .iter()
        .flat_map(|(surface, kinds)| {
            kinds
                .iter()
                .flat_map(move |k| (0..SCATTER_LOOKS).map(move |look| format!("{surface}|{}|{look}", k.kind)))
        })
        .chain(glass)
        .collect()
}

/// A glass's picture, one repeat of it, top row first as a mark's are. Translucent, it's milky and
/// nothing shows through it.
fn glass_pixels(kind: &str, translucent: bool) -> Pixels {
    let (size, pixel): (usize, &dyn Fn(f64, f64) -> [u8; 4]) = match kind {
        "leaded" => (32, &|u, v| {
            if (u - v).abs().min((u + v - 1.0).abs()) < 0.05 {
                CAME
            } else {
                [190, 214, 222, 110]
            }
        }),
        "stained" => (128, &stained_pixel),
        _ => (4, &|_, _| [0x9f, 0xc6, 0xe0, 89]),
    };
    let mut rgba = Vec::with_capacity(size * size * 4);
    for y in (0..size).rev() {
        for x in 0..size {
            let seen = pixel((x as f64 + 0.5) / size as f64, (y as f64 + 0.5) / size as f64);
            rgba.extend(if translucent { milky(seen) } else { seen });
        }
    }
    Pixels {
        w: size,
        h: size,
        rgba,
    }
}

/// See-through glass's color as translucent glass has it: paler the more you'd see through it.
fn milky([r, g, b, a]: [u8; 4]) -> [u8; 4] {
    let pale = (255.0 - f64::from(a)) / 255.0 * 0.6;
    let toward = |c: u8, milk: f64| (f64::from(c) + (milk - f64::from(c)) * pale).round() as u8;
    [toward(r, 232.0), toward(g, 236.0), toward(b, 232.0), 255]
}

/// Stained glass: the nearest of a few seeds, wrapping round the tile, picks each piece's colour,
/// with a came where two pieces are about as near.
fn stained_pixel(u: f64, v: f64) -> [u8; 4] {
    const COLOURS: [[u8; 3]; 7] = [
        [150, 24, 32],
        [26, 52, 150],
        [196, 150, 30],
        [30, 110, 52],
        [104, 34, 120],
        [200, 90, 26],
        [40, 120, 160],
    ];
    let wrap = |a: f64, b: f64| (a - b).abs().min(1.0 - (a - b).abs());
    let mut d: Vec<(f64, usize)> = (0..14)
        .map(|k| {
            let f = k as f64;
            let su = ((f * 91.7).sin() * 0.5 + 0.5) % 1.0;
            let sv = ((f * 37.3 + 1.0).sin() * 0.5 + 0.5) % 1.0;
            (wrap(u, su).hypot(wrap(v, sv)), k)
        })
        .collect();
    d.sort_by(|p, q| p.0.total_cmp(&q.0));
    if d[1].0 - d[0].0 < 0.018 {
        return CAME;
    }
    let [r, g, b] = COLOURS[d[0].1 % COLOURS.len()];
    [r, g, b, 215]
}

/// The pane of opening `o`, of glass of `kind`, down a wall's middle, across [s0, s1, y0, y1] of it,
/// drawn facing both ways.
pub fn glass_faces(
    faces: &mut Faces,
    line: &Line,
    arc: bool,
    kind: &str,
    o: &wanderdelve_ground::StructureOpening,
    [s0, s1, y0, y1]: [f64; 4],
) {
    let kind = if GLASS_KINDS.contains(&kind) {
        kind
    } else {
        "clear"
    };
    let mut surface = json!({ "mark": format!("glass|{kind}|{}", u8::from(o.translucent)) });
    if let Some(color) = o.shines.as_ref().filter(|_| o.translucent) {
        surface["shines"] = json!(color);
    }
    // One repeat of its picture, [across, up] in feet.
    let tile = match kind {
        "leaded" => [LEADED_FT, LEADED_FT * 1.5],
        "stained" => [STAINED_FT, STAINED_FT],
        _ => [1.0, 1.0],
    };
    let steps = if arc {
        ((s1 - s0) / ARC_STEP_FT).ceil().max(1.0) as usize
    } else {
        1
    };
    for n in 0..steps {
        let a = s0 + (s1 - s0) * n as f64 / steps as f64;
        let b = s0 + (s1 - s0) * (n + 1) as f64 / steps as f64;
        let (p, q) = (line.point_at(a), line.point_at(b));
        let [wx, wz] = line.way_at((a + b) / 2.0);
        let corners = [
            [p[0], y0, p[1]],
            [q[0], y0, q[1]],
            [q[0], y1, q[1]],
            [p[0], y1, p[1]],
        ];
        let flat = [[a, y0], [b, y0], [b, y1], [a, y1]].map(|[s, y]| [s / tile[0], y / tile[1]]);
        for sign in [1.0, -1.0] {
            faces.quad(&surface, corners, flat, [wz * sign, 0.0, -wx * sign]);
        }
    }
}

/// A look's pixels, its key as `mark_keys` gives it: painted for its kind at its kind's own size.
pub fn look_pixels(key: &str) -> Option<Pixels> {
    let mut parts = key.split('|');
    let (surface, kind, look) = (parts.next()?, parts.next()?, parts.next()?.parse::<f64>().ok()?);
    if surface == "glass" {
        return Some(glass_pixels(kind, look > 0.0));
    }
    let size = shape(surface, kind)?.size;
    let spec = MarkSpec {
        kind: kind.into(),
        side: surface.into(),
        along: look,
        up: 0.0,
        width: size[0],
        height: size[1],
    };
    Some(mark_pixels(&spec, surface))
}

/// The surface a mark's drawn as: its look's key, and how it glows, if it does.
pub fn mark_surface(surface: &str, kind: &str, look: usize, glow: Option<[f32; 4]>) -> Value {
    let mut v = json!({ "mark": format!("{surface}|{kind}|{look}") });
    if let Some(g) = glow {
        v["glow"] = json!(g);
    }
    v
}

/// How each kind that glows does unless its theme says otherwise: its colour and share.
const GLOWS: [(&str, &str, f64); 4] = [
    ("seams", "#ff6a1a", 0.9),
    ("runes", "#a47cff", 0.8),
    ("fungus", "#3fe0c0", 0.75),
    ("embers", "#ff5a1e", 0.8),
];

/// How a kind of mark glows in `theme`, or by itself where there's none: its colour, linear, and
/// its share, or None where it doesn't.
pub fn mark_glow(theme: Option<&Theme>, kind: &str) -> Option<[f32; 4]> {
    let own = theme.and_then(|t| t.scatter.glow.get(kind));
    let (color, share) = match own {
        Some(g) => (g.color.as_str(), g.share),
        None => GLOWS.iter().find(|g| g.0 == kind).map(|g| (g.1, g.2))?,
    };
    if share <= 0.0 {
        return None;
    }
    let rgb = crate::slabs::pictures::rgb_of(color)?.map(|v| v as f32);
    let [r, g, b] = crate::frame::linear(glam::Vec3::from_array(rgb)).to_array();
    Some([r, g, b, share.min(1.0) as f32])
}

/// How a mark surface glows, or None where it doesn't.
pub fn surface_glow(surface: &Value) -> Option<[f32; 4]> {
    let g = surface.get("glow")?.as_array()?;
    let v: Vec<f32> = g.iter().filter_map(|v| v.as_f64().map(|v| v as f32)).collect();
    (v.len() == 4).then(|| [v[0], v[1], v[2], v[3]])
}

/// The pixels of a mark put on a wall, `surface` the one it's drawn as: its image, found by `image`,
/// in its kind's colours, or a look of its own, its kind's painted for its own place and size. None
/// for any other surface.
pub fn own_pixels(surface: &Value, image: &dyn Fn(&str) -> Option<Arc<Image>>) -> Option<Pixels> {
    let mark: StructureMark = serde_json::from_value(surface.get("own")?.clone()).ok()?;
    if let Some(image) = mark.image.as_deref().and_then(image) {
        let hexes = mark_colours(&mark.kind).into_iter();
        let hexes: Vec<String> = hexes.map(|[r, g, b]| format!("#{r:02x}{g:02x}{b:02x}")).collect();
        let colors: Vec<&str> = hexes.iter().map(String::as_str).collect();
        return Some(Pixels {
            w: image.size(),
            h: image.size(),
            rgba: image.rgba(&colors),
        });
    }
    let spec = MarkSpec {
        kind: mark.kind,
        side: mark.side,
        along: mark.along,
        up: mark.up,
        width: mark.width,
        height: mark.height,
    };
    Some(mark_pixels(&spec, "walls"))
}

/// A mark surface's look's key, or None for any other surface.
pub fn mark_key(surface: &Value) -> Option<&str> {
    surface.get("mark")?.as_str()
}

/// What translucent glass `surface` shines by itself, as linear light, or None where `surface` isn't
/// translucent glass.
pub fn pane_shine(surface: &Value) -> Option<[f32; 3]> {
    let key = mark_key(surface)?;
    if !key.starts_with("glass|") || !key.ends_with("|1") {
        return None;
    }
    let color = surface
        .get("shines")
        .and_then(Value::as_str)
        .and_then(crate::slabs::pictures::rgb_of);
    Some(color.map_or([0.0; 3], |c| {
        crate::frame::linear(glam::Vec3::from_array(c.map(|v| v as f32))).to_array()
    }))
}

/// A steady random from a string: mulberry32, seeded by the string's FNV-1a hash.
pub fn random_from(text: &str) -> impl FnMut() -> f64 + use<> {
    let mut state: u32 = 2_166_136_261;
    for c in text.encode_utf16() {
        state = (state ^ c as u32).wrapping_mul(16_777_619);
    }
    move || {
        state = state.wrapping_add(0x6d2b_79f5);
        let mut t = state;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        (t ^ (t >> 14)) as f64 / 4_294_967_296.0
    }
}

/// How many marks `expected` comes to: its whole part, and one more as often as its fraction says.
fn how_many(expected: f64, random: &mut impl FnMut() -> f64) -> usize {
    expected.floor() as usize + usize::from(random() < expected % 1.0)
}

/// A scattered mark's size: its kind's, made 0.7 to 1.3 times as big, never past `most` across or
/// `tallest` up.
fn sized(shape: &Shape, random: &mut impl FnMut() -> f64, most: f64, tallest: f64) -> [f64; 2] {
    let s = (0.7 + random() * 0.6)
        .min(most / shape.size[0])
        .min(tallest / shape.size[1]);
    [shape.size[0] * s, shape.size[1] * s]
}

fn overlaps(a: [f64; 4], b: [f64; 4]) -> bool {
    a[0] < b[1] && b[0] < a[1] && a[2] < b[3] && b[2] < a[3]
}

/// A point as the old client writes it in a seed: its numbers joined by a comma.
fn written(p: [f64; 2]) -> String {
    format!("{},{}", p[0], p[1])
}

/// A mark on a wall's side, `left` or not, in feet along its line and up from its floor.
#[derive(Debug, Clone, PartialEq)]
pub struct WallMark {
    pub kind: &'static str,
    pub left: bool,
    pub along: f64,
    pub up: f64,
    pub width: f64,
    pub height: f64,
    pub look: usize,
    /// What it was put there as, for one that wasn't scattered: it has a look of its own.
    pub own: Option<StructureMark>,
    /// How it glows, its colour linear and its share, or None.
    pub glow: Option<[f32; 4]>,
}

/// A wall's openings as [s0, s1, y0, y1], from its floor.
fn opening_boxes(structure: &Structure, floor: &StructureFloor, wall: &StructureWall) -> Vec<[f64; 4]> {
    wall.openings
        .iter()
        .map(|o| {
            let y0 = opening_low(structure, floor, o) - floor.y;
            [o.along, o.along + o.width, y0, y0 + o.height]
        })
        .collect()
}

/// The marks on a wall of `cx`'s floor, `line` its line: those put there, and those scattered. One
/// of a kind there isn't is left out.
pub fn wall_marks(cx: &WallContext<'_>, wall: &StructureWall, line: &Line) -> Vec<WallMark> {
    let put = wall.marks.iter().filter(|m| m.width > 0.0 && m.height > 0.0);
    let mut out: Vec<WallMark> = put
        .filter_map(|m| {
            Some(WallMark {
                kind: shape("walls", &m.kind)?.kind,
                left: m.side == "left",
                along: m.along,
                up: m.up,
                width: m.width,
                height: m.height,
                look: 0,
                own: Some(m.clone()),
                glow: mark_glow(None, &m.kind),
            })
        })
        .collect();
    out.extend(wall_scatter(cx, wall, line));
    out
}

/// The marks scattered on a wall of `cx`'s floor, `line` its line: each side's by the theme it
/// wears, the outside's facing out and the floor's in, clear of those put there.
pub fn wall_scatter(cx: &WallContext<'_>, wall: &StructureWall, line: &Line) -> Vec<WallMark> {
    let (structure, floor) = (cx.structure, cx.floor);
    if wall.rail {
        return Vec::new();
    }
    let [left_side, right_side] = cx.sides(wall);
    let length = line.length;
    let height = wall_height(floor, wall);
    let openings = opening_boxes(structure, floor, wall);
    let mut out = Vec::new();
    for (side, there) in [("left", left_side), ("right", right_side)] {
        let (theme, out_there): (&Theme, bool) = (there.theme, there.out);
        let put = wall.marks.iter().filter(|m| m.side == side);
        let mut taken: Vec<[f64; 4]> = put
            .map(|m| [m.along, m.along + m.width, m.up, m.up + m.height])
            .collect();
        for (kind, density) in &theme.scatter.walls.0 {
            let Some(shape) = shape("walls", kind) else {
                continue;
            };
            if *density <= 0.0 || (shape.inside && out_there) {
                continue;
            }
            let seed = format!(
                "{}|{}|{}|{}|{}|{kind}",
                structure.id,
                floor.id,
                written(wall.from),
                written(wall.to),
                side
            );
            let mut random = random_from(&seed);
            for _ in 0..how_many(length * height * density * PER_FT2, &mut random) {
                let look = (random() * SCATTER_LOOKS as f64).floor() as usize;
                let [width, tall] = sized(shape, &mut random, length, height);
                for _ in 0..TRIES {
                    let along = random() * (length - width);
                    let room = height - tall;
                    let up = match shape.sits {
                        Sits::Foot => 0.0,
                        Sits::Top => room,
                        Sits::Eye => room.min(3.0 + random() * 1.5),
                        Sits::Any => random() * room,
                    };
                    let b = [along, along + width, up, up + tall];
                    if openings.iter().chain(&taken).any(|o| overlaps(*o, b)) {
                        continue;
                    }
                    taken.push(b);
                    out.push(WallMark {
                        kind: shape.kind,
                        left: side == "left",
                        along,
                        up,
                        width,
                        height: tall,
                        look,
                        own: None,
                        glow: mark_glow(Some(theme), shape.kind),
                    });
                    break;
                }
            }
        }
    }
    out
}

/// Where a mark shows on its wall: its rectangle less its wall's openings, as rectangles
/// [s0, s1, y0, y1].
pub fn mark_pieces(mark: [f64; 4], openings: &[[f64; 4]]) -> Vec<[f64; 4]> {
    let [s0, s1, y0, y1] = mark;
    let cut: Vec<&[f64; 4]> = openings.iter().filter(|o| overlaps(**o, mark)).collect();
    if cut.is_empty() {
        return vec![mark];
    }
    let between = |lo: f64, hi: f64, edges: Vec<f64>| {
        let mut v: Vec<f64> = [lo, hi]
            .into_iter()
            .chain(edges.into_iter().filter(|e| *e > lo && *e < hi))
            .collect();
        v.sort_by(f64::total_cmp);
        v.dedup();
        v
    };
    let ss = between(s0, s1, cut.iter().flat_map(|o| [o[0], o[1]]).collect());
    let ys = between(y0, y1, cut.iter().flat_map(|o| [o[2], o[3]]).collect());
    let mut out: Vec<[f64; 4]> = Vec::new();
    for i in 1..ss.len() {
        // Each column's kept cells, the runs of them joined.
        let mut run: Option<usize> = None;
        for j in 1..ys.len() {
            let (ms, my) = ((ss[i - 1] + ss[i]) / 2.0, (ys[j - 1] + ys[j]) / 2.0);
            let open = cut
                .iter()
                .any(|o| ms > o[0] && ms < o[1] && my > o[2] && my < o[3]);
            match (open, run) {
                (true, _) => run = None,
                (false, Some(k)) => out[k][3] = ys[j],
                (false, None) => {
                    out.push([ss[i - 1], ss[i], ys[j - 1], ys[j]]);
                    run = Some(out.len() - 1);
                }
            }
        }
    }
    out
}

/// Draws a wall's marks, each piece a quad just off its side, reading the right way round from
/// whichever side it's on.
pub fn wall_mark_faces(
    faces: &mut Faces,
    cx: &WallContext<'_>,
    wall: &StructureWall,
    line: &Line,
    marks: &[WallMark],
) {
    let (structure, floor) = (cx.structure, cx.floor);
    let half = structure.wall_thickness(wall) / 2.0;
    let mut openings = opening_boxes(structure, floor, wall);
    let cuts = cuts_in(cx.holes, line, half);
    openings.extend(cuts.iter().map(|c| [c.from, c.to, c.low, c.high]));
    for mark in marks {
        let sign = if mark.left { 1.0 } else { -1.0 };
        let mut surface = mark_surface("walls", mark.kind, mark.look, mark.glow);
        if let Some(own) = &mark.own {
            surface["own"] = json!(own);
        }
        let u_at = |s: f64| {
            let t = (s - mark.along) / mark.width;
            if mark.left { 1.0 - t } else { t }
        };
        let v_at = |y: f64| (y - mark.up) / mark.height;
        let off = (half + LIFT_FT) * sign;
        let at = |s: f64, y: f64| {
            let p = line.point_at(s);
            let [wx, wz] = line.way_at(s);
            [p[0] + wz * off, floor.y + y, p[1] - wx * off]
        };
        let rect = [
            mark.along,
            mark.along + mark.width,
            mark.up,
            mark.up + mark.height,
        ];
        for [s0, s1, y0, y1] in mark_pieces(rect, &openings) {
            let runs = if wall.arc != 0.0 {
                ((s1 - s0) / ARC_STEP_FT).ceil().max(1.0) as usize
            } else {
                1
            };
            for n in 0..runs {
                let a = s0 + (s1 - s0) * n as f64 / runs as f64;
                let b = s0 + (s1 - s0) * (n + 1) as f64 / runs as f64;
                let [wx, wz] = line.way_at((a + b) / 2.0);
                faces.quad(
                    &surface,
                    [at(a, y0), at(b, y0), at(b, y1), at(a, y1)],
                    [
                        [u_at(a), v_at(y0)],
                        [u_at(b), v_at(y0)],
                        [u_at(b), v_at(y1)],
                        [u_at(a), v_at(y1)],
                    ],
                    [wz * sign, 0.0, -wx * sign],
                );
            }
        }
    }
}

/// A mark on a floor or under a ceiling.
#[derive(Debug, Clone, PartialEq)]
pub struct SlabMark {
    pub kind: &'static str,
    pub surface: &'static str,
    pub look: usize,
    pub at: [f64; 3],
    pub size: [f64; 2],
    pub turn: f64,
    /// How it glows, its colour linear and its share, or None.
    pub glow: Option<[f32; 4]>,
}

/// The corners of a mark's rectangle on a floor: `at` its middle, `size` [across, deep] and `turn`
/// radians.
pub fn corners(at: [f64; 2], size: [f64; 2], turn: f64) -> [[f64; 2]; 4] {
    let (s, c) = turn.sin_cos();
    [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].map(|[u, v]| {
        let (x, z) = (u * size[0] / 2.0, v * size[1] / 2.0);
        [at[0] + x * c - z * s, at[1] + x * s + z * c]
    })
}

/// Something flat: its y, its rings and what's cut from them.
struct Flat {
    y: f64,
    rings: Vec<Vec<[f64; 2]>>,
    holes: Vec<Vec<[f64; 2]>>,
}

impl Flat {
    fn covers(&self, p: [f64; 2]) -> bool {
        self.rings.iter().any(|r| in_polygon(r, p)) && !self.holes.iter().any(|h| in_polygon(h, p))
    }
}

fn to_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dz * dz;
    let l2 = if l2 == 0.0 { 1.0 } else { l2 };
    let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / l2).clamp(0.0, 1.0);
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dz)
}

fn crossing(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    let side = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| {
        ((q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])).signum()
    };
    let sign = |v: f64| if v == 0.0 { 0.0 } else { v };
    sign(side(a, b, c)) * sign(side(a, b, d)) <= 0.0 && sign(side(c, d, a)) * sign(side(c, d, b)) <= 0.0
}

/// Whether a mark's corners lie across any of a floor's walls' runs, hold one, or come nearer one
/// than half its thickness.
fn across_walls(points: &[[f64; 2]; 4], runs: &[([f64; 2], [f64; 2], f64)]) -> bool {
    let sides: Vec<([f64; 2], [f64; 2])> = (0..4).map(|i| (points[i], points[(i + 1) % 4])).collect();
    runs.iter().any(|&(a, b, half)| {
        in_polygon(points, a)
            || sides.iter().any(|&(p, q)| crossing(p, q, a, b))
            || points.iter().any(|&p| to_segment(p, a, b) < half)
            || sides
                .iter()
                .any(|&(p, q)| to_segment(a, p, q) < half || to_segment(b, p, q) < half)
    })
}

/// The marks scattered over a structure's floors and under its ceilings, the lowest underside over
/// each floor there, none lying across a wall or into its thickness. `holes` gives each floor's
/// holes, and `theme_of_floor` its theme.
pub fn slab_scatter(
    structure: &Structure,
    holes: &dyn Fn(&str) -> Vec<Vec<[f64; 2]>>,
    theme_of_floor: &dyn Fn(&str) -> &'static Theme,
) -> Vec<SlabMark> {
    let mut over: Vec<Flat> = structure
        .floors
        .iter()
        .map(|f| Flat {
            y: f.y - structure.floor_thickness(f),
            rings: f.areas.iter().map(|a| outline_points(a)).collect(),
            holes: holes(&f.id),
        })
        .collect();
    for roof in structure
        .roofs
        .iter()
        .filter(|r| r.style == "flat" || r.style == "balcony")
    {
        over.push(Flat {
            y: roof.y,
            rings: vec![outline_points(&roof.outline)],
            holes: Vec::new(),
        });
    }
    let mut out = Vec::new();
    for floor in &structure.floors {
        let rings: Vec<Vec<[f64; 2]>> = floor.areas.iter().map(|a| outline_points(a)).collect();
        if rings.is_empty() {
            continue;
        }
        let slab = Flat {
            y: floor.y,
            rings,
            holes: holes(&floor.id),
        };
        let runs: Vec<([f64; 2], [f64; 2], f64)> = floor
            .walls
            .iter()
            .flat_map(|w| {
                let half = structure.wall_thickness(w) / 2.0;
                if w.arc == 0.0 {
                    return vec![(w.from, w.to, half)];
                }
                let e = wanderdelve_ground::PlanEdge::new(w.from, w.to, w.arc);
                let n = (e.length / 4.0).ceil().max(4.0) as usize;
                (0..n)
                    .map(|k| {
                        (
                            e.point_at(k as f64 / n as f64),
                            e.point_at((k + 1) as f64 / n as f64),
                            half,
                        )
                    })
                    .collect()
            })
            .collect();
        let all = slab.rings.iter().flatten();
        let (mut x0, mut x1, mut z0, mut z1) =
            (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
        for p in all {
            (x0, x1, z0, z1) = (x0.min(p[0]), x1.max(p[0]), z0.min(p[1]), z1.max(p[1]));
        }
        let box_area = (x1 - x0) * (z1 - z0);
        let ceiling_at = |p: [f64; 2]| {
            over.iter()
                .filter(|o| o.y > floor.y + 0.5 && o.covers(p))
                .map(|o| o.y)
                .fold(f64::INFINITY, f64::min)
        };
        let inside = theme_of_floor(&floor.id);
        let rooms = rooms_of(floor, structure.looks);
        let themes: Vec<&Theme> = std::iter::once(inside)
            .chain(rooms.iter().filter_map(|r| r.theme))
            .collect();
        for (surface, kinds) in &SHAPES[1..] {
            for shape in kinds.iter() {
                // Kinds go at their densest theme's rate, and each place keeps them as often as
                // its own theme's density over that.
                let density = |t: &Theme| t.scatter.on(surface).of(shape.kind);
                let most = themes.iter().map(|t| density(t)).fold(0.0, f64::max);
                if most <= 0.0 {
                    continue;
                }
                let mut random =
                    random_from(&format!("{}|{}|{surface}|{}", structure.id, floor.id, shape.kind));
                for _ in 0..how_many(box_area * most * PER_FT2, &mut random) {
                    let look = (random() * SCATTER_LOOKS as f64).floor() as usize;
                    let size = sized(shape, &mut random, f64::INFINITY, f64::INFINITY);
                    let turn = if shape.square {
                        (random() * 2.0).floor() * std::f64::consts::FRAC_PI_2
                    } else {
                        random() * std::f64::consts::TAU
                    };
                    let at = [x0 + random() * (x1 - x0), z0 + random() * (z1 - z0)];
                    let keep = random();
                    let here = theme_at(&rooms, inside, at);
                    if !slab.covers(at) || keep * most >= density(here) {
                        continue;
                    }
                    let points = corners(at, size, turn);
                    if !points.iter().all(|&p| slab.covers(p)) || across_walls(&points, &runs) {
                        continue;
                    }
                    let mut y = floor.y + LIFT_FT;
                    if *surface == "ceilings" {
                        let ys = points.map(ceiling_at);
                        // It lies flat under one slab, so it's left out where its corners are
                        // under different ones, or where there's none.
                        if !ys[0].is_finite() || ys.iter().any(|v| *v != ys[0]) {
                            continue;
                        }
                        y = ys[0] - LIFT_FT;
                    }
                    out.push(SlabMark {
                        kind: shape.kind,
                        surface,
                        look,
                        at: [at[0], y, at[1]],
                        size,
                        turn,
                        glow: mark_glow(Some(here), shape.kind),
                    });
                }
            }
        }
    }
    out
}

/// Draws floors' and ceilings' marks, facing up off floors and down under ceilings.
pub fn slab_mark_faces(faces: &mut Faces, marks: &[SlabMark]) {
    for m in marks {
        let surface = mark_surface(m.surface, m.kind, m.look, m.glow);
        let points = corners([m.at[0], m.at[2]], m.size, m.turn).map(|[x, z]| [x, m.at[1], z]);
        let up = if m.surface == "floors" { 1.0 } else { -1.0 };
        faces.quad(
            &surface,
            points,
            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            [0.0, up, 0.0],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::structures::themes::stock_theme;
    use crate::structures::walls::wall_joins;

    #[test]
    fn its_random_is_the_old_clients() {
        let mut r = random_from("cottage|ground|0,0|32,0|left|cracks");
        assert_eq!(
            [r(), r(), r()],
            [0.17534221499226987, 0.043098191963508725, 0.4192598764784634]
        );
    }

    /// A dungeon box, a doorway in its north wall, with a floor over it.
    fn dungeon_box() -> Structure {
        crate::structures::themes::stock_worn(serde_json::from_value(json!({
            "id": "box", "theme": "dungeon", "floors": [
                {"id": "ground", "y": 0, "height": 10, "areas": [[[0, 0], [20, 0], [20, 16], [0, 16]]],
                 "walls": [
                    {"from": [0, 0], "to": [20, 0], "openings": [{"type": "doorway", "along": 8, "width": 4, "height": 8}]},
                    {"from": [20, 0], "to": [20, 16]}, {"from": [20, 16], "to": [0, 16]}, {"from": [0, 16], "to": [0, 0]}
                 ]},
                {"id": "upper", "y": 10, "height": 10, "areas": [[[0, 0], [20, 0], [20, 16], [0, 16]]], "walls": []}
            ]
        }))
        .unwrap())
    }

    /// A cottage box with a dungeon room in its west half, a wall between.
    fn roomed_box() -> Structure {
        crate::structures::themes::stock_worn(serde_json::from_value(json!({
            "id": "box", "theme": "cottage", "floors": [
                {"id": "ground", "y": 0, "height": 10, "areas": [[[0, 0], [20, 0], [20, 16], [0, 16]]],
                 "rooms": [{"outline": [[0, 0], [10, 0], [10, 16], [0, 16]], "theme": "dungeon"}],
                 "walls": [
                    {"from": [0, 0], "to": [20, 0]}, {"from": [20, 0], "to": [20, 16]},
                    {"from": [20, 16], "to": [0, 16]}, {"from": [0, 16], "to": [0, 0]}, {"from": [10, 0], "to": [10, 16]}
                 ]},
                {"id": "upper", "y": 10, "height": 10, "areas": [[[0, 0], [20, 0], [20, 16], [0, 16]]], "walls": []}
            ]
        }))
        .unwrap())
    }

    #[test]
    fn scatters_as_the_old_client_does() {
        assert_eq!(
            scattered(&dungeon_box()),
            include_str!("scatter_expected.txt").lines().collect::<Vec<_>>()
        );
    }

    #[test]
    fn scatters_each_rooms_own_marks_as_the_old_client_does() {
        assert_eq!(
            scattered(&roomed_box()),
            include_str!("scatter_rooms_expected.txt")
                .lines()
                .collect::<Vec<_>>()
        );
    }

    /// A structure's ground floor's marks, written as the old client's were dumped.
    fn scattered(s: &Structure) -> Vec<String> {
        let floor = &s.floors[0];
        let theme = stock_theme(&s.theme);
        let areas: Vec<Vec<[f64; 2]>> = floor.areas.iter().map(|a| outline_points(a)).collect();
        let rooms = rooms_of(floor, s.looks);
        let cx = WallContext {
            structure: s,
            floor,
            outside: theme,
            inside: theme,
            areas: &areas,
            rooms: &rooms,
            holes: &[],
            day: None,
        };
        let walls: Vec<_> = floor.walls.iter().collect();
        let (lines, _) = wall_joins(&walls, s);
        let r = |v: f64| format!("{}", (v * 1e6).round() / 1e6);
        let mut got = Vec::new();
        for (k, w) in walls.iter().enumerate() {
            for m in wall_scatter(&cx, w, &lines[k]) {
                let side = if m.left { "left" } else { "right" };
                got.push(format!(
                    "W {} {side} {} {} {} {} {}",
                    m.kind,
                    r(m.along),
                    r(m.up),
                    r(m.width),
                    r(m.height),
                    m.look
                ));
            }
        }
        for m in slab_scatter(s, &|_| Vec::new(), &|_| theme) {
            got.push(format!(
                "S {} {} {} {} {} {} {} {} {}",
                m.kind,
                m.surface,
                m.look,
                r(m.at[0]),
                r(m.at[1]),
                r(m.at[2]),
                r(m.size[0]),
                r(m.size[1]),
                r(m.turn)
            ));
        }
        got
    }

    #[test]
    fn a_mark_is_cut_round_openings() {
        let pieces = mark_pieces([0.0, 10.0, 0.0, 4.0], &[[4.0, 6.0, 0.0, 3.0]]);
        assert_eq!(
            pieces,
            vec![[0.0, 4.0, 0.0, 4.0], [4.0, 6.0, 3.0, 4.0], [6.0, 10.0, 0.0, 4.0]]
        );
        assert_eq!(
            mark_pieces([0.0, 2.0, 0.0, 2.0], &[[4.0, 6.0, 0.0, 3.0]]),
            vec![[0.0, 2.0, 0.0, 2.0]]
        );
    }

    #[test]
    fn every_look_has_a_key_and_marks_wear_them() {
        let keys = mark_keys();
        assert_eq!(keys.len(), 25 * SCATTER_LOOKS + 6);
        assert_eq!(
            mark_key(&mark_surface("walls", "damp", 2, None)),
            Some("walls|damp|2")
        );
        assert!(keys.contains(&"walls|damp|2".to_string()));
        assert_eq!(mark_key(&json!("stone")), None);
    }

    #[test]
    fn seams_runes_fungus_and_embers_glow_by_themselves_and_a_theme_can_say_otherwise() {
        assert!(mark_glow(None, "cracks").is_none());
        let seams = mark_glow(None, "seams").unwrap();
        assert!(
            seams[0] > seams[1] && seams[1] > seams[2] && seams[3] == 0.9,
            "{seams:?}"
        );
        for kind in ["runes", "fungus", "embers"] {
            assert!(mark_glow(None, kind).is_some(), "{kind}");
        }
        let theme: Theme = serde_json::from_value(json!({"scatter": {"glow": {
            "seams": {"color": "#00ff00", "share": 0.5}, "fungus": {"color": "#ffffff", "share": 0},
            "cracks": {"color": "#ff0000", "share": 1}}}}))
        .unwrap();
        assert_eq!(mark_glow(Some(&theme), "seams"), Some([0.0, 1.0, 0.0, 0.5]));
        assert_eq!(mark_glow(Some(&theme), "fungus"), None, "its share's 0");
        assert_eq!(mark_glow(Some(&theme), "cracks"), Some([1.0, 0.0, 0.0, 1.0]));
        assert!(mark_glow(Some(&theme), "runes").is_some(), "its own");
        let surface = mark_surface("walls", "seams", 1, Some([1.0, 0.5, 0.0, 0.9]));
        assert_eq!(surface_glow(&surface), Some([1.0, 0.5, 0.0, 0.9]));
        assert_eq!(mark_key(&surface), Some("walls|seams|1"));
        assert_eq!(surface_glow(&mark_surface("walls", "cracks", 1, None)), None);
    }

    #[test]
    fn the_glowing_kinds_each_have_a_look_on_the_surfaces_they_go_on() {
        use crate::structures::mark_pixels::{MarkSpec, mark_pixels};
        for (surface, kind) in [
            ("walls", "seams"),
            ("walls", "runes"),
            ("walls", "fungus"),
            ("floors", "seams"),
            ("floors", "runes"),
            ("floors", "embers"),
            ("ceilings", "fungus"),
        ] {
            assert!(shape(surface, kind).is_some(), "{surface} {kind}");
            let spec = MarkSpec {
                kind: kind.into(),
                side: "left".into(),
                along: 1.0,
                up: 2.0,
                width: 4.0,
                height: 3.0,
            };
            let p = mark_pixels(&spec, surface);
            let painted = p.rgba.chunks(4).filter(|px| px[3] > 0).count();
            let share = painted as f64 / (p.w * p.h) as f64;
            assert!((0.02..0.9).contains(&share), "{surface} {kind}: {share} painted");
            assert_eq!(mark_pixels(&spec, surface), p, "the same each time");
        }
    }
}
