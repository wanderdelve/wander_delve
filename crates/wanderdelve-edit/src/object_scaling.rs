//! Pieces with a shape of their own, scaled to fill a new size: a tube set, a card set, a leafset,
//! a flowing surface or a cloud. Each way scales by its own factor, and what has no one way, such
//! as a tube's radius, by their mean. Its shape is set round the middle of its box again.

use serde_json::{Map, Value, json};
use wanderdelve_render::objects::{
    cards::{Card, CardKind, pack_card, unpack_cards},
    leafsets::leafset_geometry,
    recipe::Piece,
    tubes::{Tube, pack_tube, unpack_tube},
};

/// The step tubes' and cards' places are kept to, feet.
const STEP_FT: f64 = 0.1;
/// The least a flowing surface's box measures any way, and a cloud's puffs across, at the least
/// and the most, feet.
const THIN_FT: f64 = 0.1;
const PUFF_FT: [f64; 2] = [0.05, 64.];
/// How many cards go to a string.
const PER_STRING: usize = 32;

/// A piece's shape scaled: the fields that have it, how big its box is, and where the box's middle
/// moved to, in the piece's own feet.
pub(crate) struct Scaled {
    pub fields: Map<String, Value>,
    pub size: [f64; 3],
    pub middle: [f64; 3],
}

/// A box grown to hold what it's given.
struct Bounds([f64; 3], [f64; 3]);

impl Bounds {
    /// The box round each of `balls`, a place and how far it reaches each way from there.
    fn round(balls: impl IntoIterator<Item = ([f64; 3], [f64; 3])>) -> Self {
        let mut b = Bounds([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for (at, reach) in balls {
            for a in 0..3 {
                b.0[a] = b.0[a].min(at[a] - reach[a]);
                b.1[a] = b.1[a].max(at[a] + reach[a]);
            }
        }
        b
    }

    fn size(&self) -> [f64; 3] {
        std::array::from_fn(|a| (self.1[a] - self.0[a]).max(0.))
    }

    /// Its middle, on the step places are kept to.
    fn middle(&self) -> [f64; 3] {
        std::array::from_fn(|a| ((self.0[a] + self.1[a]) / 2. / STEP_FT).round() * STEP_FT)
    }
}

fn mean(f: [f64; 3]) -> f64 {
    (f[0] + f[1] + f[2]) / 3.
}

fn tenth(v: f64) -> f64 {
    (v * 10.).round() / 10. + 0.
}

/// The box round tubes whose sections reach `reach` times their radius: round the ring at each
/// point, square to the way the tube runs there.
fn tubes_box(tubes: &[Tube], reach: f64) -> Bounds {
    Bounds::round(tubes.iter().flat_map(|t| {
        let points = &t.points;
        points.iter().enumerate().map(move |(i, p)| {
            let (before, after) = (points[i.saturating_sub(1)], points[(i + 1).min(points.len() - 1)]);
            let way: [f64; 3] = std::array::from_fn(|a| after[a] - before[a]);
            let long = way.iter().map(|w| w * w).sum::<f64>().sqrt().max(1e-9);
            let out = way.map(|w| p[3] * reach * (1. - (w / long).powi(2)).max(0.).sqrt());
            ([p[0], p[1], p[2]], out)
        })
    }))
}

/// Tubes scaled and packed: their strings, their box's size, and its middle.
fn tubes(texts: &[String], f: [f64; 3], reach: f64) -> (Value, [f64; 3], [f64; 3]) {
    let mut all: Vec<Tube> = texts.iter().map(|t| unpack_tube(t)).collect();
    for p in all.iter_mut().flat_map(|t| &mut t.points) {
        *p = [p[0] * f[0], p[1] * f[1], p[2] * f[2], p[3] * mean(f)];
    }
    let (packed, size, middle) = packed_round(all, reach);
    (json!(packed), size, middle)
}

/// How far a tube set's section reaches, times its radius: past the radius at a flat-sided
/// section's corners, and further for one wider than it's tall.
fn section_reach(sides: Option<usize>, aspect: Option<f64>) -> f64 {
    let corners = sides.map_or(1., |s| (std::f64::consts::PI / s as f64).cos());
    aspect.unwrap_or(1.).max(1.) / corners
}

/// A tube set piece's tubes, given in the object's own feet, packed round the middle of their
/// box: their strings, the box's size, and its middle, the piece's `tubes`, `size` and `at`.
pub fn tube_set(
    tubes: &[Tube],
    sides: Option<usize>,
    aspect: Option<f64>,
) -> (Vec<String>, [f64; 3], [f64; 3]) {
    packed_round(tubes.to_vec(), section_reach(sides, aspect))
}

/// Tubes moved to sit round the middle of their box, and packed.
fn packed_round(mut all: Vec<Tube>, reach: f64) -> (Vec<String>, [f64; 3], [f64; 3]) {
    let middle = tubes_box(&all, reach).middle();
    for p in all.iter_mut().flat_map(|t| &mut t.points) {
        *p = [p[0] - middle[0], p[1] - middle[1], p[2] - middle[2], p[3]];
    }
    let packed: Vec<String> = all.iter().map(pack_tube).collect();
    let kept: Vec<Tube> = packed.iter().map(|t| unpack_tube(t)).collect();
    (packed, tubes_box(&kept, reach).size(), middle)
}

/// The box round a ball at each card's pivot reaching its far corner.
fn cards_box(kinds: &[CardKind], cards: &[Card]) -> Bounds {
    Bounds::round(cards.iter().map(|c| {
        let reach = kinds.get(c.kind).map_or(0., |k| {
            let [w, h] = k.size;
            let far = if k.pivot == "top" {
                (w / 2.).hypot(h)
            } else {
                w.hypot(h) / 2.
            };
            far * c.scale
        });
        (c.at, [reach; 3])
    }))
}

/// The box round strips of points, each [x, y, z, width] and maybe its twist.
fn strips_box(strips: &[Vec<Vec<f64>>]) -> Bounds {
    let five = |p: &Vec<f64>| std::array::from_fn(|k| p.get(k).copied().unwrap_or_default());
    let strips: Vec<Vec<[f64; 5]>> = strips.iter().map(|s| s.iter().map(five).collect()).collect();
    Bounds::round(
        leafset_geometry(&strips)
            .iter()
            .map(|c| (c.at.to_array(), [0.; 3])),
    )
}

/// Piece `p`, written as `raw`, with its shape scaled by `f`, or None for one whose size is all
/// the shape it has.
pub(crate) fn scaled(p: &Piece, raw: &Value, f: [f64; 3]) -> Option<Scaled> {
    let mut fields = Map::new();
    let flowing = p.kind == "flowingSurface";
    let (size, middle) = match p.kind.as_str() {
        "tubes" | "flowingSurface" if p.tubes.is_some() => {
            let reach = section_reach(p.sides, p.aspect);
            let (packed, size, middle) = tubes(p.tubes.as_deref()?, f, if flowing { 1. } else { reach });
            fields.insert("tubes".into(), packed);
            (size, middle)
        }
        "cards" => {
            let kinds = p.kinds.as_deref()?;
            let mut all = unpack_cards(p.cards.as_deref()?);
            for c in &mut all {
                c.at = std::array::from_fn(|a| c.at[a] * f[a]);
                c.scale *= mean(f);
            }
            let middle = cards_box(kinds, &all).middle();
            for c in &mut all {
                c.at = std::array::from_fn(|a| c.at[a] - middle[a]);
            }
            let packed: Vec<String> = all
                .chunks(PER_STRING)
                .map(|some| some.iter().map(pack_card).collect())
                .collect();
            let crown = p.crown.unwrap_or_default();
            let crown: [f64; 3] = std::array::from_fn(|a| tenth(crown[a] * f[a] - middle[a]));
            let size = cards_box(kinds, &unpack_cards(&packed)).size();
            fields.insert("cards".into(), json!(packed));
            fields.insert("crown".into(), json!(crown));
            (size, middle)
        }
        "leafset" | "flowingSurface" if p.strips.is_some() => {
            let level = (f[0] + f[2]) / 2.;
            let mut strips = p.strips.clone()?;
            for q in strips.iter_mut().flatten().filter(|q| q.len() > 3) {
                for a in 0..3 {
                    q[a] *= f[a];
                }
                q[3] *= level;
            }
            let middle = strips_box(&strips).middle();
            // A leafset's strips can be finer than a flowing surface's.
            let round = |v: f64| {
                if flowing {
                    tenth(v)
                } else {
                    (v * 1000.).round() / 1000. + 0.
                }
            };
            for q in strips.iter_mut().flatten().filter(|q| q.len() > 3) {
                for a in 0..3 {
                    q[a] = round(q[a] - middle[a]);
                }
                q[3] = round(q[3]);
            }
            let size = strips_box(&strips).size();
            fields.insert("strips".into(), json!(strips));
            (size, middle)
        }
        "flowingSurface" => {
            let mut patch = raw.get("patch")?.clone();
            let radius = tenth(patch["radius"].as_f64()? * (f[0] + f[2]) / 2.).max(THIN_FT);
            patch["radius"] = json!(radius);
            fields.insert("patch".into(), patch);
            ([2. * radius, THIN_FT, 2. * radius], [0.; 3])
        }
        "cloud" => {
            let sizes = raw["sizes"].as_array()?.iter().filter_map(Value::as_f64);
            let sizes: Vec<f64> = sizes
                .map(|s| ((s * mean(f)).clamp(PUFF_FT[0], PUFF_FT[1]) * 100.).round() / 100.)
                .collect();
            fields.insert("sizes".into(), json!(sizes));
            (std::array::from_fn(|a| p.size[a] * f[a]), [0.; 3])
        }
        _ => return None,
    };
    let size = size.map(|s| if flowing { s.max(THIN_FT) } else { s });
    Some(Scaled { fields, size, middle })
}
