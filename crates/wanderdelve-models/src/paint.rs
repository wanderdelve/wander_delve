//! Colorations, as the old client's `character/paint.js` paints them: each face is tagged with an
//! area of the body ("skin", "coat") and a tone, and a painter turns the tag and where the face
//! sits into a color, by its pattern's rules and its coloration's colors.
//!
//! A pattern's `areas` holds a rule for areas and groups of them (the body's groups and the
//! pattern's own, each a list of areas and other groups). An area takes its own rule, or else the
//! rule of the smallest group holding it that has one, or else the color of its own name. A rule
//! is a color's name, or `{ color, tone, shade, marks }`: tone lightens or darkens it, shade wobbles
//! each face's lightness by up to that much, and marks paint over it where they fall.

use std::collections::{BTreeSet, HashMap};

use serde_json::{Map, Value};

use super::bodies::Bodies;
use super::look::Look;
use super::math::{V3, hash_at, hex, is_hex, js_min, js_round};

/// Areas' colors when nothing names them.
const GREY: V3 = [0.5, 0.5, 0.5];

/// The groups a humanoid's faces' areas fall in: its look's color slots.
pub fn area_groups() -> Map<String, Value> {
    let mut groups = Map::new();
    let mut put = |name: &str, areas: &[&str]| {
        groups.insert(name.into(), Value::from(areas.to_vec()));
    };
    put("flesh", &["skin", "hair", "eyes", "horn", "leaf"]);
    put("clothes", &["primary", "secondary"]);
    put("gear", &["metal", "steel", "wood", "paint"]);
    put("everything", &["flesh", "clothes", "gear"]);
    groups
}

/// A rule for an area: the color it's painted, toned, wobbled and marked.
#[derive(Debug, Clone)]
struct Rule {
    color: Option<String>,
    tone: f64,
    shade: f64,
    marks: Vec<Value>,
}

impl Rule {
    fn of(value: &Value) -> Self {
        match value {
            Value::String(color) => Self {
                color: Some(color.clone()),
                tone: 1.0,
                shade: 0.0,
                marks: Vec::new(),
            },
            other => Self {
                color: other.get("color").and_then(Value::as_str).map(str::to_string),
                tone: other.get("tone").and_then(Value::as_f64).unwrap_or(1.0),
                shade: other.get("shade").and_then(Value::as_f64).unwrap_or(0.0),
                marks: other
                    .get("marks")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default(),
            },
        }
    }
}

/// Turns an area and its tone, at a face's middle, into a color.
pub struct Painter {
    rules: Map<String, Value>,
    /// The groups with rules, smallest first, with every area each holds.
    holding: Vec<(String, BTreeSet<String>)>,
    named: HashMap<String, V3>,
    unit: f64,
    seed: i64,
    /// Painting a look built to be written to a file, which leaves wear off.
    pub steady: bool,
    /// A creature frame's groups of areas and unit, which a painter for another look of it is
    /// made from.
    pub frame: Option<FramePainting>,
}

/// What a creature frame's painter is made from besides its look: its groups of areas, by name,
/// and how big the frame is in its own feet.
pub type FramePainting = (Vec<(String, Vec<String>)>, f64);

/// Every area a group holds, through the groups it holds.
fn expand(groups: &Map<String, Value>, name: &str, seen: &mut BTreeSet<String>) -> Vec<String> {
    if !seen.insert(name.to_string()) {
        return Vec::new();
    }
    let parts = groups
        .get(name)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut out = Vec::new();
    for part in parts.iter().filter_map(Value::as_str) {
        if groups.contains_key(part) {
            out.extend(expand(groups, part, seen));
        } else {
            out.push(part.to_string());
        }
    }
    out
}

impl Painter {
    /// A painter for a pattern (`{ areas, groups }`, or none), its colors by name, the body's
    /// groups, `unit` (how big the body is, so mark sizes go with it) and `seed` (which way marks
    /// fall).
    pub fn new(
        pattern: Option<&Value>,
        colors: &Map<String, Value>,
        groups: &Map<String, Value>,
        unit: f64,
        seed: i64,
    ) -> Self {
        let named = colors
            .iter()
            .filter_map(|(k, v)| Some((k.clone(), hex(v.as_str().filter(|v| is_hex(v))?))))
            .collect();
        let rules = pattern
            .and_then(|p| p.get("areas"))
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let mut all = groups.clone();
        if let Some(own) = pattern.and_then(|p| p.get("groups")).and_then(Value::as_object) {
            for (k, v) in own {
                all.insert(k.clone(), v.clone());
            }
        }
        let mut holding: Vec<(String, BTreeSet<String>)> = all
            .keys()
            .filter(|name| rules.get(*name).is_some_and(|r| !r.is_null()))
            .map(|name| {
                (
                    name.clone(),
                    expand(&all, name, &mut BTreeSet::new()).into_iter().collect(),
                )
            })
            .collect();
        holding.sort_by_key(|(_, areas)| areas.len());
        Self {
            rules,
            holding,
            named,
            unit,
            seed,
            steady: false,
            frame: None,
        }
    }

    /// The painter for a look: its body's coloration (the look's, or the body's first), its
    /// pattern's default colors under the coloration's, and the look's own `paints` over both, all
    /// over the look's own colors.
    pub fn for_look(look: &Look, bodies: &Bodies) -> Self {
        Self::of_look(look, bodies, true, area_groups(), 6.0)
    }

    /// The painter for a creature frame's look (paint.js's painterFor with no colors under it):
    /// its body's coloration and the look's own `paints`, the frame's `groups` of areas under the
    /// body's, and `unit`, how big the frame is in its own feet.
    pub fn for_frame(look: &Look, bodies: &Bodies, groups: &[(&str, &[&str])], unit: f64) -> Self {
        let mut map = Map::new();
        for (name, areas) in groups {
            map.insert((*name).into(), Value::from(areas.to_vec()));
        }
        let mut painter = Self::of_look(look, bodies, false, map, unit);
        painter.frame = Some((
            groups
                .iter()
                .map(|(n, a)| (n.to_string(), a.iter().map(|s| s.to_string()).collect()))
                .collect(),
            unit,
        ));
        painter
    }

    /// The painter for a creature frame's look, from what another look's painter on the frame
    /// was made from.
    pub fn for_frame_painting(look: &Look, bodies: &Bodies, frame: &FramePainting) -> Self {
        let names: Vec<(&str, Vec<&str>)> = frame
            .0
            .iter()
            .map(|(n, a)| (n.as_str(), a.iter().map(String::as_str).collect()))
            .collect();
        let groups: Vec<(&str, &[&str])> = names.iter().map(|(n, a)| (*n, a.as_slice())).collect();
        Self::for_frame(look, bodies, &groups, frame.1)
    }

    fn of_look(
        look: &Look,
        bodies: &Bodies,
        own_colors: bool,
        mut groups: Map<String, Value>,
        unit: f64,
    ) -> Self {
        let body = bodies.get(&look.body);
        let colorations = body.map(|b| b.colorations.as_slice()).unwrap_or_default();
        let coloration = colorations
            .iter()
            .find(|c| {
                c.get("name").and_then(Value::as_str) == look.coloration.as_deref()
                    && look.coloration.is_some()
            })
            .or(body.and_then(|b| b.default_coloration()));
        let pattern = coloration
            .and_then(|c| c.get("pattern"))
            .and_then(Value::as_str)
            .and_then(|p| body?.patterns.get(p));
        let mut colors = Map::new();
        if own_colors {
            for (k, v) in &look.colors {
                colors.insert(k.clone(), Value::from(v.as_str()));
            }
        }
        for layer in [
            pattern.and_then(|p| p.get("colors")),
            coloration.and_then(|c| c.get("colors")),
        ] {
            for (k, v) in layer.and_then(Value::as_object).into_iter().flatten() {
                colors.insert(k.clone(), v.clone());
            }
        }
        for (k, v) in &look.paints {
            colors.insert(k.clone(), Value::from(v.as_str()));
        }
        // Each armor piece's colors, for a look built to be written to a file.
        for (slot, piece) in &look.armor {
            for (end, color) in ["main", "trim"].iter().zip(&piece.colors) {
                colors.insert(format!("armor:{slot}:{end}"), Value::from(color.as_str()));
            }
        }
        // A person's trousers: worn leg armor's main color, or else their own.
        let trousers = look
            .armor_in("legs")
            .map(|p| Value::from(p.colors[0].as_str()))
            .or_else(|| colors.get("secondary").cloned());
        if let Some(t) = trousers {
            colors.insert("trousers".into(), t);
        }
        // A left eye of no color of its own is the eyes' color, as a person's builder has it.
        if !colors.contains_key("otherEye")
            && let Some(eyes) = colors.get("eyes").cloned()
        {
            colors.insert("otherEye".into(), eyes);
        }
        for (k, v) in body.map(|b| b.groups.clone()).unwrap_or_default() {
            groups.insert(k, v);
        }
        let mut painter = Self::new(
            pattern,
            &colors,
            &groups,
            unit,
            js_round(look.height * 1000.0) as i64,
        );
        painter.steady = look.steady;
        painter
    }

    fn color_of(&self, name: Option<&str>) -> V3 {
        match name {
            Some(n) if is_hex(n) => hex(n),
            Some(n) => self.named.get(n).copied().unwrap_or(GREY),
            None => GREY,
        }
    }

    fn rule(&self, area: &str) -> Rule {
        let found = self.rules.get(area).filter(|r| !r.is_null()).or_else(|| {
            let group = self.holding.iter().find(|(_, areas)| areas.contains(area))?;
            self.rules.get(&group.0).filter(|r| !r.is_null())
        });
        match found {
            Some(r) => Rule::of(r),
            None => Rule::of(&Value::from(area)),
        }
    }

    /// An area's own color at `tone`, its marks and shading left off: what a material of the
    /// area shows.
    pub fn base(&self, area: &str, tone: f64) -> V3 {
        let r = self.rule(area);
        self.color_of(r.color.as_deref())
            .map(|v| js_min(v * r.tone * tone, 1.0))
    }

    /// Whether the coloration names `area`, itself or by a group holding it.
    pub fn names(&self, area: &str) -> bool {
        self.rules.get(area).is_some_and(|r| !r.is_null())
            || self.holding.iter().any(|(g, areas)| {
                areas.iter().any(|a| a == area) && self.rules.get(g).is_some_and(|r| !r.is_null())
            })
    }

    /// The color for an area at `tone`, on a face whose middle is `at`.
    pub fn paint(&self, area: &str, given: f64, at: V3) -> V3 {
        self.paint_marked(area, given, at, true)
    }

    /// An area's first two spots, patches or stripes, for the shader to draw over each other.
    pub fn shader_marks_of(&self, area: &str) -> Vec<ShaderMark> {
        let r = self.rule(area);
        r.marks
            .iter()
            .filter(|m| shader_kind(m).is_some())
            .take(2)
            .enumerate()
            .filter_map(|(i, m)| {
                ShaderMark::of(
                    m,
                    self.color_of(m.get("color").and_then(Value::as_str)),
                    self.unit,
                    self.seed + 101 * i as i64,
                )
            })
            .collect()
    }

    /// Paints an area as `paint` does, but leaves the mark the shader draws off when `all` is
    /// false.
    pub fn paint_marked(&self, area: &str, given: f64, at: V3, all: bool) -> V3 {
        let r = self.rule(area);
        let mut color = self.color_of(r.color.as_deref());
        let mut tone = r.tone * given;
        for mark in &r.marks {
            if !all
                && r.marks
                    .iter()
                    .filter(|m| shader_kind(m).is_some())
                    .take(2)
                    .any(|m| std::ptr::eq(m, mark))
            {
                continue;
            }
            if !marked(mark, at, self.unit, self.seed) {
                continue;
            }
            color = self.color_of(mark.get("color").and_then(Value::as_str));
            tone *= mark.get("tone").and_then(Value::as_f64).unwrap_or(1.0);
        }
        if r.shade != 0.0 {
            tone *= 1.0 + r.shade * (2.0 * hash_at(&at, self.seed + 5) - 1.0);
        }
        color.map(|v| js_min(v * tone, 1.0))
    }
}

/// A mark the character shader draws over faces, as its corners carry it: its style's number,
/// its color, its scale (how far apart its spots, how wide a stripe and its gap, or how big a
/// patch, in the frame's feet), two numbers by style, and the seed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShaderMark {
    pub style: u32,
    pub color: V3,
    pub scale: f64,
    pub a: f64,
    pub b: f64,
    pub seed: f64,
}

/// An iris color `c` lifted as `lift` says where it's near black, so its pupil shows: to a deep
/// brown (`brown`) or a bird's yellow (`yellow`).
pub fn lifted(c: [f32; 3], lift: Option<&str>) -> [f32; 3] {
    if c.iter().fold(0.0f32, |m, v| m.max(*v)) >= 0.25 {
        return c;
    }
    match lift {
        Some("brown") => [c[0] * 0.4 + 0.3, c[1] * 0.4 + 0.18, c[2] * 0.4 + 0.1],
        Some("yellow") => [0.95, 0.75, 0.15],
        _ => c,
    }
}

/// The shader's styles of mark, by kind, the first of each its default.
pub const SPOT_STYLES: [&str; 4] = ["round", "rosette", "dapple", "reticulated"];
pub const PATCH_STYLES: [&str; 3] = ["piebald", "mottled", "splash"];
pub const STRIPE_STYLES: [&str; 7] = [
    "tiger", "mackerel", "bands", "brindle", "dorsal", "angular", "tattoo",
];

/// A mark's style's number for the shader: spots 1-4, patches 5-7, stripes 8-14, seams 15 and
/// cracks 16. None for a
/// mark the shader doesn't draw.
fn shader_kind(mark: &Value) -> Option<u32> {
    let (styles, first): (&[&str], u32) = match mark.get("kind").and_then(Value::as_str)? {
        "spots" => (&SPOT_STYLES, 1),
        "patches" => (&PATCH_STYLES, 5),
        "stripes" => (&STRIPE_STYLES, 8),
        "seams" => return Some(15),
        "cracks" => return Some(16),
        _ => return None,
    };
    let style = mark.get("style").and_then(Value::as_str).unwrap_or(styles[0]);
    Some(first + styles.iter().position(|s| *s == style).unwrap_or(0) as u32)
}

/// The name of mark style `style`, as the `WDELVE_skin_marks` glTF extension names it: its kind
/// and, where the kind has several, its style, such as `spots-round` or `seams`.
pub fn style_name(style: u32) -> String {
    match style {
        1..=4 => format!("spots-{}", SPOT_STYLES[style as usize - 1]),
        5..=7 => format!("patches-{}", PATCH_STYLES[style as usize - 5]),
        8..=14 => format!("stripes-{}", STRIPE_STYLES[style as usize - 8]),
        15 => "seams".into(),
        16 => "cracks".into(),
        _ => "none".into(),
    }
}

/// The style a mark style's name names, as `style_name` gives it, or 0 for none.
pub fn style_named(name: &str) -> u32 {
    (1..=16).find(|s| style_name(*s) == name).unwrap_or(0)
}

impl ShaderMark {
    /// How much of what it's over a mark covers, on average: what the shader blurs it to where
    /// it's smaller than pixels, and what a viewer without the shader mixes its color in by.
    pub fn average(&self) -> f64 {
        let (a, b) = (self.a, self.b);
        let across = (b / 10.0).floor();
        match self.style {
            1 | 3 => a * 0.4,
            2 => a * 0.35,
            4 => 0.75,
            5 | 7 => a,
            6 => a * 0.8,
            8..=10 => a * 0.8,
            11 => a * 0.45 * 0.55,
            12 => 0.0,
            13 => a * (1.0 - (b - across * 10.0)) * 0.8,
            // A tattoo's width, less the share of units wearing it only in patches.
            14 => {
                let seldom = (a / 2.0).floor();
                (a - seldom * 2.0) * 0.6 * (1.0 - seldom / 10.0 * 0.85)
            }
            15 => a * 0.2,
            16 => a * 0.15,
            _ => 0.0,
        }
    }

    /// Packed for a corner, at `s` times the frame's size: its color and style as four bytes,
    /// its scale in feet, its two numbers as sixteen-bit fractions, and its seed.
    pub fn packed(&self, s: f64) -> [u32; 4] {
        let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
        let [r, g, b] = self.color;
        let color = byte(r) | (byte(g) << 8) | (byte(b) << 16) | (self.style.min(255) << 24);
        let halves = sixteenth(self.a) | (sixteenth(self.b) << 16);
        [
            color,
            ((self.scale * s) as f32).to_bits(),
            halves,
            self.seed as u32,
        ]
    }

    fn of(mark: &Value, color: V3, unit: f64, seed: i64) -> Option<ShaderMark> {
        let style = shader_kind(mark)?;
        let num = |key: &str| mark.get(key).and_then(Value::as_f64);
        let across = match mark.get("across").and_then(Value::as_str) {
            Some("horizontal") => 1.0,
            Some("diagonal") => 2.0,
            _ => 0.0,
        };
        let seed = (seed % 997) as f64;
        Some(match style {
            1..=4 => {
                // Spots: `size` across, their places a little further apart; `amount` covered.
                let size = num("size").unwrap_or(0.08) * unit;
                let amount = num("amount").unwrap_or(0.3);
                ShaderMark {
                    style,
                    color,
                    scale: size * 1.4,
                    a: (amount * 2.0).min(0.95),
                    b: 0.0,
                    seed,
                }
            }
            5..=7 => {
                let size = num("size").unwrap_or(0.3) * unit;
                ShaderMark {
                    style,
                    color,
                    scale: size,
                    a: num("amount").unwrap_or(0.45),
                    b: 0.0,
                    seed,
                }
            }
            _ => {
                let width = num("width").unwrap_or(0.05);
                let gap = num("gap").or(num("width")).unwrap_or(0.05);
                // A tattoo's `often`: the share of units that wear it all over; the rest wear
                // only a few patches of it. Carried as tenths left out, two to a step.
                let seldom = match style {
                    14 => 10.0 - (num("often").unwrap_or(1.0).clamp(0.0, 1.0) * 10.0).round(),
                    _ => 0.0,
                };
                ShaderMark {
                    style,
                    color,
                    scale: (width + gap) * unit,
                    a: width / (width + gap) + seldom * 2.0,
                    // How much breaks off, and which way it runs.
                    b: num("break").unwrap_or(0.0).min(0.9) + across * 10.0,
                    seed,
                }
            }
        })
    }
}

/// `v` as a sixteen-bit fraction of `MARK_RANGE`, which every GPU unpacks.
fn sixteenth(v: f64) -> u32 {
    ((v / MARK_RANGE).clamp(0.0, 1.0) * 65535.0).round() as u32
}

/// The largest of a mark's two numbers the shader gets back.
const MARK_RANGE: f64 = 32.0;

/// Whether a mark falls on a face at `at`. Sizes are shares of the body's size.
/// - speckled: single faces, `amount` of them (0-1).
/// - spots and patches: blobs `size` across, `amount` of the body covered.
/// - stripes: `width` wide with `gap` between, `across` the body ("vertical", up and down it;
///   "horizontal", along it, which rings the legs; or "diagonal"), wavering by `wave` and with
///   `break` of each broken off.
/// - tattoos also take `often`, the share of units that wear one all over (the rest wear a few
///   patches).
/// - seams, skin sewn back together with stitches across, and cracks, skin split and shining in
///   its own light, are lines `width` wide around pieces `width` and `gap` across, `break` of a
///   crack's whole. The shader alone draws them.
pub fn marked(mark: &Value, at: V3, unit: f64, seed: i64) -> bool {
    let [x, y, z] = at;
    let num = |key: &str| mark.get(key).and_then(Value::as_f64);
    let kind = mark.get("kind").and_then(Value::as_str).unwrap_or("");
    match kind {
        "speckled" => hash_at(&at, seed + 7) < num("amount").unwrap_or(0.2),
        "spots" | "patches" => {
            let spots = kind == "spots";
            let size = num("size").unwrap_or(if spots { 0.08 } else { 0.3 }) * unit;
            // Cells offset by the seed, so the blobs don't line up between creatures.
            let cell: Vec<f64> = [x, y, z]
                .iter()
                .enumerate()
                .map(|(i, v)| (v / size + hash_at(&[seed as f64, i as f64], 3)).floor())
                .collect();
            hash_at(&cell, seed + 11) < num("amount").unwrap_or(if spots { 0.3 } else { 0.45 })
        }
        "stripes" => {
            let width = num("width").unwrap_or(0.05) * unit;
            let period = width + num("gap").or(num("width")).unwrap_or(0.05) * unit;
            let across = mark.get("across").and_then(Value::as_str).unwrap_or("vertical");
            let (along, other) = match across {
                "horizontal" => (y, z),
                "diagonal" => (z + y, x),
                _ => (z, y),
            };
            let wave = num("wave").unwrap_or(0.3) * period * ((other / period) * 1.7 + seed as f64).sin();
            let phase = (along + wave) / period;
            let band = phase.floor();
            if phase - band >= width / period {
                return false;
            }
            hash_at(&[band, js_round(other / period)], seed + 13) >= num("break").unwrap_or(0.0)
        }
        _ => false,
    }
}
