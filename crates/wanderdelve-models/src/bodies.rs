//! Bodies, as a characters package's `assets/bodies/<name>.body.json` has them (the old client's
//! `character/bodies/*.json`): the skeleton a body is built on, how big it stands, the look its
//! creatures pick from, and the colorations that paint it.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

/// One body.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BodyDef {
    /// The skeleton it's built on: `humanoid`, or a creature frame's.
    pub skeleton: String,
    /// Its size against its frame's own.
    pub scale: Option<f64>,
    /// How far it reaches from its middle, at its own size.
    pub reach: Option<f64>,
    /// The recipe its creatures' looks are picked from, under a world's own.
    pub look: Map<String, Value>,
    /// Its patterns by name, each `{ areas, groups, colors }` (paint.rs).
    pub patterns: Map<String, Value>,
    /// Its colorations, each `{ name, pattern, colors, weight }`.
    pub colorations: Vec<Value>,
    /// Its own groups of areas, each a list of areas and other groups.
    pub groups: Map<String, Value>,
    /// The shape its skeleton's frame builds it from (monster-models' `frames`), for a creature.
    pub shape: Map<String, Value>,
    /// The model it's drawn from, by its id, where it names one: its own name's otherwise.
    pub model: Option<String>,
    /// The preset of its model its look, colorations, patterns and groups start from, if any.
    pub preset: Option<String>,
}

impl BodyDef {
    /// The coloration a look that names none wears: its first that a random pick can land on, or
    /// its first when every one is worn only where named.
    pub fn default_coloration(&self) -> Option<&Value> {
        self.colorations
            .iter()
            .find(|c| !named_only(c))
            .or(self.colorations.first())
    }

    /// A body from its JSON.
    pub fn parse(json: &str) -> serde_json::Result<Self> {
        let value: Value = serde_json::from_str(json)?;
        Ok(Self::from_value(&value))
    }

    /// A body from its JSON, as parsed. What it lacks is left empty.
    pub fn from_value(value: &Value) -> Self {
        let object = |key: &str| {
            value
                .get(key)
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default()
        };
        Self {
            skeleton: value
                .get("skeleton")
                .and_then(Value::as_str)
                .unwrap_or("humanoid")
                .to_string(),
            scale: value.get("scale").and_then(Value::as_f64),
            reach: value.get("reach").and_then(Value::as_f64),
            look: object("look"),
            patterns: object("patterns"),
            colorations: value
                .get("colorations")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default(),
            groups: object("groups"),
            shape: object("shape"),
            model: value.get("model").and_then(Value::as_str).map(str::to_string),
            preset: value.get("preset").and_then(Value::as_str).map(str::to_string),
        }
    }
}

impl BodyDef {
    /// The id of the model a body named `name` is drawn from: the one it names, or its own name.
    pub fn model_of<'a>(&'a self, name: &'a str) -> &'a str {
        self.model.as_deref().unwrap_or(name)
    }

    /// The body with preset `preset` under it, as a model carries one: the preset's look with the
    /// body's own over it, a setting at a time, and the preset's colorations, patterns and groups
    /// where the body has none of its own.
    pub fn over(&self, preset: &Value) -> BodyDef {
        let mut body = self.clone();
        let mut look = preset["look"].as_object().cloned().unwrap_or_default();
        look.extend(self.look.clone());
        body.look = look;
        if body.colorations.is_empty() {
            body.colorations = preset["colorations"].as_array().cloned().unwrap_or_default();
        }
        for (mine, key) in [(&mut body.patterns, "patterns"), (&mut body.groups, "groups")] {
            if mine.is_empty() {
                *mine = preset[key].as_object().cloned().unwrap_or_default();
            }
        }
        body
    }
}

/// Whether a coloration is worn only by looks that name it, left out of random picks: its weight
/// is 0.
pub fn named_only(coloration: &Value) -> bool {
    coloration.get("weight").and_then(Value::as_f64) == Some(0.0)
}

/// The preset `name` of model `model`, if it carries one.
pub fn preset<'a>(model: &'a super::gltf::Model, name: &str) -> Option<&'a Value> {
    model.extras["presets"].get(name).filter(|p| p.is_object())
}

/// The bodies in use, by name.
#[derive(Debug, Clone, Default)]
pub struct Bodies {
    by_name: BTreeMap<String, BodyDef>,
}

impl Bodies {
    /// No bodies: every look is a person's.
    pub fn new() -> Self {
        Self::default()
    }

    /// Puts a body in use under `name`.
    pub fn insert(&mut self, name: impl Into<String>, body: BodyDef) {
        self.by_name.insert(name.into(), body);
    }

    /// Each body's name and body, by name, to change.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&str, &mut BodyDef)> {
        self.by_name.iter_mut().map(|(k, v)| (k.as_str(), v))
    }

    /// Each body's name and body, by name.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &BodyDef)> {
        self.by_name.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// The body of a name, the shipped ones answering to `core:<name>` too.
    pub fn get(&self, name: &str) -> Option<&BodyDef> {
        self.by_name
            .get(name)
            .or_else(|| name.strip_prefix("core:").and_then(|n| self.by_name.get(n)))
    }
}

/// A look with its body's coloration put into its colors: each of the coloration's colors on
/// the slot its pattern paints with it, then the look's own paints over them.
pub fn colored(look: &super::look::Look, bodies: &Bodies) -> super::look::Look {
    let mut out = look.clone();
    let name = look.body.strip_prefix("core:").unwrap_or(&look.body);
    let mut put = |slot: &str, hex: &str| match out.colors.iter_mut().find(|(k, _)| k == slot) {
        Some((_, v)) => *v = hex.to_string(),
        None => out.colors.push((slot.to_string(), hex.to_string())),
    };
    if let Some(body) = bodies.get(name) {
        let picked = body
            .colorations
            .iter()
            .find(|c| c["name"].as_str() == look.coloration.as_deref())
            .or(body.default_coloration());
        if let Some(picked) = picked {
            let pattern = picked["pattern"].as_str().and_then(|p| body.patterns.get(p));
            for slot in ["skin", "hair", "eyes", "horn", "leaf"] {
                // The color a pattern paints a slot's area with, by name, or the slot's own name.
                let by = pattern
                    .and_then(|p| p["areas"].get(slot))
                    .map_or(slot, |a| a.as_str().or(a["color"].as_str()).unwrap_or(slot));
                if let Some(hex) = picked["colors"][by].as_str() {
                    put(slot, hex);
                }
            }
        }
    }
    for (slot, hex) in &look.paints {
        put(slot, hex);
    }
    out
}
