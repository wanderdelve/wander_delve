//! How abilities and statuses look, read from the world's classes: what the game doesn't play
//! but shows, as the old client's `abilities/timeline.js` reads it. Effects are stock visuals
//! configured by their parameters, so no ability has art of its own.

use std::collections::HashMap;

use egui::Color32;
use serde::Deserialize;
use serde_json::{Map, Value};

/// A stock visual as an ability or status sets it: its effect's name, when it plays and on whom,
/// its colours and scale, how long it lasts, and the parameters it sets over the stock ones.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Visual {
    pub effect: String,
    pub when: String,
    pub on: Option<String>,
    pub colors: Vec<String>,
    pub scale: Option<f64>,
    /// Seconds, "cast" for as long as the cast or channel, "status" for as long as a status.
    pub duration: Value,
    #[serde(flatten)]
    pub params: Map<String, Value>,
}

impl Visual {
    /// A parameter it sets, as a number.
    pub fn number(&self, key: &str) -> Option<f64> {
        self.params.get(key).and_then(Value::as_f64)
    }

    /// A parameter it sets, as text.
    pub fn text(&self, key: &str) -> Option<&str> {
        self.params.get(key).and_then(Value::as_str)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ChannelLook {
    pub duration: f64,
    pub ticks: i64,
}

/// What of an ability's effect shows: when it lands, and the area it covers.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct EffectLook {
    #[serde(rename = "type")]
    pub kind: String,
    pub affects: String,
    pub radius: f64,
    pub cone: Option<f64>,
    pub around: Option<String>,
    /// A move's kind, such as charge.
    #[serde(rename = "kind")]
    pub moves: String,
    pub speed: Option<f64>,
}

/// What of an ability shows.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AbilityLook {
    pub id: String,
    pub name: String,
    pub target: String,
    pub school: String,
    pub schools: Vec<String>,
    /// Feet, or "melee".
    pub range: Value,
    /// How fast what it throws flies, in feet a second, 0 for nothing thrown.
    pub speed: f64,
    pub cast_time: f64,
    pub channel: Option<ChannelLook>,
    pub animation: String,
    /// How fast its attack's or cast's clip plays.
    pub clip_speed: Option<f64>,
    pub shake: Option<f64>,
    pub visuals: Vec<Visual>,
    pub effects: Vec<EffectLook>,
    pub sounds: Vec<SoundLook>,
}

/// A stock sound as an ability sets it: when it plays and from whom, how, and on what conditions.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundLook {
    #[serde(flatten)]
    pub sound: crate::sounds::Sound,
    pub when: String,
    #[serde(default)]
    pub on: Option<String>,
    /// Seconds after its `when` that it starts.
    #[serde(default)]
    pub delay: f64,
    /// It plays over and over from its `when` till the cast or channel ends.
    #[serde(default, rename = "loop")]
    pub looped: bool,
    /// It plays only if these hold for its caster as the ability's used, on every client.
    #[serde(default, rename = "if")]
    pub if_all: Option<Vec<Value>>,
    /// Only the caster's own client plays it, if these hold.
    #[serde(default)]
    pub if_mine: Option<Vec<Value>>,
    /// Only others' clients play it, if these hold.
    #[serde(default)]
    pub if_not_mine: Option<Vec<Value>>,
}

impl SoundLook {
    /// Whether it plays only on some condition.
    pub fn conditional(&self) -> bool {
        self.if_all.is_some() || self.if_mine.is_some() || self.if_not_mine.is_some()
    }
}

impl AbilityLook {
    pub fn melee(&self) -> bool {
        self.range.as_str() == Some("melee")
    }
}

/// What of a status shows: the aura it wears, if any.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct StatusLook {
    pub id: String,
    pub name: String,
    pub description: String,
    pub aura: Option<Visual>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct ClassLook {
    id: String,
    colors: ClassColors,
    abilities: Vec<AbilityLook>,
    statuses: Vec<StatusLook>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct ClassColors {
    major: String,
}

/// How the world's abilities and statuses look, by class and id.
#[derive(Debug, Clone, Default)]
pub struct Looks {
    abilities: HashMap<(String, String), AbilityLook>,
    statuses: HashMap<(String, String), StatusLook>,
    /// Each class's own colour, by id.
    classes: HashMap<String, Color32>,
    /// The origins' abilities and statuses by id, which characters of any class play under theirs.
    origin_abilities: HashMap<String, AbilityLook>,
    origin_statuses: HashMap<String, StatusLook>,
}

impl Looks {
    /// From each class's JSON, leaving out any that doesn't read.
    pub fn of(classes: &[Value]) -> Looks {
        let mut looks = Looks::default();
        for raw in classes {
            let Ok(class) = ClassLook::deserialize(raw) else {
                continue;
            };
            if !class.colors.major.is_empty() {
                looks.classes.insert(class.id.clone(), color(&class.colors.major));
            }
            for a in class.abilities {
                looks.abilities.insert((class.id.clone(), a.id.clone()), a);
            }
            for s in class.statuses {
                looks.statuses.insert((class.id.clone(), s.id.clone()), s);
            }
        }
        looks
    }

    /// With the abilities and statuses of each origin's JSON in `origins` too, which a class
    /// plays after its own, as the server plays them.
    pub fn with_origins(mut self, origins: &[Value]) -> Looks {
        for raw in origins {
            let Ok(origin) = ClassLook::deserialize(raw) else {
                continue;
            };
            for a in origin.abilities {
                self.origin_abilities.entry(a.id.clone()).or_insert(a);
            }
            for s in origin.statuses {
                self.origin_statuses.entry(s.id.clone()).or_insert(s);
            }
        }
        self
    }

    /// How a class's ability looks: its own, or its origin's of that id.
    pub fn ability(&self, class: &str, id: &str) -> Option<&AbilityLook> {
        self.abilities
            .get(&(class.to_string(), id.to_string()))
            .or_else(|| self.origin_abilities.get(id))
    }

    /// How a class's status looks: its own, or its origin's of that id.
    pub fn status(&self, class: &str, id: &str) -> Option<&StatusLook> {
        self.statuses
            .get(&(class.to_string(), id.to_string()))
            .or_else(|| self.origin_statuses.get(id))
    }

    /// A class's own colour, if it has one.
    pub fn class_color(&self, class: &str) -> Option<Color32> {
        self.classes.get(class).copied()
    }
}

/// A colour from its `#rrggbb`, or white for one that doesn't read.
pub fn color(hex: &str) -> Color32 {
    let n = hex
        .strip_prefix('#')
        .filter(|h| h.len() == 6)
        .and_then(|h| u32::from_str_radix(h, 16).ok())
        .unwrap_or(0xffffff);
    Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}

/// What a school looks like, when an ability doesn't pick its colours: main and trim.
pub fn school_colors(school: &str) -> [Color32; 2] {
    let [main, trim] = match school {
        "holy" => ["#ffe9a0", "#ffffff"],
        "fire" => ["#ff6a20", "#ffd040"],
        "nature" => ["#58c850", "#d8f8a0"],
        "frost" => ["#70c8ff", "#ffffff"],
        "shadow" => ["#6a3aa0", "#c090f0"],
        "arcane" => ["#c060f0", "#f8c8ff"],
        _ => ["#c8c8c8", "#ffffff"],
    };
    [color(main), color(trim)]
}
