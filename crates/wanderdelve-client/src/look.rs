//! What a new character looks like, kept inside its body's rules, as the browser client's
//! character builder does (`character/bodyBase.js`, `personLooks.js`). A look is JSON, as the
//! game keeps it: numbers for sliders, strings for choices, and `colors`.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde_json::{Map, Value, json};

/// The person base: the rules every humanoid look is kept inside, under its origin's own.
static PERSON_BASE: LazyLock<Map<String, Value>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../data/stock/person-base.json"))
        .expect("the person base is JSON")
});

/// The sliders, with their labels, in the order they show. Each shows only when the body gives
/// it a range: a person's arms, legs, head and the rest are pinned unless its origin says.
pub const SLIDERS: [(&str, &str); 18] = [
    ("height", "Height"),
    ("build", "Build"),
    ("limbs", "Limbs"),
    ("shoulders", "Shoulders"),
    ("waist", "Waist"),
    ("hips", "Hips"),
    ("jaw", "Jaw"),
    ("rear", "Rear"),
    ("arms", "Arms"),
    ("legs", "Legs"),
    ("head", "Head"),
    ("faceLength", "Face length"),
    ("chin", "Chin"),
    ("eyeSize", "Eye size"),
    ("feet", "Feet"),
    ("hornThickness", "Horn width"),
    ("snout", "Snout"),
    ("brow", "Brow"),
];

/// The choices every person has, with what they can be unless the body narrows them.
pub const CHOICES: [(&str, &str, &[&str]); 5] = [
    ("bodyType", "Body type", &["male", "andro", "female"]),
    (
        "hair",
        "Hair",
        &["bald", "short", "long", "ponytail", "bun", "bob"],
    ),
    (
        "beard",
        "Beard",
        &["none", "goatee", "handlebar", "full", "long", "braided"],
    ),
    (
        "expression",
        "Expression",
        &["neutral", "smile", "grin", "smirk", "frown"],
    ),
    ("lips", "Lips", &["default", "thin", "full"]),
];

/// Parts a person has one of, offered only when the body lists some to pick from.
pub const PARTS: [(&str, &str); 8] = [
    ("ears", "Ears"),
    ("nose", "Nose"),
    ("tusks", "Tusks"),
    ("muzzle", "Muzzle"),
    ("horns", "Horns"),
    ("crest", "Crest"),
    ("tail", "Tail"),
    ("wings", "Wings"),
];

const SKIN: [&str; 20] = [
    "#fbe8d8", "#f6e0cc", "#f3d6bd", "#efcfb0", "#e8c2a0", "#e6bc98", "#e0b48c", "#d9a882", "#d1a077",
    "#c99166", "#be8558", "#b07b52", "#a56d48", "#98603e", "#8d5a3a", "#7c4a30", "#6b4029", "#5e3a26",
    "#4f2f1f", "#3e2418",
];
const HAIR_COLORS: [&str; 30] = [
    "#0e0b0a", "#1b1310", "#2a1c14", "#3a2618", "#4a3020", "#5e3c22", "#6e4628", "#8a5a30", "#9a6a3a",
    "#b07a44", "#c8a060", "#d8b878", "#e3cf98", "#ecdcb0", "#8a3018", "#a8401c", "#c05a2a", "#808080",
    "#b0aca6", "#e6e2da", "#d03030", "#e06090", "#a040c0", "#5040c0", "#3070d0", "#20a0b0", "#30a050",
    "#90c030", "#f0c020", "#f08030",
];
/// The hair colors a random look has: natural ones, not dyed.
const NATURAL_HAIR: usize = 20;
/// Eye colors: a row of natural ones, then a row of lighter and stranger ones.
const EYES: [&str; 20] = [
    "#3a5a7a", "#5a7a9a", "#7a9ab8", "#4a6a3a", "#6a8a4a", "#8a8a4a", "#9a8a5a", "#6b4a2a", "#141414",
    "#6a7a7a", "#a8b0b4", "#d0d4d8", "#d87a9a", "#f0b0c8", "#40c040", "#a0e040", "#8a5ac0", "#c03030",
    "#e0a020", "#70d0e0",
];
/// How many of the eye colors a random look picks from: the natural ones.
const NATURAL_EYES: usize = 10;
const CLOTH: [&str; 20] = [
    "#7a3b2e", "#9a3a3a", "#6b2a2a", "#c07a30", "#b8a040", "#6b5a3a", "#8a7a5a", "#a08060", "#c8c0a8",
    "#e8e0d0", "#3e5a32", "#6a8a4a", "#2a5a5a", "#3a6a8a", "#2e4a6b", "#5a3a6b", "#7a4a6a", "#5a5a5a",
    "#4a4038", "#2a2a2a",
];

/// The colors a player picks, with their labels and palettes, ten swatches to a row.
pub const COLORS: [(&str, &str, &[&str]); 5] = [
    ("skin", "Skin", &SKIN),
    ("hair", "Hair color", &HAIR_COLORS),
    ("eyes", "Eyes", &EYES),
    ("primary", "Shirt", &CLOTH),
    ("secondary", "Trousers", &CLOTH),
];

/// The color slot of an eye unlike the other, left out of a look whose eyes match.
pub const OTHER_EYE: &str = "otherEye";

/// Gives the other eye `swatch`, or matches it to the first again where that's the first's color.
pub fn set_other_eye(colors: &mut Map<String, Value>, swatch: &str) {
    let first = colors.get("eyes").and_then(Value::as_str).unwrap_or_default();
    if swatch.eq_ignore_ascii_case(first) {
        colors.remove(OTHER_EYE);
    } else {
        colors.insert(OTHER_EYE.into(), json!(swatch));
    }
}

/// A rule for one setting.
#[derive(Debug, Clone, PartialEq)]
pub enum Rule {
    /// It's always this.
    Pinned(Value),
    /// A slider, low to high.
    Range(f64, f64),
    /// One of these.
    List(Vec<String>),
}

impl Rule {
    fn of(value: &Value) -> Option<Rule> {
        match value {
            Value::Number(_) | Value::String(_) => Some(Rule::Pinned(value.clone())),
            Value::Array(items) => {
                if let [Value::Number(a), Value::Number(b)] = items.as_slice() {
                    let (a, b) = (a.as_f64()?, b.as_f64()?);
                    return Some(Rule::Range(a.min(b), a.max(b)));
                }
                let list: Vec<String> = items
                    .iter()
                    .map(|item| item.as_str().map(str::to_owned))
                    .collect::<Option<_>>()?;
                (!list.is_empty()).then_some(Rule::List(list))
            }
            _ => None,
        }
    }
}

/// The rules a body's looks are kept inside: the person base with its origin's look over it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BodyBase {
    rules: BTreeMap<String, Rule>,
    colors: BTreeMap<String, Rule>,
}

impl BodyBase {
    /// The base of an origin with this `look`.
    pub fn of(origin_look: &Map<String, Value>) -> BodyBase {
        let mut base = BodyBase::default();
        for (key, value) in PERSON_BASE.iter().chain(origin_look) {
            if key == "colors" {
                for (part, rule) in value.as_object().into_iter().flatten() {
                    if let Some(rule) = Rule::of(rule) {
                        base.colors.insert(part.clone(), rule);
                    }
                }
            } else if let Some(rule) = Rule::of(value) {
                base.rules.insert(key.clone(), rule);
            }
        }
        base
    }

    /// A setting's rule, if the body has one.
    pub fn rule(&self, key: &str) -> Option<&Rule> {
        self.rules.get(key)
    }

    /// A slider's range, if it shows.
    pub fn slider(&self, key: &str) -> Option<(f64, f64)> {
        match self.rule(key) {
            Some(Rule::Range(low, high)) => Some((*low, *high)),
            _ => None,
        }
    }

    /// What a choice can be, if it shows: the body's list, or else everything when the body
    /// doesn't pin it.
    pub fn choice<'a>(&'a self, key: &str, everything: &'a [&'a str]) -> Option<Vec<&'a str>> {
        match self.rule(key) {
            Some(Rule::List(list)) => Some(
                list.iter()
                    .map(String::as_str)
                    .filter(|v| everything.contains(v))
                    .collect(),
            ),
            Some(_) => None,
            None => Some(everything.to_vec()),
        }
    }

    /// What a part can be, if it shows: only when the body lists some.
    pub fn part(&self, key: &str) -> Option<Vec<&str>> {
        match self.rule(key) {
            Some(Rule::List(list)) => Some(list.iter().map(String::as_str).collect()),
            _ => None,
        }
    }

    /// The swatches for a color, if it shows.
    pub fn palette<'a>(&'a self, part: &str, everything: &'a [&'a str]) -> Option<Vec<&'a str>> {
        match self.colors.get(part) {
            Some(Rule::List(list)) => Some(list.iter().map(String::as_str).collect()),
            Some(_) => None,
            None => Some(everything.to_vec()),
        }
    }

    /// A look brought inside the base: each setting it has a rule for is pinned, clamped into its
    /// range or, when it isn't one the base lists, made the first it does.
    pub fn within(&self, look: &Map<String, Value>) -> Map<String, Value> {
        let mut out = look.clone();
        for (key, rule) in &self.rules {
            if key == "jewelry" || key == "face" {
                // Worn things are left off a new character's look.
                out.remove(key);
                continue;
            }
            out.insert(key.clone(), within(out.get(key), rule));
        }
        let mut colors = out
            .get("colors")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        for (part, rule) in &self.colors {
            let value = within(colors.get(part), rule);
            colors.insert(part.clone(), value);
        }
        // The other eye keeps to the eyes' rule, and goes where that makes it match.
        if let (Some(other), Some(rule)) = (colors.get(OTHER_EYE).cloned(), self.colors.get("eyes")) {
            colors.insert(OTHER_EYE.into(), within(Some(&other), rule));
        }
        if colors
            .get(OTHER_EYE)
            .and_then(Value::as_str)
            .map(str::to_lowercase)
            == colors.get("eyes").and_then(Value::as_str).map(str::to_lowercase)
        {
            colors.remove(OTHER_EYE);
        }
        out.insert("colors".into(), Value::Object(colors));
        out
    }

    /// A look in the middle of everything: each slider halfway, each choice its first, each color
    /// one from its palette's middle.
    pub fn plain(&self) -> Map<String, Value> {
        let mut look = Map::new();
        for (key, _) in SLIDERS {
            if let Some((low, high)) = self.slider(key) {
                look.insert(key.into(), json!(round((low + high) / 2.0)));
            }
        }
        for (key, _, everything) in CHOICES {
            if let Some(options) = self.choice(key, everything) {
                look.insert(key.into(), json!(options[0]));
            }
        }
        let mut colors = Map::new();
        for (part, _, palette) in COLORS {
            if let Some(swatches) = self.palette(part, palette) {
                colors.insert(part.into(), json!(swatches[swatches.len() / 2]));
            }
        }
        look.insert("colors".into(), Value::Object(colors));
        self.within(&look)
    }

    /// A look picked at random: sliders anywhere in their ranges, any choice the body allows
    /// (a beard about half as often as not, and never on a woman), and natural hair.
    pub fn random(&self, rng: &mut fastrand::Rng) -> Map<String, Value> {
        let mut look = Map::new();
        for (key, _) in SLIDERS {
            if let Some((low, high)) = self.slider(key) {
                look.insert(key.into(), json!(round(low + rng.f64() * (high - low))));
            }
        }
        for (key, _, everything) in CHOICES {
            if let Some(options) = self.choice(key, everything) {
                let woman = look.get("bodyType") == Some(&json!("female"));
                let pick = if key == "beard" && options.contains(&"none") && (woman || rng.bool()) {
                    "none"
                } else {
                    options[rng.usize(..options.len())]
                };
                look.insert(key.into(), json!(pick));
            }
        }
        for (key, _) in PARTS {
            if let Some(options) = self.part(key) {
                look.insert(key.into(), json!(options[rng.usize(..options.len())]));
            }
        }
        let mut colors = Map::new();
        for (part, _, palette) in COLORS {
            let palette = match part {
                "hair" => &palette[..NATURAL_HAIR],
                "eyes" => &palette[..NATURAL_EYES],
                _ => palette,
            };
            if let Some(swatches) = self.palette(part, palette) {
                colors.insert(part.into(), json!(swatches[rng.usize(..swatches.len())]));
            }
        }
        look.insert("colors".into(), Value::Object(colors));
        self.within(&look)
    }
}

/// A value brought inside a rule. Colors match whatever their case.
fn within(value: Option<&Value>, rule: &Rule) -> Value {
    match rule {
        Rule::Pinned(pinned) => pinned.clone(),
        Rule::Range(low, high) => match value.and_then(Value::as_f64) {
            Some(v) if v.is_finite() => json!(v.clamp(*low, *high)),
            _ => json!(round((low + high) / 2.0)),
        },
        Rule::List(list) => {
            let found = value.and_then(Value::as_str).and_then(|v| {
                list.iter()
                    .find(|item| item.as_str() == v || item.eq_ignore_ascii_case(v))
            });
            json!(found.unwrap_or(&list[0]))
        }
    }
}

/// A slider's value to the hundredth, as the builder's sliders step.
fn round(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// A `#rrggbb` color as egui draws it, grey when it isn't one.
pub fn color_of(hex: &str) -> egui::Color32 {
    let hex = hex.trim_start_matches('#');
    let channel = |i: usize| {
        hex.get(i..i + 2)
            .and_then(|pair| u8::from_str_radix(pair, 16).ok())
    };
    match (hex.len(), channel(0), channel(2), channel(4)) {
        (6, Some(r), Some(g), Some(b)) => egui::Color32::from_rgb(r, g, b),
        _ => egui::Color32::GRAY,
    }
}

/// A colour as a hex code, `#rrggbb`.
pub fn hex_of(c: egui::Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}
