//! People as model source files, in the creatures' format (see `source`), as modular pieces:
//!
//! - A body for each body type, `bodies/<body>.glb`: broad, even and curved. Its parts are the
//!   regions of the body in plain clothes (body, chest, hands, legs, feet), each region's corners
//!   skinned to the one skeleton every body and piece shares. Hair, beards, ears, noses and the
//!   rest are options, each a part of its own, so any mix of them goes on together.
//! - A piece for each armor slot and type on each body, `pieces/<body>/<slot>-<type>.glb`, worn in
//!   place of the regions its `.json` says it `replaces`, taking away the parts it `covers`. It's
//!   fine as it stands; tattered and savage are options, `style=tattered` and `style=savage`.
//! - Every file has the body's sliders as shape keys, `height` among them, so a piece follows the
//!   body it's worn on. A body's `.json` holds the origins as presets: each slider's range for the
//!   origin, and the options its people have. It holds every creature on a person's skeleton as a
//!   preset too, by its body: its look, colorations and patterns.
//! - Clips ride in the bodies only. They're the stock person clips, retargeted.
//! - A file for each weapon and off-hand item, `weapons/<kind>.glb`, on one bone, `weapon`, at its
//!   grip. It's fine as it stands; crude and savage are options, `style=crude` and `style=savage`.
//!   Its `.json` says where it rides on a body, in hand and put away, in each hand it can be held
//!   in.

use std::path::Path;

use anyhow::Context;
use serde_json::{Map, Value, json};

use super::bodies::Bodies;
use super::clips::Baked;
use super::export::{Choice, armor_choices, choices, export_person_with, export_weapon};
use super::gltf::{Model, Part};
use super::look::{self, Look};
use super::paint::Painter;
use super::rules::HEIGHTS;
use super::source::{Coloration, LICENSE, METERS, gltf};

/// The body types, by the names the files have and the names looks have for them.
pub const BODY_TYPES: [(&str, &str); 3] = [("broad", "male"), ("even", "andro"), ("curved", "female")];

/// The colors a piece of each type is shown in by itself: its main color, then its trim's.
const PIECE_COLORS: [(&str, [&str; 2]); 4] = [
    ("cloth", ["#5a6a7a", "#c0a870"]),
    ("leather", ["#6b4a2e", "#3f2b1a"]),
    ("chain", ["#8a8e94", "#4a3a2a"]),
    ("plate", ["#c0c6cc", "#2a3a5a"]),
];

/// A file's `.glb` and the `.json` beside it, by the path they go at without the extension.
pub struct Written {
    pub path: String,
    pub glb: Vec<u8>,
    pub meta: Value,
}

/// An origin: its id, its name, and the look its people are built in, as its record has it.
pub struct Origin {
    pub id: String,
    pub name: String,
    pub look: Value,
}

/// The origins in records `records`, each an origin's record.
pub fn origins_of(records: &[Value]) -> Vec<Origin> {
    records
        .iter()
        .filter_map(|r| {
            Some(Origin {
                id: r["id"].as_str()?.to_string(),
                name: r["name"].as_str().unwrap_or("").to_string(),
                look: r.get("look").cloned().unwrap_or(json!({})),
            })
        })
        .collect()
}

/// An origin's look for a body's `.json`: its height in meters, the rest as it is.
fn preset(o: &Origin) -> Value {
    let mut look = o.look.clone();
    if let Some(h) = look.get_mut("height") {
        let meters = |v: &Value| v.as_f64().map(|f| (f * f64::from(METERS) * 1e4).round() / 1e4);
        let inmeters = match &*h {
            Value::Array(range) => json!(range.iter().map(meters).collect::<Vec<_>>()),
            one => json!(meters(one)),
        };
        *h = inmeters;
    }
    json!({"name": o.name, "look": look})
}

/// The preset of every creature on a person's skeleton, by its body, as each person model carries
/// them: a creature's body type picks which model it's drawn on.
pub fn creature_presets(bodies: &Bodies) -> Value {
    let mut names: Vec<&str> = bodies
        .iter()
        .filter(|(n, b)| *n != "humanoid" && b.skeleton == "humanoid")
        .map(|(n, _)| n)
        .collect();
    names.sort();
    Value::Object(
        names
            .into_iter()
            .filter_map(|n| Some((n.to_string(), super::source::preset(n, bodies)?)))
            .collect(),
    )
}

/// The one plain coloration of raw look `raw`.
fn plain(raw: Value, bodies: &Bodies) -> Vec<Coloration> {
    vec![Coloration {
        name: "plain".into(),
        record: json!({"name": "plain"}),
        painter: Painter::for_look(&Look::from_value(&raw), bodies),
    }]
}

/// The `.json` beside a person's file: what it is, the licence and credits, and what our models
/// need besides.
fn meta(name: &str, file: &str, model: &Model, what: Value) -> Value {
    let e = &model.extras;
    let joints: Map<String, Value> = e["joints"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, list)| {
            let list: Vec<[f64; 3]> = serde_json::from_value(list.clone()).unwrap_or_default();
            let list: Vec<[f64; 3]> = list.iter().map(|m| m.map(|v| v * f64::from(METERS))).collect();
            (k.clone(), json!(list))
        })
        .collect();
    let mut credits = vec![json!({"what": "shape and paint", "by": "WanderDelve's character builder"})];
    if !model.clips.is_empty() {
        credits.push(
            json!({"what": "clips", "by": "Universal Animation Library by Quaternius (CC0), retargeted"}),
        );
    }
    let mut out = json!({
        "name": name,
        "family": "person",
        "file": file,
        "license": LICENSE,
        "credits": credits,
        "height": e["height"].as_f64().map(|h| h * f64::from(METERS)),
        "colorations": ["plain"],
        "game": {
            "sliders": e["sliders"],
            "shaderMarks": e["shaderMarks"],
            "paints": e["paints"],
            "wears": e["wears"],
            "options": e["options"],
            "joints": joints,
            "clips": e["clips"],
        },
    });
    // The heights a person's `height` slider spans, from 0 to 1.
    if e["sliders"].get("height").is_some() {
        out["game"]["heights"] = json!(HEIGHTS.map(|h| (h * f64::from(METERS) * 1e4).round() / 1e4));
    }
    if let (Some(o), Some(w)) = (out.as_object_mut(), what.as_object()) {
        o.extend(w.clone());
    }
    out
}

/// A person model's body: its parts and options but its armor's, and its clips.
fn body_of(model: &Model) -> Model {
    // Armor goes in its pieces; what's worn together with it stays in the body.
    let armor = |name: &str| name.starts_with("armor:") && !name.contains('+');
    let mut body = model.clone();
    body.parts.retain(|p| !armor(&p.name));
    if let Some(options) = body.extras["options"].as_array_mut() {
        options.retain(|o| !armor(o["key"].as_str().unwrap_or("")));
    }
    body.extras.as_object_mut().map(|o| o.remove("person"));
    body
}

/// A person model's piece for `slot` of type `kind`: the parts its styles put on, the fine one
/// shown as `<slot>-<kind>`, the others options of `style`; no clips. Gives back too the regions
/// it replaces and the parts it covers.
fn piece_of(model: &Model, slot: &str, kind: &str) -> Option<(Model, Value, Value)> {
    let key = format!("armor:{slot}");
    let options = model.extras["options"].as_array()?;
    let of = |value: &str| {
        options
            .iter()
            .find(|o| o["key"] == key.as_str() && o["value"] == value)
    };
    let fine = of(kind)?;
    let name = format!("{slot}-{kind}");
    let part_of = |o: &Value| -> Option<Part> {
        let wanted = o["parts"].as_array()?.first()?.as_str()?;
        model.parts.iter().find(|p| p.name == wanted).cloned()
    };
    let mut parts = Vec::new();
    let mut shown = part_of(fine)?;
    shown.name = name.clone();
    shown.shown = true;
    shown.extras = Value::Null;
    parts.push(shown);
    let mut styles = Vec::new();
    for style in ["tattered", "savage"] {
        let Some(mut part) = of(&format!("{kind}-{style}")).and_then(part_of) else {
            continue;
        };
        part.name = format!("{name}|style={style}");
        part.extras = json!({"option": "style", "value": style});
        styles.push(json!({"key": "style", "value": style, "parts": [part.name], "hides": [name]}));
        parts.push(part);
    }
    let mut piece = model.clone();
    piece.parts = parts;
    piece.clips = Vec::new();
    if let Some(o) = piece.extras.as_object_mut() {
        o.remove("person");
        o.insert("options".into(), json!(styles));
        o.insert("clips".into(), json!({}));
    }
    Some((
        piece,
        fine["hides"].clone(),
        fine.get("covers").cloned().unwrap_or(json!([])),
    ))
}

/// Every person's files: each body type's body, and its pieces, with the stock person clips
/// `baked` holds and `origins` as the bodies' presets, and every weapon's.
pub fn people(bodies: &Bodies, baked: Option<&Baked>, origins: &[Origin]) -> Vec<Written> {
    let mut all: Vec<Choice> = choices();
    all.extend(armor_choices(&["tattered", "savage"]));
    for set in [
        &look::CULT_TRAPPINGS[..],
        &look::ORC_TRAPPINGS,
        &look::GOBLIN_TRAPPINGS,
        &look::OGRE_TRAPPINGS,
        &look::TRAPPINGS,
    ] {
        all.extend(trapping_choices(set));
    }
    let mut out = people_with(bodies, baked, origins, &all);
    out.extend(weapons(bodies));
    out
}

/// An option for each of `trappings`.
pub fn trapping_choices(trappings: &[&str]) -> Vec<Choice> {
    trappings
        .iter()
        .map(|t| Choice {
            key: "trappings".into(),
            value: (*t).into(),
            patch: json!({"trappings": [t]}),
        })
        .collect()
}

/// What each person's body wears together, by option key and value, a set for each of its
/// loadouts: its trappings, the dead's flesh, a body trailing away below the hips or carrying its
/// head, its hands where they're bare, and each piece of armor, its own where it has no loadouts.
pub fn worn_together(bodies: &Bodies) -> Vec<Vec<(String, String)>> {
    let mut out = Vec::new();
    for (_, body) in bodies.iter().filter(|(_, b)| b.skeleton == "humanoid") {
        let look = &body.look;
        let text = |key: &str| look.get(key).and_then(Value::as_str);
        let mut worn: Vec<(String, String)> = look
            .get("trappings")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|t| ("trappings".to_string(), t.to_string()))
            .collect();
        if let Some(flesh) = text("flesh").filter(|f| super::toon::undead::DEAD.contains(f)) {
            worn.push(("flesh".into(), flesh.into()));
        }
        if let Some(lower) = text("lower").filter(|l| *l == "vortex") {
            worn.push(("lower".into(), lower.into()));
        }
        if look.get("headless").and_then(Value::as_bool) == Some(true) {
            worn.push(("headless".into(), "carried".into()));
        }
        if worn.is_empty() {
            continue;
        }
        if let Some(hands) = text("hands").filter(|h| *h != "hands") {
            worn.push(("hands".into(), hands.into()));
        }
        // A body wears its eyes with all it wears, each style it can have but plain rings.
        let eyes: Vec<&str> = match look.get("eyeStyle") {
            Some(Value::String(s)) => vec![s.as_str()],
            Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).collect(),
            _ => Vec::new(),
        };
        let eyes: Vec<Option<&str>> = match eyes.iter().filter(|e| !["ring", ""].contains(*e)).count() {
            0 => vec![None],
            _ => eyes
                .iter()
                .map(|e| Some(*e).filter(|e| !["ring", ""].contains(e)))
                .collect(),
        };
        let first = out.len();
        let loadouts: Vec<&Value> = look
            .get("loadouts")
            .and_then(Value::as_array)
            .map(|l| l.iter().collect())
            .unwrap_or_default();
        let armors: Vec<&Value> = if loadouts.is_empty() {
            vec![look.get("armor").unwrap_or(&Value::Null)]
        } else {
            loadouts.iter().map(|l| &l["armor"]).collect()
        };
        for armor in armors {
            for pieces in armor_sets(armor) {
                let mut set = worn.clone();
                set.extend(pieces);
                out.push(set);
            }
        }
        let sets: Vec<Vec<(String, String)>> = out.drain(first..).collect();
        for set in sets {
            for e in &eyes {
                let mut with = set.clone();
                if let Some(e) = e {
                    with.push(("eyeStyle".into(), (*e).to_string()));
                }
                out.push(with);
            }
        }
    }
    out
}

/// Each way `armor` can be worn, by option key and value: a piece whose style is a list is worn
/// in each of them.
fn armor_sets(armor: &Value) -> Vec<Vec<(String, String)>> {
    let mut sets = vec![Vec::new()];
    for (slot, piece) in armor.as_object().into_iter().flatten() {
        let Some(kind) = piece["type"].as_str() else {
            continue;
        };
        let styles: Vec<&str> = match &piece["style"] {
            Value::Array(a) => a.iter().filter_map(Value::as_str).collect(),
            Value::String(s) => vec![s.as_str()],
            _ => vec!["fine"],
        };
        let values: Vec<String> = styles
            .iter()
            .map(|style| match *style {
                style if look::ARMOR_STYLES[1..].contains(&style) => format!("{kind}-{style}"),
                _ => kind.to_string(),
            })
            .collect();
        let mut values = values;
        values.dedup();
        sets = sets
            .iter()
            .flat_map(|set| {
                values.iter().map(move |v| {
                    let mut with = set.clone();
                    with.push((format!("armor:{slot}"), v.clone()));
                    with
                })
            })
            .collect();
    }
    sets
}

/// A place an item rides, in meters.
fn place_in_meters(place: &Value) -> Value {
    let mut place = place.clone();
    if let Some(at) = place.get_mut("at") {
        let feet: [f64; 3] = serde_json::from_value(at.clone()).unwrap_or_default();
        *at = json!(feet.map(|v| v * f64::from(METERS)));
    }
    place
}

/// Every weapon's and off-hand item's file: each kind, fine, with its other styles as options.
pub fn weapons(bodies: &Bodies) -> Vec<Written> {
    let mut kinds: Vec<&str> = look::WEAPONS.to_vec();
    for k in look::OFFHANDS {
        if !kinds.contains(&k) {
            kinds.push(k);
        }
    }
    // A plain look's gear colors, with its primary color for the paint.
    let colors = Look::default().colors;
    let color = |name: &str| colors.iter().find(|(n, _)| n == name).map(|(_, c)| c.clone());
    let raw = json!({
        "body": "humanoid",
        "colors": {
            "steel": color("steel"),
            "wood": color("wood"),
            "metal": color("metal"),
            "paint": color("primary"),
        },
    });
    let mut out = Vec::new();
    for kind in kinds {
        let Some(mut model) = export_weapon(kind, "fine") else {
            continue;
        };
        let mut options = Vec::new();
        for style in look::WEAPON_STYLES.iter().filter(|s| **s != "fine") {
            let Some(other) = export_weapon(kind, style) else {
                continue;
            };
            let mut part = other.parts[0].clone();
            part.name = format!("{kind}|style={style}");
            part.shown = false;
            part.extras = json!({"option": "style", "value": style});
            // Its paints and wears are listed again in the fine one's lists.
            let mut g = |list: &str, i: u16| -> u16 {
                let entry = &other.extras[list][i as usize];
                let mine = model.extras[list].as_array_mut().expect("a list");
                let at = mine.iter().position(|e| e == entry).unwrap_or_else(|| {
                    mine.push(entry.clone());
                    mine.len() - 1
                });
                at as u16
            };
            part.paints = part.paints.iter().map(|&p| g("paints", p)).collect();
            part.wears = part
                .wears
                .iter()
                .map(|&w| if w == 0 { 0 } else { g("wears", w - 1) + 1 })
                .collect();
            options.push(json!({"key": "style", "value": style, "parts": [part.name], "hides": [kind]}));
            model.parts.push(part);
        }
        let places: Map<String, Value> = model.extras["places"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(hand, _)| *hand == "off" || look::WEAPONS.contains(&kind))
            .map(|(hand, p)| {
                let p = json!({"inHand": place_in_meters(&p["inHand"]), "away": place_in_meters(&p["away"])});
                (hand.clone(), p)
            })
            .collect();
        let hands: Vec<&String> = places.keys().collect();
        let mut meta = json!({
            "name": kind,
            "family": "weapon",
            "kind": "weapon",
            "file": format!("{kind}.glb"),
            "license": LICENSE,
            "credits": [{"what": "shape and paint", "by": "WanderDelve's character builder"}],
            "colorations": ["plain"],
            "styles": look::WEAPON_STYLES,
            "hands": hands,
            "game": {
                "paints": model.extras["paints"],
                "wears": model.extras["wears"],
                "options": options,
                "places": places,
            },
        });
        meta["type"] = json!(kind);
        if let Some(o) = model.extras.as_object_mut() {
            o.insert("options".into(), meta["game"]["options"].clone());
        }
        out.push(Written {
            path: format!("weapons/{kind}"),
            glb: gltf(&model, kind, &plain(raw.clone(), bodies)),
            meta,
        });
    }
    out
}

/// Every person's files as `people` writes them, with only options `all`: pieces only for the
/// armor among them.
pub fn people_with(
    bodies: &Bodies,
    baked: Option<&Baked>,
    origins: &[Origin],
    all: &[Choice],
) -> Vec<Written> {
    let presets: Map<String, Value> = origins.iter().map(|o| (o.id.clone(), preset(o))).collect();
    let mut out = Vec::new();
    let together = worn_together(bodies);
    for (name, body_type) in BODY_TYPES {
        let mut model = export_person_with(body_type, all, &together, baked);
        model.extras["presets"] = creature_presets(bodies);
        out.extend(person_files(bodies, &model, name, &presets));
    }
    out
}

/// Person model `model`'s files, as body type `name`: its body, with `presets` its origins, and
/// its pieces.
pub(super) fn person_files(
    bodies: &Bodies,
    model: &Model,
    name: &str,
    presets: &Map<String, Value>,
) -> Vec<Written> {
    let mut out = Vec::new();
    let raw = json!({"body": "humanoid", "bodyType": model.extras["person"], "hair": "bald"});
    let body = body_of(model);
    let file = format!("{name}.glb");
    out.push(Written {
        path: format!("bodies/{name}"),
        glb: gltf(&body, name, &plain(raw.clone(), bodies)),
        meta: meta(
            name,
            &file,
            &body,
            json!({
                "kind": "body",
                "origins": presets,
                "presets": super::source::presets_in_files(&model.extras["presets"]),
            }),
        ),
    });
    for slot in look::ARMOR_SLOTS {
        for (kind, colors) in PIECE_COLORS {
            let Some((piece, replaces, covers)) = piece_of(model, slot, kind) else {
                continue;
            };
            let mut worn = raw.clone();
            worn["armor"] = json!({slot: {"type": kind, "colors": colors}});
            let piece_name = format!("{slot}-{kind}");
            let what = json!({
                "kind": "piece",
                "body": name,
                "slot": slot,
                "type": kind,
                "styles": ["fine", "tattered", "savage"],
                "replaces": replaces,
                "covers": covers,
            });
            out.push(Written {
                path: format!("pieces/{name}/{piece_name}"),
                glb: gltf(&piece, &piece_name, &plain(worn, bodies)),
                meta: meta(&piece_name, &format!("{piece_name}.glb"), &piece, what),
            });
        }
    }
    out
}

/// Writes every person's files into folder `out`, with `manifest.json`
/// listing them, giving back how many there are.
pub fn write(
    bodies: &Bodies,
    baked: Option<&Baked>,
    origins: &[Origin],
    out: &Path,
) -> anyhow::Result<usize> {
    write_these(people(bodies, baked, origins), out)
}

/// Writes files `written` into folder `out` as `write` does, giving back how many there are.
pub fn write_these(written: Vec<Written>, out: &Path) -> anyhow::Result<usize> {
    let root = out;
    let mut listed = Vec::new();
    for w in written {
        let at = root.join(&w.path);
        std::fs::create_dir_all(at.parent().expect("a folder"))?;
        let glb = at.with_extension("glb");
        std::fs::write(&glb, &w.glb).with_context(|| format!("writing {}", glb.display()))?;
        std::fs::write(
            at.with_extension("json"),
            serde_json::to_string_pretty(&w.meta)? + "\n",
        )?;
        let mut entry = json!({
            "name": w.meta["name"],
            "kind": w.meta["kind"],
            "model": format!("{}.glb", w.path),
            "meta": format!("{}.json", w.path),
        });
        for k in ["body", "slot", "type", "hands"] {
            if let Some(v) = w.meta.get(k) {
                entry[k] = v.clone();
            }
        }
        listed.push(entry);
    }
    let manifest = json!({"license": LICENSE, "units": "meters", "people": listed});
    std::fs::write(
        root.join("manifest.json"),
        serde_json::to_string_pretty(&manifest)? + "\n",
    )?;
    Ok(listed.len())
}
