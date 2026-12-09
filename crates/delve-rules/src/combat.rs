//! What the game server knows of classes and abilities: reading them from a world's files, working
//! out a character's stats, and rolling what an effect does. It knows nothing of connections or
//! layers. A port of the Go server's `internal/combat`.

mod baseline;
mod build;
mod builtins;
mod class;
mod conditions;
mod controls;
mod curve;
mod items;
mod mobs;
mod modify;
mod pseudorandom;
mod refs;
mod sheet;
mod stats;
mod table;
mod xp;

pub use baseline::*;
pub use build::*;
pub use builtins::*;
pub use class::*;
pub use conditions::*;
pub use controls::*;
pub use curve::*;
pub use items::*;
pub use mobs::*;
pub use pseudorandom::*;
pub use refs::*;
pub use sheet::*;
pub use stats::*;
pub use table::*;
pub use xp::*;

use serde::{Serialize, Serializer};
use serde_json::Value;

/// A float written as Go's encoding/json writes it in the usual range: a whole one with no ".0".
pub(crate) fn go_float<S: Serializer>(n: &f64, s: S) -> std::result::Result<S::Ok, S::Error> {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        s.serialize_i64(*n as i64)
    } else {
        s.serialize_f64(*n)
    }
}

/// A list written as Go writes a slice it never filled: null when it's empty.
pub(crate) fn nil_vec<S: Serializer, T: Serialize>(list: &[T], s: S) -> std::result::Result<S::Ok, S::Error> {
    if list.is_empty() {
        s.serialize_none()
    } else {
        list.serialize(s)
    }
}

/// A JSON number as Go reads one into a float64: null leaves it 0, and anything else is an error.
pub(crate) fn go_number(v: &Value) -> std::result::Result<f64, String> {
    match v {
        Value::Null => Ok(0.0),
        Value::Number(n) => n.as_f64().ok_or_else(|| format!("bad number {n}")),
        other => Err(format!(
            "json: cannot unmarshal {} into Go value of type float64",
            kind_of(other)
        )),
    }
}

/// What Go calls a JSON value's kind in its errors.
pub(crate) fn kind_of(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

/// Reads a JSON value into the type, as a status effect's parts are read from the whole of it.
pub(crate) fn from_value<T: serde::de::DeserializeOwned>(v: &Value) -> std::result::Result<T, String> {
    T::deserialize(v).map_err(|e| e.to_string())
}

#[cfg(test)]
pub(crate) mod testutil {
    use std::sync::Arc;

    use super::*;

    pub fn testdata(name: &str) -> String {
        let path = format!("{}/testdata/combat/{name}", env!("CARGO_MANIFEST_DIR"));
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
    }

    pub fn stat_effect(text: &str) -> Arc<StatusEffect> {
        Arc::new(serde_json::from_str(text).unwrap_or_else(|e| panic!("{text}: {e}")))
    }

    pub fn ability(text: &str) -> Ability {
        serde_json::from_str(text).unwrap_or_else(|e| panic!("{text}: {e}"))
    }

    pub fn mods_from(texts: &[&str]) -> Vec<Mod> {
        texts
            .iter()
            .map(|t| Mod {
                effect: stat_effect(t),
                stacks: 1,
                ..Mod::default()
            })
            .collect()
    }

    pub fn mod_of(text: &str, stacks: i64) -> Mod {
        Mod {
            effect: stat_effect(text),
            stacks,
            ..Mod::default()
        }
    }

    pub fn strs(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    /// A roll that always comes up n.
    pub fn always(n: f64) -> impl FnMut() -> f64 {
        move || n
    }
}
