//! A template's objects, structures and slabs as they're arranged: placed, moved, turned and taken
//! out, and its structures put on their latest versions. Its drafts are JSON, as its form has them.

use crate::catalog::Catalog;
use crate::catalog_definitions::text;
use crate::plan_walls::number;
use serde_json::{Value, json};

/// One part of a template, by where it is in its list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Object(usize),
    Structure(usize),
    Slab(usize),
}

/// A structure in a template that's an older version of another: where it is in the list, which
/// version it is, and what the latest is called.
#[derive(Clone, Debug, PartialEq)]
pub struct Older {
    pub index: usize,
    pub revision: u64,
    pub name: String,
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or_default()
}

/// `v` to a hundredth of a foot or a degree.
fn fine(v: f64) -> Value {
    number((v * 100.).round() / 100. + 0.)
}

impl Part {
    fn key(self) -> (&'static str, usize) {
        match self {
            Part::Object(k) => ("objects", k),
            Part::Structure(k) => ("structures", k),
            Part::Slab(k) => ("slabs", k),
        }
    }

    pub fn of(self, t: &Value) -> Option<&Value> {
        let (key, k) = self.key();
        t[key].get(k)
    }

    pub fn of_mut(self, t: &mut Value) -> Option<&mut Value> {
        let (key, k) = self.key();
        t.get_mut(key)?.get_mut(k)
    }

    /// Where it stands from the template's anchor, feet. An object with no height of its own is on
    /// the ground.
    pub fn place(self, t: &Value) -> Option<[f64; 3]> {
        let v = self.of(t)?;
        Some(match self {
            Part::Object(_) => [num(&v["at"][0]), num(&v["y"]), num(&v["at"][1])],
            _ => [0, 1, 2].map(|k| num(&v["at"][k])),
        })
    }

    /// Moves it `by` feet. An object with no height of its own gets one only once it's raised or
    /// lowered.
    pub fn shift(self, t: &mut Value, by: [f64; 3]) {
        let Some(at) = self.place(t).map(|at| [0, 1, 2].map(|k| at[k] + by[k])) else {
            return;
        };
        let Some(v) = self.of_mut(t) else { return };
        if let Part::Object(_) = self {
            v["at"] = json!([fine(at[0]), fine(at[2])]);
            if by[1] != 0. {
                v["y"] = fine(at[1]);
            }
        } else {
            v["at"] = json!(at.map(fine));
        }
    }

    /// Its turn, degrees, the way an object's goes. A structure's is kept the other way round.
    pub fn turned(self, t: &Value) -> f64 {
        let Some(v) = self.of(t) else { return 0. };
        let deg = match self {
            Part::Object(_) => num(&v["yaw"]).to_degrees(),
            Part::Structure(_) => -num(&v["turn"]),
            Part::Slab(_) => num(&v["turn"][0]),
        };
        ((deg * 100.).round() / 100.).rem_euclid(360.)
    }

    /// Turns it to `deg` degrees, about where it stands.
    pub fn turn_to(self, t: &mut Value, deg: f64) {
        let deg = deg.rem_euclid(360.);
        let Some(v) = self.of_mut(t) else { return };
        match self {
            Part::Object(_) => v["yaw"] = yaw_of(deg),
            Part::Structure(_) => v["turn"] = fine((-deg).rem_euclid(360.)),
            Part::Slab(_) => v["turn"][0] = fine(deg),
        }
    }

    /// Takes it out of the template.
    pub fn take_out(self, t: &mut Value) {
        let (key, k) = self.key();
        if let Some(all) = t[key].as_array_mut().filter(|all| k < all.len()) {
            all.remove(k);
        }
    }
}

/// A turn in degrees as an object keeps it, radians.
pub fn yaw_of(deg: f64) -> Value {
    number((deg.rem_euclid(360.).to_radians() * 1e4).round() / 1e4)
}

/// Puts `part` in template `t`'s list `key`, after the rest. Gives where it is.
pub fn put(t: &mut Value, key: &str, part: Value) -> usize {
    if !t[key].is_array() {
        t[key] = json!([]);
    }
    let all = t[key].as_array_mut().expect("it's a list now");
    all.push(part);
    all.len() - 1
}

/// Where a copy of an older version standing at `at`, turned `turn` degrees, stands once it's on the
/// latest, whose anchor is `shift` from where the older one's was: the building stays where it is.
pub(crate) fn upgraded_place(at: [f64; 3], turn: f64, shift: [f64; 3]) -> [f64; 3] {
    let [bx, by, bz] = shift;
    let (s, c) = turn.to_radians().sin_cos();
    [at[0] + bx * c - bz * s, at[1] + by, at[2] + bx * s + bz * c].map(|v| (v * 1e6).round() / 1e6 + 0.)
}

impl Catalog {
    /// What structure `name` is an older version of, as a template names it, with the older one.
    fn latest_of(&mut self, name: &str) -> Option<(String, crate::catalog_definitions::Fields)> {
        let older = self.named("structures", name)?;
        let latest = text(&older, "revisionOf");
        if latest.is_empty() {
            return None;
        }
        let latest = match name.split_once(':') {
            Some((package, _)) if !latest.contains(':') => format!("{package}:{latest}"),
            _ => latest.to_owned(),
        };
        Some((latest, older))
    }

    /// The structures in template `t` that are older versions, kept as they were when theirs
    /// changed.
    pub fn older_in(&mut self, t: &Value) -> Vec<Older> {
        let all = t["structures"].as_array().into_iter().flatten().enumerate();
        all.filter_map(|(index, p)| {
            let (latest, older) = self.latest_of(p["structure"].as_str()?)?;
            let now = self.named("structures", &latest)?;
            let name = text(&now, "name");
            Some(Older {
                index,
                revision: older.get("revision").and_then(Value::as_u64).unwrap_or(0),
                name: if name.is_empty() { latest } else { name.to_owned() },
            })
        })
        .collect()
    }

    /// Puts the structures `which` of template `t` on their latest versions, each standing where it
    /// did.
    pub fn upgrade_in(&mut self, t: &mut Value, which: &[usize]) {
        for &k in which {
            let part = Part::Structure(k);
            let (Some(at), Some(p)) = (part.place(t), part.of(t)) else {
                continue;
            };
            let Some((latest, older)) = p["structure"].as_str().and_then(|s| self.latest_of(s)) else {
                continue;
            };
            let shift = older.get("shift").cloned().unwrap_or_default();
            let shift: [f64; 3] = serde_json::from_value(shift).unwrap_or_default();
            let at = upgraded_place(at, num(&p["turn"]), shift);
            if let Some(p) = part.of_mut(t) {
                p["structure"] = json!(latest);
                p["at"] = json!(at.map(number));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog_definitions::Definition;

    fn yard() -> Value {
        json!({"name": "Yard",
            "objects": [{"type": "well", "at": [4, 6], "yaw": 0, "scale": 1}],
            "structures": [{"structure": "barn0001", "at": [10, 0, -4], "turn": 90}],
            "slabs": [{"at": [0, 1, 0], "turn": [0, 10, 0]}]})
    }

    #[test]
    fn a_part_moves_and_an_object_keeps_to_the_ground_until_its_raised() {
        let mut t = yard();
        Part::Object(0).shift(&mut t, [1.5, 0., -2.]);
        assert_eq!(t["objects"][0]["at"], json!([5.5, 4]));
        assert!(t["objects"][0].get("y").is_none());
        Part::Object(0).shift(&mut t, [0., 2.25, 0.]);
        assert_eq!(Part::Object(0).place(&t), Some([5.5, 2.25, 4.]));
        Part::Structure(0).shift(&mut t, [1., 0.5, 1.]);
        assert_eq!(t["structures"][0]["at"], json!([11, 0.5, -3]));
        Part::Slab(0).shift(&mut t, [0.25, 0., 0.]);
        assert_eq!(t["slabs"][0]["at"], json!([0.25, 1, 0]));
        assert_eq!(Part::Slab(3).place(&t), None);
        Part::Slab(3).shift(&mut t, [1., 1., 1.]);
    }

    #[test]
    fn parts_turned_the_same_way_go_the_same_way_round() {
        let mut t = yard();
        assert_eq!(Part::Structure(0).turned(&t), 270.);
        for part in [Part::Object(0), Part::Structure(0), Part::Slab(0)] {
            part.turn_to(&mut t, 382.5);
            assert_eq!(part.turned(&t), 22.5, "{part:?}");
        }
        assert_eq!(t["structures"][0]["turn"], json!(337.5));
        assert_eq!(t["slabs"][0]["turn"], json!([22.5, 10, 0]), "its tilt stays");
    }

    #[test]
    fn parts_go_in_and_come_out() {
        let mut t = json!({"name": "Yard"});
        assert_eq!(put(&mut t, "objects", json!({"type": "a"})), 0);
        assert_eq!(put(&mut t, "objects", json!({"type": "b"})), 1);
        Part::Object(0).take_out(&mut t);
        Part::Object(7).take_out(&mut t);
        Part::Slab(0).take_out(&mut t);
        assert_eq!(t["objects"], json!([{"type": "b"}]));
    }

    #[test]
    fn a_template_keeps_the_version_it_had_until_its_put_on_the_latest_where_it_stands() {
        let dir = tempfile::tempdir().unwrap();
        wanderdelve_source::Package::new(wanderdelve_source::Manifest::new("yard", "Yard"))
            .write(dir.path())
            .unwrap();
        let mut c = Catalog::open(dir.path()).unwrap();
        c.read_among(&[]).unwrap();
        let barn = c
            .add_definition(Definition::Structure, "Barn", &Default::default())
            .unwrap();
        let id = text(&barn, "id").to_owned();
        let parts = json!({"slabs": [], "structures": [
            {"structure": id, "at": [10, 0, 0], "turn": 90}, {"structure": id, "at": [60, 0, 0]}]});
        let made = c
            .add_definition(Definition::Template, "Yard", parts.as_object().unwrap())
            .unwrap();
        let yard = text(&made, "id").to_owned();
        let read = |c: &Catalog| Value::Object(c.definition(Definition::Template, &yard).unwrap());
        assert!(c.older_in(&read(&c)).is_empty());

        let mut floors = barn["floors"].clone();
        floors[0]["height"] = json!(14);
        let taller = json!({"floors": floors});
        c.change_definition(Definition::Structure, &id, taller.as_object().unwrap())
            .unwrap();
        c.anchor_moved(&id, [-4., 0., 0.]).unwrap();
        let mut t = read(&c);
        assert_ne!(t["structures"][0]["structure"], json!(id), "it's as it was");
        let older = c.older_in(&t);
        assert_eq!(
            (older.len(), older[0].revision, older[0].name.as_str()),
            (2, 1, "Barn")
        );

        c.upgrade_in(&mut t, &[0, 9]);
        let [first, second] = [0, 1].map(|k| t["structures"][k].clone());
        assert_eq!(first["structure"], json!(id));
        assert_eq!(
            first["at"],
            json!([10, 0, 4]),
            "its anchor's moved, so the barn hasn't"
        );
        assert_ne!(second["structure"], json!(id));
        assert_eq!(c.older_in(&t).len(), 1);
    }
}
