//! The height and reach of each body, at its default size, as the client's recipes work them out:
//! a package's `sizes` asset `bodies`, which stock-models holds. A creature's reach comes from them
//! (the Go server's worlds/bodies.go), worked out once as the World is read.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

use crate::creatures::Creature;
use crate::source::Source;

/// The most a creature's look scales its body, as wanderdelve-models draws it: four times its
/// size, enough for a critter boss.
pub const MAX_LOOK_SCALE: f64 = 4.0;

/// How far a person's body reaches from its middle, in feet: a person's, where no package gives
/// the size of the body `humanoid`.
pub const PERSON_REACH: f64 = 4.5;

/// How tall a person is, in feet, where no package gives the size of the body `humanoid`.
const PERSON_HEIGHT: f64 = 6.0;

#[derive(Debug, Clone, Copy, Deserialize)]
struct BodySize {
    height: f64,
    reach: f64,
}

/// The size of each body the packages a World is played among give, by the body's id.
#[derive(Debug, Default)]
pub(crate) struct BodySizes(BTreeMap<String, BodySize>);

impl BodySizes {
    /// Every `sizes` asset `bodies` of the World and the packages it's played among, by package in
    /// order of slug, the World's own last: a later package's size of a body wins. One that doesn't
    /// read is left out, with a warning.
    pub(crate) fn read(source: &Source) -> Self {
        let mut out = BTreeMap::new();
        let others = source.set.needed_by(&source.slug);
        let world = source.set.get(&source.slug);
        for m in others.into_iter().chain(world) {
            let sizes = wanderdelve_source::assets::read_one(&m.folder, "sizes", "bodies")
                .map_err(|e| e.to_string())
                .and_then(|a| match a {
                    Some(a) => serde_json::from_slice::<BTreeMap<String, BodySize>>(&a.bytes)
                        .map_err(|e| e.to_string()),
                    None => Ok(BTreeMap::new()),
                });
            match sizes {
                Ok(sizes) => out.extend(sizes),
                Err(e) => tracing::warn!("worlds: skipping {}'s body sizes: {e}", m.slug()),
            }
        }
        BodySizes(out)
    }

    /// Body `body`'s size, or a person's for one no package gives.
    fn size_of(&self, body: &str) -> BodySize {
        self.0
            .get(body)
            .or_else(|| self.0.get("humanoid"))
            .copied()
            .unwrap_or(BodySize {
                height: PERSON_HEIGHT,
                reach: PERSON_REACH,
            })
    }

    /// How far a body with look `look` reaches from its middle, in feet: its body's reach at the
    /// look's height or scale. A body no package gives counts as a person's. A look that picks
    /// from a range or a list counts as the middle of it.
    pub(crate) fn reach_of(&self, look: &Value) -> f64 {
        let body = look.get("body").and_then(Value::as_str).unwrap_or("");
        let size = self.size_of(body.strip_prefix("core:").unwrap_or(body));
        if let Some(h) = middle_of(look.get("height"))
            && h > 0.0
        {
            return size.reach * h / size.height;
        }
        if let Some(s) = middle_of(look.get("scale"))
            && s > 0.0
        {
            return size.reach * s.clamp(0.5, MAX_LOOK_SCALE);
        }
        size.reach
    }

    /// Gives each creature without a `reach` of its own its body's (reach_of).
    pub(crate) fn give_reaches(&self, creatures: &mut [&mut Creature]) {
        for c in creatures.iter_mut().filter(|c| c.reach <= 0.0) {
            c.reach = self.reach_of(&c.look);
        }
    }
}

/// How far a creature's body reaches from its middle, in feet, at its own size: its `reach`, which
/// a World's creatures have from their bodies once it's read (BodySizes), or a person's. No
/// creature is a person.
pub fn body_reach(c: Option<&Creature>) -> f64 {
    match c {
        Some(c) if c.reach > 0.0 => c.reach,
        _ => PERSON_REACH,
    }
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
            reach = PERSON_REACH;
        }
        if let Some(s) = middle_of(c.look.get("scale"))
            && s > 0.0
        {
            reach *= s.clamp(0.5, MAX_LOOK_SCALE);
        }
        c.reach = reach;
    }
}

/// Gives each creature its reach as reading the World does: from the world's own models
/// (own_reaches), then from the packages' sizes.
#[cfg(test)]
pub(crate) fn own_reaches_of(source: &Source, creatures: &mut [Creature]) {
    let mut all: Vec<&mut Creature> = creatures.iter_mut().collect();
    own_reaches(source, &mut all);
    BodySizes::read(source).give_reaches(&mut all);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testworld::TestWorld;
    use serde_json::json;

    fn looking(look: Value, reach: f64) -> Creature {
        Creature {
            look,
            reach,
            ..Creature::default()
        }
    }

    #[test]
    fn a_bodys_reach_follows_its_size_in_the_packages() {
        let (_dir, files) = TestWorld::new("{}", &[]).source();
        let sizes = BodySizes::read(&files);
        let wolf = sizes.size_of("wolf").reach;
        for (look, want) in [
            (json!({"body": "tyrant"}), 14.5),
            (json!({"body": "wolf", "scale": 2}), 2.0 * wolf),
            (json!({"body": "humanoid", "height": [5.6, 6.2]}), 4.5 * 5.9 / 6.0),
            (json!({"body": "someone-elses"}), 4.5),
            (json!({"body": "someone-elses", "height": 12}), 9.0),
            (json!({"body": "core:tyrant"}), 14.5),
        ] {
            let got = sizes.reach_of(&look);
            assert!((got - want).abs() <= 1e-9, "{look}: {got}, want {want}");
        }
    }

    #[test]
    fn with_no_package_giving_sizes_every_body_is_a_persons() {
        let sizes = BodySizes::default();
        assert_eq!(sizes.reach_of(&json!({"body": "tyrant"})), PERSON_REACH);
        assert_eq!(sizes.reach_of(&json!({"body": "tyrant", "height": 12})), 9.0);
    }

    #[test]
    fn a_creature_keeps_its_own_reach_and_no_creature_is_a_person() {
        let sizes = BodySizes(BTreeMap::from([(
            "tyrant".to_string(),
            BodySize {
                height: 12.0,
                reach: 14.5,
            },
        )]));
        let mut cs = [
            looking(json!({"body": "tyrant"}), 0.0),
            looking(json!({"body": "tyrant"}), 3.0),
            looking(json!({"body": "tyrant", "scale": 3.5}), 0.0),
            looking(json!({"body": "tyrant", "scale": 9}), 0.0),
        ];
        let [a, b, c, d] = &mut cs;
        sizes.give_reaches(&mut [a, b, c, d]);
        assert_eq!(body_reach(Some(&cs[0])), 14.5, "its body's");
        assert_eq!(body_reach(Some(&cs[1])), 3.0, "its own");
        assert_eq!(body_reach(Some(&cs[2])), 14.5 * 3.5, "a boss scaled past twice");
        assert_eq!(body_reach(Some(&cs[3])), 14.5 * 4.0, "scaled past the most");
        assert_eq!(body_reach(None), PERSON_REACH, "no creature");
    }

    #[test]
    fn a_worlds_own_sizes_win() {
        let mut world = wanderdelve_source::testing::bare();
        let asset = wanderdelve_source::assets::Asset {
            meta: serde_json::Map::from_iter([("name".to_string(), json!("Body sizes"))]),
            file: "bodies.sizes.json".into(),
            bytes: br#"{"tyrant": {"height": 10, "reach": 5}}"#.to_vec(),
            written: None,
        };
        world.assets.insert("sizes", "bodies", asset).unwrap();
        let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut world);
        let files = Source::package(set, "bare").unwrap();
        let sizes = BodySizes::read(&files);
        assert_eq!(sizes.reach_of(&json!({"body": "tyrant"})), 5.0);
        assert!(
            sizes.reach_of(&json!({"body": "wolf"})) != PERSON_REACH,
            "stock-models' wolf"
        );
    }

    #[test]
    fn a_worlds_own_body_gives_its_reach() {
        let (_dir, files) = TestWorld::new("{}", &[])
            .record("bodies", "tyrant", r#"{"skeleton": "theropod", "reach": 6}"#)
            .record("bodies", "blob", r#"{"skeleton": "slime"}"#)
            .source();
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
