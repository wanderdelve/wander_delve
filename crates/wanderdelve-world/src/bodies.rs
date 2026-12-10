//! The height and reach of each body the game ships, at its default size, as the client's recipes
//! work them out (client/src/character/bodySizes.test.js writes the table), and a creature's reach
//! from them (the Go server's worlds/bodies.go).
//! The stock-models package keeps the same table as its `sizes` asset `bodies`; this copy is built
//! in until the server reads packages.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::Deserialize;
use serde_json::Value;

use crate::creatures::Creature;
use crate::source::Source;

#[derive(Debug, Clone, Copy, Deserialize)]
struct BodySize {
    height: f64,
    reach: f64,
}

static BODY_SIZES: LazyLock<BTreeMap<String, BodySize>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../data/stock/body-sizes.json"))
        .expect("worlds: reading bodySizes.json")
});

/// A shipped body's size, or a person's for one the game doesn't ship.
fn size_of(body: &str) -> BodySize {
    BODY_SIZES
        .get(body)
        .or_else(|| BODY_SIZES.get("humanoid"))
        .copied()
        .expect("a person's size")
}

/// How far a person's body reaches from its middle.
pub fn person_reach() -> f64 {
    size_of("humanoid").reach
}

/// How far a creature's body reaches from its middle, in feet, at its own size: its `reach` when it
/// gives one, or its body's at its look's height or scale. A body the game doesn't ship, such as
/// one of a world's own, counts as a person's. A look that picks from a range or a list counts as
/// the middle of it. No creature is a person.
pub fn body_reach(c: Option<&Creature>) -> f64 {
    let Some(c) = c else {
        return person_reach();
    };
    if c.reach > 0.0 {
        return c.reach;
    }
    let body = c.look.get("body").and_then(Value::as_str).unwrap_or("");
    let size = size_of(body.strip_prefix("core:").unwrap_or(body));
    if let Some(h) = middle_of(c.look.get("height"))
        && h > 0.0
    {
        return size.reach * h / size.height;
    }
    if let Some(s) = middle_of(c.look.get("scale"))
        && s > 0.0
    {
        return size.reach * s.clamp(0.5, 2.0);
    }
    size.reach
}

/// A number, or the middle of a list of them, from a look's field.
fn middle_of(raw: Option<&Value>) -> Option<f64> {
    match raw? {
        Value::Number(n) => n.as_f64(),
        Value::Array(many) => {
            let many: Option<Vec<f64>> = many.iter().map(Value::as_f64).collect();
            let many = many?;
            let first = *many.first()?;
            let (lo, hi) = many
                .iter()
                .fold((first, first), |(lo, hi), &v| (lo.min(v), hi.max(v)));
            Some((lo + hi) / 2.0)
        }
        _ => None,
    }
}

#[derive(Deserialize, Default)]
struct Models {
    #[serde(default)]
    bodies: BTreeMap<String, ModelBody>,
}

#[derive(Deserialize, Default)]
struct ModelBody {
    #[serde(default)]
    reach: f64,
}

/// Gives the creatures whose body is one of the world's own, in models.json, that body's reach,
/// times their scale. The game server can't shape a body to find its height, so a creature of one
/// that gives a height, not a scale, takes the body's reach as it is, and a body with no reach
/// counts as a person's. A creature's own `reach` stays.
pub(crate) fn own_reaches(source: &Source, creatures: &mut [&mut Creature]) {
    let bodies = source
        .records("bodies")
        .into_iter()
        .collect::<serde_json::Map<String, Value>>();
    let Ok(models) = serde_json::from_value::<Models>(serde_json::json!({ "bodies": bodies })) else {
        return;
    };
    for c in creatures.iter_mut() {
        if c.reach > 0.0 || !(c.look.is_object() || c.look.is_null()) {
            continue;
        }
        let Some(body) = c
            .look
            .get("body")
            .and_then(Value::as_str)
            .and_then(|b| models.bodies.get(b))
        else {
            continue;
        };
        let mut reach = body.reach;
        if reach <= 0.0 {
            reach = person_reach();
        }
        if let Some(s) = middle_of(c.look.get("scale"))
            && s > 0.0
        {
            reach *= s.clamp(0.5, 2.0);
        }
        c.reach = reach;
    }
}

/// Gives each creature its own reach from the world's models (own_reaches).
#[cfg(test)]
pub(crate) fn own_reaches_of(source: &Source, creatures: &mut [Creature]) {
    let mut all: Vec<&mut Creature> = creatures.iter_mut().collect();
    own_reaches(source, &mut all);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Files;
    use serde_json::json;

    fn looking(look: Value, reach: f64) -> Creature {
        Creature {
            look,
            reach,
            ..Creature::default()
        }
    }

    #[test]
    fn a_bodys_reach_follows_its_size() {
        let wolf = BODY_SIZES["wolf"].reach;
        for (look, reach, want) in [
            (json!({"body": "tyrant"}), 0.0, 14.5),
            (json!({"body": "wolf", "scale": 2}), 0.0, 2.0 * wolf),
            (
                json!({"body": "humanoid", "height": [5.6, 6.2]}),
                0.0,
                4.5 * 5.9 / 6.0,
            ),
            (json!({"body": "someone-elses"}), 0.0, 4.5),
            (json!({"body": "core:tyrant"}), 0.0, 14.5),
            (json!({"body": "tyrant"}), 3.0, 3.0),
        ] {
            let got = body_reach(Some(&looking(look.clone(), reach)));
            assert!(
                (got - want).abs() <= 1e-9,
                "{look} with reach {reach}: {got}, want {want}"
            );
        }
        assert_eq!(body_reach(None), 4.5, "no creature");
    }

    #[test]
    fn a_worlds_own_body_gives_its_reach() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("world.json"), "{}").unwrap();
        std::fs::write(
            dir.path().join("models.json"),
            r#"{"bodies": {"tyrant": {"skeleton": "theropod", "reach": 6}, "blob": {"skeleton": "slime"}}}"#,
        )
        .unwrap();
        let files = Source::from(Files::open(dir.path()).unwrap());
        let mut cs = vec![
            looking(json!({"body": "tyrant"}), 0.0),
            looking(json!({"body": "tyrant", "scale": 2}), 0.0),
            looking(json!({"body": "core:tyrant"}), 0.0),
            looking(json!({"body": "blob"}), 0.0),
            looking(json!({"body": "tyrant"}), 3.0),
        ];
        own_reaches_of(&files, &mut cs);
        for (name, c, want) in [
            ("its own tyrant", &cs[0], 6.0),
            ("scaled", &cs[1], 12.0),
            ("the shipped tyrant", &cs[2], 14.5),
            ("a body with no reach", &cs[3], 4.5),
            ("its own reach", &cs[4], 3.0),
        ] {
            assert_eq!(body_reach(Some(c)), want, "{name}");
        }
    }
}
