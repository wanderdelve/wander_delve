//! Character recipes, as the old client's `character/recipe.js` resolves them: how a kind of
//! character looks, as plain JSON, each setting either a value or a choice. `[low, high]` picks
//! a number between, and a list of strings picks one of them. Each spawn of an enemy resolves its
//! kind's recipe with its own random numbers, so a band of bandits look related without looking
//! alike. A player's appearance is a recipe with every choice made.
//!
//! A recipe's `body` names a body (bodies.rs) whose look its own settings go over. A body's
//! `loadouts` are outfits, one picked by weight for each spawn. A look that leaves something to
//! chance leans feminine or masculine (`lean`, or picked), which weighs hair and beards and rolls
//! some sliders toward its side. Settings it doesn't know, and values that don't fit, are dropped
//! for the defaults.
//!
//! The order of a recipe's settings is the order random numbers are drawn in, so it's kept as the
//! JSON has it (serde_json's `preserve_order`, which the workspace turns on).

use std::sync::LazyLock;

use serde_json::{Map, Value, json};

use super::bodies::{Bodies, BodyDef, named_only};
use super::look::{
    ARMOR_SLOTS, ARMOR_STYLES, ARMOR_TYPES, BEARD, BODY_TYPES, CREST, EARS, EXPRESSIONS, EYE_STYLES, FACE,
    FLESH, GAIT, HAIR, HANDS, HORNS, JEWELRY, LIPS, LOWER, LOWER_ARMS, Look, MUZZLE, NOSE, OFFHANDS,
    PERSON_HAIR, TAIL, TUSKS, UNARMED, WEAPON_STYLES, WEAPONS, WINGS, armor_colors, held,
};
use super::math::is_hex;

/// The most a creature's look scales its body, four times its size, enough for a critter boss.
pub const MAX_LOOK_SCALE: f64 = 4.0;

/// The look every setting a recipe leaves out takes.
static DEFAULT_LOOK: LazyLock<Map<String, Value>> = LazyLock::new(|| {
    serde_json::from_str(
        r##"{
        "body": "humanoid",
        "height": 6,
        "build": 0.5,
        "limbs": 0.5,
        "shoulders": 0.5,
        "waist": 0.5,
        "hips": 0.5,
        "jaw": 0.5,
        "arms": 0.5,
        "legs": 0.5,
        "head": 0.5,
        "faceLength": 0.5,
        "chin": 0,
        "eyeSize": 0.5,
        "feet": 0.5,
        "hornThickness": 0.5,
        "snout": 0.5,
        "brow": 0.5,
        "ears": "round",
        "nose": "human",
        "tusks": "none",
        "muzzle": "none",
        "horns": "none",
        "crest": "none",
        "tail": "none",
        "wings": "none",
        "flesh": "living",
        "gait": "normal",
        "unarmed": "punch",
        "lower": "legs",
        "hands": "hands",
        "lowerArms": "none",
        "rear": 0.3,
        "bust": 0,
        "bodyType": "male",
        "hair": "short",
        "beard": "none",
        "expression": "neutral",
        "lips": "default",
        "jewelry": [],
        "face": [],
        "weapon": "none",
        "offhand": "none",
        "weaponStyle": "fine",
        "offhandStyle": "fine",
        "sheathed": false,
        "armor": {},
        "colors": {
            "skin": "#e0b48c",
            "hair": "#4a3020",
            "eyes": "#3a5a7a",
            "primary": "#7a3b2e",
            "secondary": "#4a4038",
            "metal": "#d4b050",
            "steel": "#b8bcc4",
            "wood": "#6b4a2a",
            "paint": "#2a4a9a",
            "horn": "#d8ccb0",
            "leaf": "#4a7a3a"
        }
    }"##,
    )
    .expect("the default look is JSON")
});

/// The look every setting a recipe leaves out takes, as JSON.
pub fn default_look() -> &'static Map<String, Value> {
    &DEFAULT_LOOK
}

/// A person's height, in feet.
const PERSON_FT: f64 = 5.8;
/// A humanoid body's own height, in feet. A creature's frame gives its own.
const NATIVE_FT: f64 = 6.0;

/// How much bigger a body of `size` ft is drawn: 1.5 up to half a person's height, falling so its
/// drawn size rises smoothly to a person's, and 1 from there.
pub fn grown(size: f64) -> f64 {
    if size >= PERSON_FT {
        1.0
    } else {
        (2.0 - size / PERSON_FT).min(1.5)
    }
}

/// The ways a look can lean.
pub const LEANS: [&str; 2] = ["feminine", "masculine"];
/// Sliders a feminine look rolls lower, and those it rolls higher.
const LEAN_LOWER: [&str; 6] = ["height", "build", "limbs", "shoulders", "waist", "jaw"];
const LEAN_HIGHER: [&str; 2] = ["hips", "rear"];
/// How hard a slider's roll leans: its share of the range is a roll to this power.
const LEAN_POWER: f64 = 1.6;
/// How far a person's unset slider moves toward its side.
const LEAN_SHIFT: f64 = 0.12;

/// How far each hair style leans feminine (positive) or masculine (negative); receding and bald
/// only lean masculine.
fn lean_hair(hair: &str) -> f64 {
    match hair {
        "bun" | "braids" | "long" | "pigtails" | "bob" => 3.0,
        "short" | "mullet" => -3.0,
        "spiky" | "topknot" | "mohawk" => -2.0,
        "receding" | "bald" => f64::NEG_INFINITY,
        _ => 0.0,
    }
}

/// The weight a hair style has on a look leaning `lean`.
fn hair_weight(hair: &str, lean: &str) -> f64 {
    let side = lean_hair(hair);
    if side == f64::NEG_INFINITY {
        return if lean == "feminine" { 0.0 } else { 1.0 };
    }
    let toward = if lean == "feminine" { side } else { -side };
    if toward > 0.0 {
        toward
    } else if toward < 0.0 {
        1.0 / -toward
    } else {
        1.0
    }
}

/// A recipe with `mouth`, as looks were before expressions and lips, as one with them: thin and
/// full are lips, the rest expressions, a list split between the two.
fn from_mouth(recipe: Map<String, Value>) -> Map<String, Value> {
    let Some(mouth) = recipe.get("mouth") else {
        return recipe;
    };
    let choices: Vec<&str> = match mouth {
        Value::Array(list) => list.iter().filter_map(Value::as_str).collect(),
        other => other.as_str().into_iter().collect(),
    };
    let lip_shape = |m: &&str| *m == "thin" || *m == "full";
    let expressions: Vec<&str> = choices.iter().copied().filter(|m| !lip_shape(m)).collect();
    let mut lips: Vec<&str> = choices.iter().copied().filter(lip_shape).collect();
    if !expressions.is_empty() && !lips.is_empty() {
        lips.push("default");
    }
    let one = |list: &[&str], none: &str| match list {
        [] => Value::from(none),
        [only] => Value::from(*only),
        many => Value::from(many.to_vec()),
    };
    let mut out = Map::new();
    out.insert("expression".into(), one(&expressions, "neutral"));
    out.insert("lips".into(), one(&lips, "default"));
    for (k, v) in recipe {
        if k != "mouth" {
            out.insert(k, v);
        }
    }
    out
}

/// A loadout's or coloration's weight: its own where that's a positive number, else 1.
fn weight(v: &Value) -> f64 {
    match v.get("weight").and_then(Value::as_f64) {
        Some(w) if w > 0.0 => w,
        _ => 1.0,
    }
}

/// Whether two values have the same JavaScript `typeof`.
fn same_type(a: &Value, b: &Value) -> bool {
    matches!(
        (a, b),
        (Value::String(_), Value::String(_))
            | (Value::Number(_), Value::Number(_))
            | (Value::Bool(_), Value::Bool(_))
            | (
                Value::Array(_) | Value::Object(_) | Value::Null,
                Value::Array(_) | Value::Object(_) | Value::Null
            )
    )
}

/// The value's string, where it's one.
fn text(v: Option<&Value>) -> Option<&str> {
    v.and_then(Value::as_str)
}

/// Whether a value is a `#rrggbb` color.
fn is_color(v: &Value) -> bool {
    v.as_str().is_some_and(is_hex)
}

/// How tall a creature's look stands at height 1, in feet, where it's on a frame of its own.
pub type NativeHeight<'a> = &'a dyn Fn(&Look, &Bodies) -> Option<f64>;

/// A look with every choice made, as JSON: the recipe's settings over its body's and the
/// defaults, ranges and lists picked from by `random` (returning 0 to 1), a creature sized by
/// `native_height`.
pub fn resolve_recipe_value(
    own: &Value,
    bodies: &Bodies,
    native_height: NativeHeight,
    random: &mut dyn FnMut() -> f64,
) -> Map<String, Value> {
    let empty = Map::new();
    let own = own.as_object().unwrap_or(&empty);
    let own_body = text(own.get("body"));
    let creature = own_body.and_then(|b| bodies.get(b));
    let body = creature.map(|b| b.look.clone()).unwrap_or_default();
    let loadouts: Vec<Map<String, Value>> = {
        let given = match own.get("loadouts") {
            Some(v) if !v.is_null() => Some(v),
            _ => body.get("loadouts"),
        };
        match given {
            Some(Value::Array(list)) => list.iter().filter_map(|l| l.as_object().cloned()).collect(),
            Some(Value::Object(one)) => vec![one.clone()],
            _ => Vec::new(),
        }
    };
    // One outfit, picked by weight.
    let mut at = if loadouts.is_empty() {
        0.0
    } else {
        random()
            * loadouts
                .iter()
                .map(|l| weight(&Value::Object(l.clone())))
                .sum::<f64>()
    };
    let outfit = loadouts
        .iter()
        .find(|l| {
            at -= weight(&Value::Object((*l).clone()));
            at < 0.0
        })
        .or(loadouts.last())
        .cloned()
        .unwrap_or_default();
    let colors_of = |m: &Map<String, Value>| {
        m.get("colors")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default()
    };
    let mut merged = body.clone();
    for (k, v) in outfit.iter().chain(own.iter()) {
        merged.insert(k.clone(), v.clone());
    }
    let mut colors = colors_of(&body);
    for (k, v) in colors_of(&outfit).into_iter().chain(colors_of(own)) {
        colors.insert(k, v);
    }
    merged.insert("colors".into(), Value::Object(colors));
    let recipe = from_mouth(merged);

    let humanoid = creature.is_none_or(|b| b.skeleton == "humanoid");
    let person = match own.get("body") {
        None | Some(Value::Null) | Some(Value::Bool(false)) => true,
        Some(Value::String(s)) => s.is_empty() || s == "humanoid",
        Some(Value::Number(n)) => n.as_f64() == Some(0.0),
        _ => false,
    };
    // Only a recipe that leaves something to chance leans: a character's own look is all settled.
    let chancy = recipe.iter().any(|(key, v)| {
        DEFAULT_LOOK.contains_key(key)
            && !["jewelry", "face", "colors", "armor"].contains(&key.as_str())
            && v.is_array()
    });
    let named_lean = text(recipe.get("lean")).filter(|l| LEANS.contains(l));
    let lean: Option<&str> = if !humanoid || !(chancy || named_lean.is_some()) {
        None
    } else if let Some(l) = named_lean {
        Some(l)
    } else {
        Some(LEANS[if random() < 0.5 { 0 } else { 1 }])
    };

    let mut look = DEFAULT_LOOK.clone();
    // A headless body is only so when it's asked for, as an other eye is.
    if recipe.get("headless").and_then(Value::as_bool) == Some(true) {
        look.insert("headless".into(), true.into());
    }
    // So is a young one, and what a troll grows or carries is only there when it's listed.
    if recipe.get("young").and_then(Value::as_bool) == Some(true) {
        look.insert("young".into(), true.into());
    }
    // Solid eyes too.
    if let Some(e) = recipe
        .get("eyeStyle")
        .and_then(Value::as_str)
        .filter(|e| *e != "ring" && EYE_STYLES.contains(e))
    {
        look.insert("eyeStyle".into(), e.into());
    }
    // So is a people of its own, which names the person models it's drawn on.
    if let Some(p) = recipe
        .get("people")
        .and_then(Value::as_str)
        .filter(|p| !p.is_empty() && *p != "person")
    {
        look.insert("people".into(), p.into());
    }
    let trappings: Vec<Value> = recipe
        .get("trappings")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|t| t.is_string())
        .cloned()
        .collect();
    if !trappings.is_empty() {
        look.insert("trappings".into(), Value::Array(trappings));
    }
    let list = |v: Option<&Value>| v.and_then(Value::as_array).cloned().unwrap_or_default();
    for (key, value) in &recipe {
        if !DEFAULT_LOOK.contains_key(key) {
            continue;
        }
        match key.as_str() {
            "colors" => {
                if let Value::Object(parts) = value {
                    for (part, color) in parts {
                        let picked = pick(color, None, lean, random);
                        let defaults = DEFAULT_LOOK["colors"].as_object().unwrap();
                        // An other eye is only there when it's picked: heterochromia.
                        let known = defaults.contains_key(part) || part == "otherEye";
                        if known && is_color(&picked) {
                            look["colors"]
                                .as_object_mut()
                                .unwrap()
                                .insert(part.clone(), picked);
                        }
                    }
                }
            }
            "armor" => {
                let mut armor = Map::new();
                for slot in ARMOR_SLOTS {
                    let Some(piece) = value.get(slot).filter(|p| is_truthy(p)) else {
                        continue;
                    };
                    let kind = pick(piece.get("type").unwrap_or(&Value::Null), None, lean, random);
                    let Some(kind) = kind
                        .as_str()
                        .filter(|k| ARMOR_TYPES.contains(k))
                        .map(str::to_string)
                    else {
                        continue;
                    };
                    let style = pick(piece.get("style").unwrap_or(&Value::Null), None, lean, random);
                    let given = list(piece.get("colors"));
                    let colors: Vec<Value> = (0..2)
                        .map(|i| {
                            let picked = pick(given.get(i).unwrap_or(&Value::Null), None, lean, random);
                            if is_color(&picked) {
                                picked
                            } else {
                                Value::from(armor_colors(&kind)[i])
                            }
                        })
                        .collect();
                    let style = style
                        .as_str()
                        .filter(|s| ARMOR_STYLES.contains(s))
                        .unwrap_or("fine");
                    armor.insert(
                        slot.into(),
                        json!({ "type": kind, "style": style, "colors": colors }),
                    );
                }
                look.insert("armor".into(), Value::Object(armor));
            }
            "jewelry" | "face" => {
                let allowed: &[&str] = if key == "jewelry" { &JEWELRY } else { &FACE };
                let kept: Vec<Value> = list(Some(value))
                    .into_iter()
                    .filter(|j| j.as_str().is_some_and(|j| allowed.contains(&j)))
                    .collect();
                look.insert(key.clone(), Value::Array(kept));
            }
            _ => {
                let picked = pick(value, Some(key), lean, random);
                if same_type(&picked, &DEFAULT_LOOK[key]) {
                    look.insert(key.clone(), picked);
                }
            }
        }
    }
    let num = |look: &Map<String, Value>, key: &str| look.get(key).and_then(Value::as_f64).unwrap_or(0.0);
    if let (Some(lean), true) = (lean, person) {
        let side = if lean == "feminine" { 1.0 } else { -1.0 };
        for key in LEAN_LOWER
            .iter()
            .filter(|k| **k != "height" && !recipe.contains_key(**k))
        {
            let v = (num(&look, key) - side * LEAN_SHIFT).clamp(0.0, 1.0);
            look.insert((*key).into(), Value::from(v));
        }
        for key in LEAN_HIGHER.iter().filter(|k| !recipe.contains_key(**k)) {
            let v = (num(&look, key) + side * LEAN_SHIFT).clamp(0.0, 1.0);
            look.insert((*key).into(), Value::from(v));
        }
        if !recipe.contains_key("bodyType") {
            let body_type = if lean == "feminine" { "female" } else { "male" };
            look.insert("bodyType".into(), Value::from(body_type));
        }
        // The bust no body draws now, still rolled so a seeded look fills in as it always has.
        if lean == "feminine" && !recipe.contains_key("bust") {
            look.insert("bust".into(), Value::from(0.3 + 0.5 * random()));
        }
    }
    // A look from before body types, with a bust, is a woman's.
    if person && !recipe.contains_key("bodyType") && num(&recipe, "bust") > 0.0 {
        look.insert("bodyType".into(), Value::from("female"));
    }
    let lists: [(&str, &[&str]); 19] = [
        ("hair", &HAIR),
        ("bodyType", &BODY_TYPES),
        ("beard", &BEARD),
        ("expression", &EXPRESSIONS),
        ("lips", &LIPS),
        ("ears", &EARS),
        ("nose", &NOSE),
        ("tusks", &TUSKS),
        ("muzzle", &MUZZLE),
        ("horns", &HORNS),
        ("crest", &CREST),
        ("tail", &TAIL),
        ("wings", &WINGS),
        ("flesh", &FLESH),
        ("gait", &GAIT),
        ("unarmed", &UNARMED),
        ("lower", &LOWER),
        ("hands", &HANDS),
        ("lowerArms", &LOWER_ARMS),
    ];
    for (key, options) in lists {
        if !text(look.get(key)).is_some_and(|v| options.contains(&v)) {
            look.insert(key.into(), DEFAULT_LOOK[key].clone());
        }
        // A person's body draws only its own hair styles.
        if person && !text(look.get("hair")).is_some_and(|v| PERSON_HAIR.contains(&v)) {
            look.insert("hair".into(), DEFAULT_LOOK["hair"].clone());
        }
    }
    if !text(look.get("weapon")).is_some_and(|v| WEAPONS.contains(&v)) {
        look.insert("weapon".into(), DEFAULT_LOOK["weapon"].clone());
    }
    let two_handed = text(look.get("weapon"))
        .and_then(held)
        .is_some_and(|h| h.two_handed);
    if !text(look.get("offhand")).is_some_and(|v| OFFHANDS.contains(&v)) || two_handed {
        look.insert("offhand".into(), DEFAULT_LOOK["offhand"].clone());
    }
    for key in ["weaponStyle", "offhandStyle"] {
        if !text(look.get(key)).is_some_and(|v| WEAPON_STYLES.contains(&v)) {
            look.insert(key.into(), DEFAULT_LOOK[key].clone());
        }
    }
    for key in ["weaponColors", "offhandColors"] {
        if let Some(Value::Array(pair)) = own.get(key)
            && pair.len() == 2
            && pair.iter().all(is_color)
        {
            look.insert(key.into(), Value::Array(pair.clone()));
        }
    }
    // A body painted by colorations wears the one the recipe names, or one of those it names, or
    // of all of them but those worn only where named, picked by weight; the recipe's colors go
    // over its colors by name.
    let named: Vec<&Value> = match own.get("coloration") {
        Some(Value::Array(list)) => list.iter().collect(),
        Some(one) => vec![one],
        None => Vec::new(),
    };
    let names = |c: &Value| c.get("name").is_some_and(|n| named.contains(&n));
    let all = creature.map(|c| c.colorations.as_slice()).unwrap_or_default();
    let any_named = all.iter().any(names);
    let mut colorations: Vec<&Value> = all
        .iter()
        .filter(|c| names(c) || (!any_named && !named_only(c)))
        .collect();
    if colorations.is_empty() {
        colorations.extend(creature.and_then(BodyDef::default_coloration));
    }
    if !colorations.is_empty() {
        let mut left = random() * colorations.iter().map(|c| weight(c)).sum::<f64>();
        let picked = colorations
            .iter()
            .find(|c| {
                left -= weight(c);
                left < 0.0
            })
            .or(colorations.last())
            .unwrap();
        look.insert(
            "coloration".into(),
            picked.get("name").cloned().unwrap_or(Value::Null),
        );
        // The old slot names still reach the colors they painted.
        fn renamed(k: &str) -> &str {
            match k {
                "skin" => "coat",
                "hair" => "back",
                "secondary" => "bare",
                other => other,
            }
        }
        let picked_colors = picked
            .get("colors")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let mut given = colors_of(&outfit);
        for (k, v) in colors_of(own) {
            given.insert(k, v);
        }
        let mut paints = Map::new();
        for (k, v) in given.into_iter().filter(|(_, v)| is_color(v)) {
            let name = if picked_colors.contains_key(&k) {
                k.clone()
            } else {
                renamed(&k).to_string()
            };
            paints.insert(name, v);
        }
        if !paints.is_empty() {
            look.insert("paints".into(), Value::Object(paints));
        }
    }
    // A creature stands at its body's size times its own scale, unless its recipe gives a height.
    // A body smaller than a person is drawn bigger, so it reads from as far off as it notices you.
    if let Some(creature) = creature {
        let one = Value::from(1);
        let scale = pick(
            own.get("scale").filter(|v| !v.is_null()).unwrap_or(&one),
            None,
            lean,
            random,
        );
        let scale = scale.as_f64().map_or(1.0, |s| s.clamp(0.5, MAX_LOOK_SCALE));
        look.insert("scale".into(), Value::from(scale));
        let native = native_height(&Look::from_value(&Value::Object(look.clone())), bodies)
            .unwrap_or(NATIVE_FT)
            * creature.scale.unwrap_or(1.0);
        let size = native * grown(native);
        if !own.contains_key("height") {
            look.insert("height".into(), Value::from(size * scale));
        }
        // How far it reaches from its middle, at its size.
        let reach = creature.reach.unwrap_or(native.min(6.0) * 0.75) * (num(&look, "height") / native);
        look.insert("reach".into(), Value::from(reach));
    }
    look
}

/// A value picked from a recipe's setting `key`: a number from `[low, high]`, rolled toward the
/// lean's side for the sliders it leans, or one of a list of strings, hair and beards weighted by the
/// lean; anything else as it is.
fn pick(value: &Value, key: Option<&str>, lean: Option<&str>, random: &mut dyn FnMut() -> f64) -> Value {
    if let Value::Array(list) = value {
        if list.len() == 2 && list.iter().all(Value::is_number) {
            let roll = random();
            let toward = match (lean, key) {
                (Some(l), Some(k)) if LEAN_LOWER.contains(&k) => {
                    if l == "feminine" {
                        -1
                    } else {
                        1
                    }
                }
                (Some(l), Some(k)) if LEAN_HIGHER.contains(&k) => {
                    if l == "feminine" {
                        1
                    } else {
                        -1
                    }
                }
                _ => 0,
            };
            let share = match toward {
                t if t < 0 => roll.powf(LEAN_POWER),
                t if t > 0 => 1.0 - (1.0 - roll).powf(LEAN_POWER),
                _ => roll,
            };
            let (lo, hi) = (list[0].as_f64().unwrap_or(0.0), list[1].as_f64().unwrap_or(0.0));
            return Value::from(lo + (hi - lo) * share);
        }
        if !list.is_empty() && list.iter().all(Value::is_string) {
            let names: Vec<&str> = list.iter().filter_map(Value::as_str).collect();
            let mut options: Vec<(&str, f64)> = names.iter().map(|v| (*v, 1.0)).collect();
            if let (Some(l), Some("hair")) = (lean, key) {
                options = names.iter().map(|v| (*v, hair_weight(v, l))).collect();
            }
            if lean == Some("feminine") && key == Some("beard") {
                options = names
                    .iter()
                    .map(|v| (*v, if *v == "none" { 1.0 } else { 0.0 }))
                    .collect();
            }
            let total: f64 = options.iter().map(|(_, w)| w).sum();
            if total <= 0.0 {
                let i = (random() * names.len() as f64).floor() as usize % names.len();
                return Value::from(names[i]);
            }
            let mut left = random() * total;
            let found = options.iter().find(|(_, w)| {
                left -= w;
                left < 0.0
            });
            return Value::from(found.or(options.last()).map_or("", |(v, _)| *v));
        }
    }
    value.clone()
}

/// Whether a value counts as true in JavaScript.
pub fn is_truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// A look with every choice made (resolve_recipe_value), as a Look.
pub fn resolve_recipe(
    own: &Value,
    bodies: &Bodies,
    native_height: NativeHeight,
    random: &mut dyn FnMut() -> f64,
) -> Look {
    Look::from_value(&Value::Object(resolve_recipe_value(
        own,
        bodies,
        native_height,
        random,
    )))
}
