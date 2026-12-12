//! Placing objects by hand and changing them, as the old browser editor's build tools did
//! (`client/src/model/placedOps.js`): placing one, moving and turning some together, changing
//! their size, lift, blocking, light and settings, and taking them away, each a change in the
//! stroke. A thing picked is named by the placement itself, as it stands: an object no longer
//! standing just so is refused, so a stale pick never changes the wrong one.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use serde_json::{Map, Value};
use wanderdelve_source::placements::{Blocking, Placement, TURN_STEP};

use crate::Editing;
use crate::growing::chunk_tiles;

/// How far over or under the ground a placement on it can stand, ft.
const LIFT: (f64, f64) = (-8.0, 7.75);
/// The settings a placement may have, beside its light: its readable text, loot and secret.
const SETTINGS: [&str; 7] = ["label", "text", "look", "inLibrary", "set", "loot", "secret"];

/// A change to things picked; what it leaves out stays as it is.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Change {
    /// A factor of its kind's size, a quarter to 5.
    pub scale: Option<f64>,
    /// On the ground, how far over it, ft.
    pub lift: Option<f64>,
    /// Its own blocking, or `as-kind` for its kind's.
    pub blocking: Option<OwnOr<Blocking>>,
    /// Whether its light shines only at night, or `as-kind` for as its kind says.
    pub night: Option<OwnOr<bool>>,
    /// Kept at its height, `[x, y, z]`, rather than standing on the ground as it changes.
    pub keep_height: Option<bool>,
    /// Its settings to set, each null to take away: `label`, `text`, `look`, `inLibrary`, `set`,
    /// `loot` and `secret`.
    pub settings: Option<Map<String, Value>>,
}

/// A value of its own, or its kind's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnOr<T> {
    Own(T),
    AsKind,
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for OwnOr<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = Value::deserialize(d)?;
        if v == "as-kind" {
            return Ok(OwnOr::AsKind);
        }
        T::deserialize(v)
            .map(OwnOr::Own)
            .map_err(serde::de::Error::custom)
    }
}

/// `v` in quarter feet.
fn quarter(v: f64) -> f64 {
    (v * 4.0).round() / 4.0
}

/// `deg` in 64ths of a turn, 0 to 360.
fn turn_of(deg: f64) -> f64 {
    ((deg / TURN_STEP).round() as i64).rem_euclid(64) as f64 * TURN_STEP
}

/// What's wrong with settings `s`, if anything, as far as they can be told apart from what they
/// name.
fn settings_problem(s: &Map<String, Value>) -> Option<String> {
    for (key, v) in s {
        let fine = match key.as_str() {
            "label" | "text" | "look" | "set" => v.is_string(),
            "inLibrary" => v.is_boolean(),
            "secret" => v.is_boolean() || v == "uncounted",
            "light" => v.get("night").is_some_and(Value::is_boolean),
            "loot" => v.as_object().is_some_and(|loot| {
                loot.get("table").is_none_or(|t| t.is_string() || t.is_object())
                    && loot
                        .get("level")
                        .is_none_or(|l| l.as_u64().is_some_and(|l| l >= 1))
                    && loot.get("items").is_none_or(Value::is_array)
                    && loot
                        .get("refill")
                        .is_none_or(|r| r == "never" || r.as_f64().is_some_and(|r| r > 0.0))
            }),
            _ => true,
        };
        if !fine {
            return Some(format!("its {key} {v} isn't one"));
        }
    }
    None
}

impl Editing {
    /// The objects standing within `radius` ft of (x, z), measured to their middles, nearest first.
    pub fn objects_near(&self, at: [f64; 2], radius: f64) -> Vec<Placement> {
        let chunk = |v: f64| (v / wanderdelve_source::placements::CHUNK_FT).floor() as i32;
        let mut near: Vec<(f64, Placement)> = self.terrain.read_placed(|placed| {
            let mut out = Vec::new();
            for cz in chunk(at[1] - radius)..=chunk(at[1] + radius) {
                for cx in chunk(at[0] - radius)..=chunk(at[0] + radius) {
                    for p in placed.chunk(cx, cz) {
                        let d = (p.x() - at[0]).hypot(p.z() - at[1]);
                        if d <= radius {
                            out.push((d, p.clone()));
                        }
                    }
                }
            }
            out
        });
        near.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.order(&b.1)));
        near.into_iter().map(|(_, p)| p).collect()
    }

    /// Places `p` by hand, its place in quarter feet, its turn in 64ths of a turn: on the ground,
    /// which it must be over, unless it has a height of its own. Gives it as placed.
    pub fn place_object(&mut self, mut p: Placement) -> Result<Placement, String> {
        p.by_hand = true;
        p.at = p.at.iter().map(|&v| quarter(v)).collect();
        p.turn = turn_of(p.turn);
        p.lift = quarter(p.lift);
        if p.y().is_none() && self.terrain.height_at(p.x(), p.z()).is_none() {
            return Err("there's no ground there to stand it on".into());
        }
        p.check()?;
        if let Some(s) = &p.settings
            && let Some(problem) = settings_problem(s)
        {
            return Err(problem);
        }
        let at = p.chunk();
        let mut now = self
            .terrain
            .read_placed(|placed| placed.chunk(at.0, at.1).to_vec());
        now.push(p.clone());
        self.put(BTreeMap::from([(at, now)]));
        Ok(p)
    }

    /// Moves the objects `picked` by [dx, dz] and `dy` ft up, those on the ground by their lift,
    /// and turns them `turn` degrees about [x, z] `about`, or their middle. Gives them as they
    /// stand after.
    pub fn move_objects(
        &mut self,
        picked: &[Placement],
        by: [f64; 2],
        dy: f64,
        turn: f64,
        about: Option<[f64; 2]>,
    ) -> Result<Vec<Placement>, String> {
        let n = picked.len().max(1) as f64;
        let about = about.unwrap_or_else(|| {
            let sum = picked
                .iter()
                .fold([0.0, 0.0], |s, p| [s[0] + p.x(), s[1] + p.z()]);
            [sum[0] / n, sum[1] / n]
        });
        let t = turn_of(turn);
        let (c, s) = (t.to_radians().cos(), t.to_radians().sin());
        self.alter(picked, |p| {
            // Turned as a placement's own turn turns its shape, so the group keeps its shape.
            let (dx, dz) = (p.x() - about[0], p.z() - about[1]);
            let (x, z) = (
                about[0] + dx * c + dz * s + by[0],
                about[1] - dx * s + dz * c + by[1],
            );
            p.at = match p.y() {
                Some(y) => vec![quarter(x), quarter(y + dy), quarter(z)],
                None => {
                    p.lift = quarter(p.lift + dy).clamp(LIFT.0, LIFT.1);
                    vec![quarter(x), quarter(z)]
                }
            };
            p.turn = turn_of(p.turn + t);
            Ok(())
        })
    }

    /// Makes `change` to the objects `picked`. Gives them as they stand after.
    pub fn change_objects(
        &mut self,
        picked: &[Placement],
        change: &Change,
    ) -> Result<Vec<Placement>, String> {
        let terrain = self.terrain.clone();
        let mut taken: BTreeSet<String> = self
            .terrain
            .read_placed(|placed| placed.all().filter_map(|p| p.id.clone()).collect());
        self.alter(picked, |p| {
            if let Some(scale) = change.scale {
                p.scale = (scale * 100.0).round() / 100.0;
            }
            if let Some(lift) = change.lift {
                p.lift = quarter(lift);
            }
            if let Some(blocking) = change.blocking {
                p.blocking = match blocking {
                    OwnOr::Own(b) => Some(b),
                    OwnOr::AsKind => None,
                };
            }
            match change.keep_height {
                Some(true) if p.y().is_none() => {
                    let ground = terrain
                        .height_at(p.x(), p.z())
                        .ok_or("there's no ground under it")?;
                    p.at = vec![p.x(), quarter(ground + p.lift), p.z()];
                    p.lift = 0.0;
                }
                Some(false) if let Some(y) = p.y() => {
                    let ground = terrain
                        .height_at(p.x(), p.z())
                        .ok_or("there's no ground under it")?;
                    p.lift = quarter(y - ground).clamp(LIFT.0, LIFT.1);
                    p.at = vec![p.x(), p.z()];
                }
                _ => {}
            }
            let mut settings = p.settings.clone().unwrap_or_default();
            if let Some(night) = change.night {
                match night {
                    OwnOr::Own(on) => {
                        settings.insert("light".into(), serde_json::json!({ "night": on }));
                    }
                    OwnOr::AsKind => {
                        settings.remove("light");
                    }
                }
            }
            for (key, v) in change.settings.iter().flatten() {
                if !SETTINGS.contains(&key.as_str()) {
                    return Err(format!(
                        "{key} isn't a setting: it's one of {}",
                        SETTINGS.join(", ")
                    ));
                }
                if v.is_null() {
                    settings.remove(key);
                } else {
                    settings.insert(key.clone(), v.clone());
                }
            }
            if let Some(problem) = settings_problem(&settings) {
                return Err(problem);
            }
            if settings.is_empty() {
                p.settings = None;
                p.id = None;
            } else {
                if p.id.is_none() {
                    p.id = Some(new_id(p, &mut taken));
                }
                p.settings = Some(settings);
            }
            Ok(())
        })
    }

    /// Takes away the objects `picked`. Gives how many.
    pub fn remove_objects(&mut self, picked: &[Placement]) -> Result<usize, String> {
        let chunks = self.found(picked)?;
        let mut changes = BTreeMap::new();
        for (at, (mut now, gone)) in chunks {
            let mut gone: Vec<usize> = gone.into_iter().map(|(i, _)| i).collect();
            gone.sort_unstable();
            for i in gone.into_iter().rev() {
                now.remove(i);
            }
            changes.insert(at, now);
        }
        self.put(changes);
        Ok(picked.len())
    }

    /// Each chunk holding something picked: what's in it, and where in it each picked thing is,
    /// with the place it has in `picked`.
    #[allow(clippy::type_complexity)]
    fn found(
        &self,
        picked: &[Placement],
    ) -> Result<BTreeMap<(i32, i32), (Vec<Placement>, Vec<(usize, usize)>)>, String> {
        let mut out: BTreeMap<(i32, i32), (Vec<Placement>, Vec<(usize, usize)>)> = BTreeMap::new();
        for (n, p) in picked.iter().enumerate() {
            let at = p.chunk();
            let entry = out.entry(at).or_insert_with(|| {
                (
                    self.terrain
                        .read_placed(|placed| placed.chunk(at.0, at.1).to_vec()),
                    Vec::new(),
                )
            });
            let (now, found) = entry;
            let i = (0..now.len())
                .find(|&i| now[i] == *p && !found.iter().any(|f| f.0 == i))
                .ok_or_else(|| format!("{} at {:?} isn't there any more", p.kind, p.at))?;
            found.push((i, n));
        }
        Ok(out)
    }

    /// Changes each of the objects `picked` by `f`, moving it to another chunk where it's moved
    /// there. Gives them as they stand after, in the order picked.
    fn alter(
        &mut self,
        picked: &[Placement],
        mut f: impl FnMut(&mut Placement) -> Result<(), String>,
    ) -> Result<Vec<Placement>, String> {
        let chunks = self.found(picked)?;
        let mut after: Vec<Option<Placement>> = vec![None; picked.len()];
        let mut changes: BTreeMap<(i32, i32), Vec<Placement>> = BTreeMap::new();
        let mut moved = Vec::new();
        for (at, (now, found)) in chunks {
            let mut kept = now.clone();
            let mut gone = Vec::new();
            for (i, n) in found {
                let mut p = now[i].clone();
                f(&mut p)?;
                if p.y().is_none() && self.terrain.height_at(p.x(), p.z()).is_none() {
                    return Err(format!("{} would be off the ground", p.kind));
                }
                p.check().map_err(|e| format!("{}: {e}", p.kind))?;
                if p.chunk() == at {
                    kept[i] = p.clone();
                } else {
                    gone.push(i);
                    moved.push(p.clone());
                }
                after[n] = Some(p);
            }
            gone.sort_unstable();
            for i in gone.into_iter().rev() {
                kept.remove(i);
            }
            changes.insert(at, kept);
        }
        for p in moved {
            let at = p.chunk();
            changes
                .entry(at)
                .or_insert_with(|| {
                    self.terrain
                        .read_placed(|placed| placed.chunk(at.0, at.1).to_vec())
                })
                .push(p);
        }
        self.put(changes);
        Ok(after
            .into_iter()
            .map(|p| p.expect("each picked is changed"))
            .collect())
    }

    /// Puts what stands in each chunk of `changes`, in the stroke.
    fn put(&mut self, changes: BTreeMap<(i32, i32), Vec<Placement>>) {
        let stroke = self.stroke.get_or_insert_with(Default::default);
        self.terrain.edit_all(|_, placements| {
            let mut corners = Vec::new();
            for (at, now) in changes {
                stroke.set_placements(placements, at, now);
                corners.extend(chunk_tiles(at));
            }
            corners
        });
    }
}

/// A new id for `p`, `obj` and five letters and digits, from where it stands so it's the same
/// each time, none of those `taken`, which it joins.
fn new_id(p: &Placement, taken: &mut BTreeSet<String>) -> String {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in format!("{}{:?}", p.kind, p.at).bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    loop {
        let mut v = h;
        let id: String = (0..5)
            .map(|_| {
                let d = DIGITS[(v % 36) as usize] as char;
                v /= 36;
                d
            })
            .collect();
        let id = format!("obj{id}");
        if taken.insert(id.clone()) {
            return id;
        }
        h = h.wrapping_mul(0x0100_0000_01b3).wrapping_add(1);
    }
}
