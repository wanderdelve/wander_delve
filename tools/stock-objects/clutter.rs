//! Clutter: the grass, ferns, flowers, stones and litter a biome scatters by the thousand. Each is
//! drawn by the clutter pass in units, a copy scaled to its `size` in feet, with flat colour and no
//! materials or edges, so its shapes and piece counts are kept as they were, read from
//! `clutter.json`. Its colours are lifted to the style guide: greens no darker than lit leaves,
//! stones in the guide's blue-grey rock, twigs and reed heads in bark. Each copy still strays
//! through its colour's old spread, moved with it.

use crate::kit::*;
use serde_json::{Map, Value, json};

const OLD: &str = include_str!("clutter.json");

/// Old colours and what they become.
const RETUNED: &[(&str, &str)] = &[
    // Greens lifted to a lit leaf's lightness, each keeping its own hue.
    ("#2d631d", "#3f7a2c"),
    ("#2f5422", "#44702e"),
    ("#346722", "#467d2e"),
    ("#2f6e1c", "#3d8228"),
    ("#3d6039", "#4a7044"),
    ("#3d7722", "#4a8a2c"),
    ("#414a3a", "#4e5846"),
    ("#566331", "#626e38"),
    ("#605920", "#6e6828"),
    // Stones in the guide's rock, and the dark stones a shade lighter.
    ("#7e786f", "#7a828c"),
    ("#272120", "#3a3230"),
    ("#542b2f", "#66363a"),
    // Twigs and reed heads in bark, thorn stems a shade lighter.
    ("#5d4128", "#7a5430"),
    ("#5d381d", "#7a5430"),
    ("#62282d", "#74323a"),
    ("#804e25", "#8a5a2c"),
];

pub fn build() -> Vec<Made> {
    let old: Map<String, Value> = serde_json::from_str(OLD).expect("clutter.json parses");
    old.iter().map(|(name, o)| kind(name, o)).collect()
}

/// The old clutter kind `name`, its colours retuned. Its pieces stand as written: they're in
/// units, so the kit's pieces, sized in feet, can't carry them.
fn kind(name: &str, o: &Value) -> Made {
    let mut out = made(name, vec![]);
    for (k, v) in o.as_object().expect("a kind") {
        let v = if k == "palette" {
            json!(
                v.as_array()
                    .expect("a palette")
                    .iter()
                    .map(retuned)
                    .collect::<Vec<_>>()
            )
        } else {
            v.clone()
        };
        out = out.with(k, v);
    }
    out
}

/// A palette entry in its new colour, its spread moved by as much.
fn retuned(entry: &Value) -> Value {
    let was = entry["color"].as_str().expect("a colour");
    let Some(&(_, now)) = RETUNED.iter().find(|(from, _)| *from == was) else {
        return entry.clone();
    };
    let [h0, s0, l0] = hsl(was);
    let [h1, s1, l1] = hsl(now);
    let mut entry = entry.clone();
    entry["color"] = json!(now);
    for range in entry["ranges"].as_array_mut().into_iter().flatten() {
        let shift = |key: &str, by: f64, top: f64, range: &mut Value| {
            let [a, b] = [0, 1].map(|i| range[key][i].as_f64().expect("a number"));
            if key == "hue" && b - a >= 360. {
                return;
            }
            let [a, b] = if key == "hue" {
                // A hue's spread slides whole, so it stays as wide.
                let by = by.clamp(-a, top - b);
                [a + by, b + by]
            } else {
                [(a + by).clamp(0., top), (b + by).clamp(0., top)]
            };
            range[key] = json!([tidy(a), tidy(b)]);
        };
        shift("hue", h1 - h0, 360., range);
        shift("sat", s1 - s0, 100., range);
        shift("light", l1 - l0, 100., range);
    }
    entry
}

fn tidy(v: f64) -> f64 {
    (v * 10.).round() / 10.
}

/// A `#rrggbb` colour's hue in degrees, and saturation and lightness out of 100.
fn hsl(hex: &str) -> [f64; 3] {
    let c = |i: usize| f64::from(u8::from_str_radix(&hex[i..i + 2], 16).expect("hex")) / 255.;
    let [r, g, b] = [c(1), c(3), c(5)];
    let hi = r.max(g).max(b);
    let lo = r.min(g).min(b);
    let l = (hi + lo) / 2.;
    let d = hi - lo;
    if d == 0. {
        return [0., 0., l * 100.];
    }
    let s = d / (1. - (2. * l - 1.).abs());
    let h = if hi == r {
        60. * ((g - b) / d).rem_euclid(6.)
    } else if hi == g {
        60. * ((b - r) / d + 2.)
    } else {
        60. * ((r - g) / d + 4.)
    };
    [h, s * 100., l * 100.]
}
