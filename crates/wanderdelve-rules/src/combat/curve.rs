//! Level curves: multipliers by level for a class's, a specialization's and an ability's amounts.

use std::sync::LazyLock;

use serde::de::{self, Deserializer};
use serde::ser::{SerializeTuple, Serializer};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Ability, Amount, Class, go_float, go_number};

/// A multiplier by level: points of [level, multiplier] in rising level order, with straight lines
/// between them, flat before the first and past the last. None is 1 at every level.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(transparent)]
pub struct LevelCurve(pub Vec<CurvePoint>);

/// One point on a LevelCurve.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CurvePoint {
    pub level: i64,
    pub by: f64,
}

impl<'de> Deserialize<'de> for LevelCurve {
    /// Reads a curve's points, whose levels have to rise.
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<LevelCurve, D::Error> {
        let points = match Value::deserialize(d)? {
            Value::Null => Vec::new(),
            Value::Array(list) => list
                .iter()
                .map(|p| CurvePoint::deserialize(p).map_err(de::Error::custom))
                .collect::<Result<Vec<_>, D::Error>>()?,
            other => {
                return Err(de::Error::custom(format!(
                    "json: cannot unmarshal {} into Go value of type []combat.CurvePoint",
                    super::kind_of(&other)
                )));
            }
        };
        for i in 1..points.len() {
            if points[i].level <= points[i - 1].level {
                return Err(de::Error::custom(format!(
                    "a level curve's levels have to rise, but {} follows {}",
                    points[i].level,
                    points[i - 1].level
                )));
            }
        }
        Ok(LevelCurve(points))
    }
}

impl<'de> Deserialize<'de> for CurvePoint {
    /// Reads a point as [level, multiplier].
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<CurvePoint, D::Error> {
        let v = Value::deserialize(d)?;
        let pair = match &v {
            Value::Null => Vec::new(),
            Value::Array(list) => list
                .iter()
                .map(go_number)
                .collect::<Result<Vec<f64>, String>>()
                .map_err(de::Error::custom)?,
            other => {
                return Err(de::Error::custom(format!(
                    "json: cannot unmarshal {} into Go value of type []float64",
                    super::kind_of(other)
                )));
            }
        };
        if pair.len() != 2 {
            return Err(de::Error::custom(format!(
                "a level curve point is [level, multiplier], not {v}"
            )));
        }
        Ok(CurvePoint {
            level: pair[0] as i64,
            by: pair[1],
        })
    }
}

impl Serialize for CurvePoint {
    /// Writes a point as [level, multiplier].
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        struct Num(f64);
        impl Serialize for Num {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                go_float(&self.0, s)
            }
        }
        let mut t = s.serialize_tuple(2)?;
        t.serialize_element(&Num(self.level as f64))?;
        t.serialize_element(&Num(self.by))?;
        t.end()
    }
}

impl LevelCurve {
    /// The curve's multiplier at a level.
    pub fn at(&self, level: i64) -> f64 {
        let c = &self.0;
        if c.is_empty() {
            return 1.0;
        }
        if level <= c[0].level {
            return c[0].by;
        }
        for i in 1..c.len() {
            let (a, b) = (c[i - 1], c[i]);
            if level <= b.level {
                let t = (level - a.level) as f64 / (b.level - a.level) as f64;
                return a.by + t * (b.by - a.by);
            }
        }
        c[c.len() - 1].by
    }
}

/// Makes a curve from [level, multiplier] pairs.
pub(crate) fn curve(points: &[(i64, f64)]) -> LevelCurve {
    LevelCurve(
        points
            .iter()
            .map(|&(level, by)| CurvePoint { level, by })
            .collect(),
    )
}

/// The game's own level curve, under every class's: fitted so a character with no specialization
/// in the gear it wears at its level (items::worn_greens), of a plain class
/// (internal/game/testdata/plain-class.json), does the base line's damage a second (base_line),
/// with its auto-attack, at every level. Early on, in whites, it carries what gear will. It holds
/// past 60, where gear's growth keeps pace with the base line's.
pub static DEFAULT_LEVEL_CURVE: LazyLock<LevelCurve> = LazyLock::new(|| {
    curve(&[
        (1, 1.36),
        (2, 1.55),
        (5, 1.65),
        (10, 1.78),
        (20, 1.78),
        (30, 2.2),
        (45, 2.6),
        (60, 2.45),
    ])
});

impl Class {
    /// What a character of this class and specialization multiplies an ability's amounts by at a
    /// level: the game's curve times the class's, the specialization's and the ability's. With no
    /// ability, it's the rest alone.
    pub fn level_scale(&self, spec: &str, a: Option<&Ability>, level: i64) -> f64 {
        self.level_scale_on(&DEFAULT_LEVEL_CURVE, spec, a, level)
    }

    /// level_scale with another curve as the game's own.
    pub fn level_scale_on(&self, game: &LevelCurve, spec: &str, a: Option<&Ability>, level: i64) -> f64 {
        self.scale_for(game, spec, a, level, false)
    }

    /// level_scale_on for a heal or absorb when `heals`, by the class's and specialization's heal
    /// curves where they have them.
    pub fn scale_for(
        &self,
        game: &LevelCurve,
        spec: &str,
        a: Option<&Ability>,
        level: i64,
        heals: bool,
    ) -> f64 {
        let pick = |own: &LevelCurve, heal: &Option<LevelCurve>| match heal {
            Some(h) if heals => h.at(level),
            _ => own.at(level),
        };
        let mut by = game.at(level) * pick(&self.level_curve, &self.heal_curve);
        for s in &self.specializations {
            if s.id == spec {
                by *= pick(&s.level_curve, &s.heal_curve);
            }
        }
        if let Some(a) = a {
            by *= a.level_curve.at(level);
        }
        by
    }
}

/// Whether an effect, of `kind` and doing `does` when it's periodic, heals or shields, and so
/// grows by the heal curves: a heal, a periodic heal, an absorb, and what a status is given, which
/// is an absorb's size.
pub fn heals(kind: &str, does: &str) -> bool {
    matches!(kind, "heal" | "absorb" | "status") || (kind == "periodic" && does == "heal")
}

impl Amount {
    /// An amount grown by a level scale. A share of maximum health stays as it is, since health
    /// grows with level already.
    pub fn levelled(&self, by: f64) -> Amount {
        if by == 1.0 {
            return self.clone();
        }
        let mut a = self.clone();
        let health = a.max_health;
        let (least, most, per) = (a.minimum.take(), a.maximum.take(), a.per_spent.take());
        a.scale(by);
        a.max_health = health;
        a.minimum = least.map(|p| Box::new(p.levelled(by)));
        a.maximum = most.map(|p| Box::new(p.levelled(by)));
        a.per_spent = per.map(|p| Box::new(p.levelled(by)));
        a
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::curve;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-9
    }

    #[test]
    fn a_level_curve_is_straight_between_points_and_flat_outside() {
        let c: LevelCurve = serde_json::from_str("[[10, 1], [20, 2], [40, 2.5]]").unwrap();
        for (level, want) in [
            (1, 1.0),
            (10, 1.0),
            (15, 1.5),
            (20, 2.0),
            (30, 2.25),
            (40, 2.5),
            (80, 2.5),
        ] {
            assert!(close(c.at(level), want), "at {level}: got {}", c.at(level));
        }
    }

    #[test]
    fn no_level_curve_is_one() {
        let c = LevelCurve::default();
        assert!(c.at(1) == 1.0 && c.at(60) == 1.0);
    }

    #[test]
    fn a_level_curve_writes_its_points_as_pairs() {
        let b = serde_json::to_string(&curve(&[(1, 0.5), (60, 1.0)])).unwrap();
        assert_eq!(b, "[[1,0.5],[60,1]]");
    }

    #[test]
    fn a_level_curve_point_is_a_pair() {
        assert!(
            serde_json::from_str::<LevelCurve>("[[10, 1, 2]]").is_err(),
            "read a point of three"
        );
        assert!(
            serde_json::from_str::<LevelCurve>(r#"[{"level": 10}]"#).is_err(),
            "read a point that isn't a pair"
        );
        assert!(
            serde_json::from_str::<LevelCurve>(r#"{"level": 10}"#).is_err(),
            "read a curve that isn't a list"
        );
    }

    #[test]
    fn a_level_curves_levels_rise() {
        assert!(
            serde_json::from_str::<LevelCurve>("[[20, 1], [10, 2]]").is_err(),
            "read falling levels"
        );
        assert!(
            serde_json::from_str::<LevelCurve>("[[20, 1], [20, 2]]").is_err(),
            "read a level twice"
        );
    }

    #[test]
    fn classes_specializations_and_abilities_read_level_curves() {
        let raw = r#"{"levelCurve": [[1, 0.5], [60, 1]], "specializations": [{"id": "s", "levelCurve": [[1, 2]]}], "abilities": [{"id": "a", "levelCurve": [[30, 3]]}]}"#;
        let c: Class = serde_json::from_str(raw).unwrap();
        assert!(
            c.level_curve.at(60) == 1.0
                && c.specializations[0].level_curve.at(1) == 2.0
                && c.abilities[0].level_curve.at(30) == 3.0,
            "got {:?}, {:?}, {:?}",
            c.level_curve,
            c.specializations[0].level_curve,
            c.abilities[0].level_curve
        );
    }

    /// Go swaps DefaultLevelCurve for the test; here the game's curve is handed in.
    #[test]
    fn a_level_scale_multiplies_the_games_classs_specs_and_abilitys_curves() {
        let game = curve(&[(1, 0.5), (60, 1.0)]);
        let a = Ability {
            id: "a".into(),
            level_curve: curve(&[(1, 3.0)]),
            ..Ability::default()
        };
        let c = Class {
            level_curve: curve(&[(1, 2.0)]),
            specializations: vec![
                Specialization {
                    id: "s".into(),
                    level_curve: curve(&[(1, 1.5)]),
                    ..Specialization::default()
                },
                Specialization {
                    id: "t".into(),
                    ..Specialization::default()
                },
            ],
            ..Class::default()
        };
        for (spec, a, want) in [
            ("s", Some(&a), 9.0),
            ("s", None, 3.0),
            ("t", Some(&a), 6.0),
            ("", None, 2.0),
        ] {
            let got = c.level_scale_on(&game, spec, a, 60);
            assert!(close(got, want), "{spec:?} with {}: got {got}", a.is_some());
        }
        assert_eq!(c.level_scale_on(&game, "", None, 1), 1.0, "at 1");
    }

    #[test]
    fn heals_grow_by_the_heal_curves_where_there_are_any() {
        let game = curve(&[(1, 2.0)]);
        let spec = |id: &str, heal: Option<f64>| Specialization {
            id: id.into(),
            level_curve: curve(&[(1, 3.0)]),
            heal_curve: heal.map(|h| curve(&[(1, h)])),
            ..Specialization::default()
        };
        let c = Class {
            level_curve: curve(&[(1, 5.0)]),
            heal_curve: Some(curve(&[(1, 7.0)])),
            specializations: vec![spec("own", Some(11.0)), spec("plain", None)],
            ..Class::default()
        };
        for (spec, heals, want) in [
            ("own", false, 30.0),
            ("own", true, 154.0),
            ("plain", true, 42.0),
            ("", true, 14.0),
        ] {
            assert_eq!(
                c.scale_for(&game, spec, None, 1, heals),
                want,
                "{spec:?} heals {heals}"
            );
        }
        let plain = Class {
            level_curve: curve(&[(1, 5.0)]),
            ..Class::default()
        };
        assert_eq!(
            plain.scale_for(&game, "", None, 1, true),
            10.0,
            "with no heal curves"
        );
        let read: Class = serde_json::from_str(
            r#"{"healCurve": [[1, 4]], "specializations": [{"id": "s", "healCurve": [[1, 6]]}]}"#,
        )
        .unwrap();
        assert_eq!(read.scale_for(&game, "s", None, 1, true), 48.0, "read from JSON");
        for (kind, does, want) in [
            ("heal", "", true),
            ("absorb", "", true),
            ("status", "", true),
            ("periodic", "heal", true),
            ("periodic", "damage", false),
            ("damage", "", false),
        ] {
            assert_eq!(heals(kind, does), want, "{kind} {does}");
        }
    }

    #[test]
    fn a_levelled_amount_grows_all_but_its_share_of_health() {
        let least = Amount {
            min: 1.0,
            max_health: 0.1,
            ..Amount::default()
        };
        let a = Amount {
            min: 2.0,
            max: 4.0,
            attack_power: 0.5,
            weapon: 1.0,
            max_health: 0.2,
            minimum: Some(Box::new(least)),
            per_spent: Some(Box::new(Amount {
                spell_power: 0.1,
                ..Amount::default()
            })),
            ..Amount::default()
        };
        let got = a.levelled(2.0);
        assert!(
            got.min == 4.0
                && got.max == 8.0
                && got.attack_power == 1.0
                && got.weapon == 2.0
                && got.max_health == 0.2,
            "got {got:?}"
        );
        let (min, per) = (got.minimum.as_ref().unwrap(), got.per_spent.as_ref().unwrap());
        assert!(
            min.min == 2.0 && min.max_health == 0.1 && per.spell_power == 0.2 && got.maximum.is_none(),
            "got {got:?}"
        );
        assert!(
            a.minimum.as_ref().unwrap().min == 1.0 && a.per_spent.as_ref().unwrap().spell_power == 0.1,
            "changed the amount it grew"
        );
        assert_eq!(a.levelled(1.0).min, 2.0);
    }
}
