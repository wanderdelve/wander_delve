//! Placing objects by hand and changing them, as the old browser editor's build tools did
//! (`client/src/model/placedOps.js`): placing one, moving and turning some together, changing
//! their size, lift, blocking, light and settings, and taking them away, each a change in the
//! stroke. A thing picked is named by the placement itself, as it stands: an object no longer
//! standing just so is refused, so a stale pick never changes the wrong one.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use serde_json::{Map, Value};
use wanderdelve_source::files::Folder;
use wanderdelve_source::placements::{Blocking, Placement, Present, TURN_STEP};

use crate::Editing;
use crate::growing::chunk_tiles;
use crate::ids;

/// How far over or under the ground a placement on it can stand, ft.
const LIFT: (f64, f64) = (-8.0, 7.75);
/// The settings a placement may have, beside its light: its readable text, loot and secret, who
/// it's there for, and its signs' words and its colors.
const SETTINGS: [&str; 11] = [
    "lore",
    "label",
    "text",
    "look",
    "inLibrary",
    "set",
    "loot",
    "secret",
    "present",
    "texts",
    "colors",
];

/// A change to things picked; what it leaves out stays as it is.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Change {
    /// A factor of its kind's size, a quarter to 5.
    pub scale: Option<f64>,
    /// On the ground, how far over it, ft.
    pub lift: Option<f64>,
    /// Degrees it leans forward, the way it faces, about its own side-to-side axis, -180 to 180.
    pub tilt: Option<f64>,
    /// Degrees counterclockwise about its own upright axis, as built.
    pub spin: Option<f64>,
    /// How many segments of a repeating kind it has, 1 to 256.
    pub segments: Option<u16>,
    /// A ladder's own spots, or `as-kind` for its kind's.
    pub spots: Option<OwnOr<wanderdelve_source::placements::Spots>>,
    /// Its own blocking, or `as-kind` for its kind's.
    pub blocking: Option<OwnOr<Blocking>>,
    /// Whether its light shines only at night, or `as-kind` for as its kind says.
    pub night: Option<OwnOr<bool>>,
    /// Kept at its height, `[x, y, z]`, rather than standing on the ground as it changes.
    pub keep_height: Option<bool>,
    /// Its settings to set, each null to take away: `lore`, `label`, `text`, `look`, `inLibrary`, `set`,
    /// `loot`, `secret`, `present`, `texts` and `colors`.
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

/// Degrees `v` to a ten-thousandth.
pub(crate) fn ten_thousandth(v: f64) -> f64 {
    (v * 1e4).round() / 1e4
}

/// `v` in quarter feet.
pub(crate) fn quarter(v: f64) -> f64 {
    (v * 4.0).round() / 4.0
}

/// `deg` in 64ths of a turn, 0 to 360.
pub(crate) fn turn_of(deg: f64) -> f64 {
    ((deg / TURN_STEP).round() as i64).rem_euclid(64) as f64 * TURN_STEP
}

/// Whether `c` is a color, `#rrggbb`.
fn is_color(c: &str) -> bool {
    c.strip_prefix('#')
        .is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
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
            "texts" => v.as_object().is_some_and(|t| t.values().all(Value::is_string)),
            "colors" => v
                .as_array()
                .is_some_and(|list| list.iter().all(|c| c.as_str().is_some_and(is_color))),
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
    if let Some(Err(problem)) = Present::of(s) {
        return Some(problem);
    }
    crate::catalog_lore::readable_problems(s).into_iter().next()
}

impl Editing {
    /// What's wrong with the flags settings `s` go by, if any isn't there.
    fn present_problem(&mut self, s: &Map<String, Value>) -> Option<String> {
        let Ok(present) = Present::of(s)? else {
            return None; // said by settings_problem
        };
        let missing = present.flags().find(|f| !self.names_one("flags", f))?;
        Some(format!("there's no flag {missing}"))
    }

    /// The names of the signs on object kind `kind`, whose words a placement can set.
    fn signs_of(&self, kind: &str) -> Result<BTreeSet<String>, String> {
        let recipe = self.object_recipe(kind)?;
        let pieces = recipe["pieces"].as_array().into_iter().flatten();
        Ok(pieces
            .flat_map(|p| p["texts"].as_array().into_iter().flatten())
            .filter_map(|t| t["name"].as_str().map(String::from))
            .collect())
    }

    /// Object kind `kind`'s recipe, from the package or one read among.
    pub(crate) fn object_recipe(&self, kind: &str) -> Result<Value, String> {
        let (from, own) = wanderdelve_source::names::split(self.slug(), kind);
        let folder = if from == self.slug() {
            Folder::open(&self.folder).map_err(|e| e.to_string())?
        } else {
            let set = self.surface.as_ref().and_then(|s| s.set.as_ref());
            let member = set
                .and_then(|set| set.get(from))
                .ok_or_else(|| format!("{kind} is in package {from}, which isn't among the packages read"))?;
            member.folder.clone()
        };
        let asset = wanderdelve_source::assets::read_one(&folder, "objects", own)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("there's no object {kind}"))?;
        serde_json::from_slice(&asset.bytes).map_err(|e| format!("{kind}: {e}"))
    }

    /// What's wrong with words `texts` for the signs on the objects `picked`: a sign one's kind
    /// hasn't got.
    fn texts_problem(&self, picked: &[Placement], texts: &Map<String, Value>) -> Option<String> {
        let kinds: BTreeSet<&str> = picked.iter().map(|p| p.kind.as_str()).collect();
        for kind in kinds {
            let signs = match self.signs_of(kind) {
                Ok(signs) => signs,
                Err(why) => return Some(why),
            };
            if let Some(name) = texts.keys().find(|name| !signs.contains(*name)) {
                let has = match signs.is_empty() {
                    true => "it has none".to_string(),
                    false => format!("it has {}", Vec::from_iter(signs).join(", ")),
                };
                return Some(format!("{kind} has no sign called {name}: {has}"));
            }
        }
        None
    }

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
    pub fn place_object(&mut self, p: Placement) -> Result<Placement, String> {
        let [p] = self.place_objects(vec![p])?.try_into().expect("one placed");
        Ok(p)
    }

    /// Places each of `list` as `place_object` does, all or none, as pasting does. Gives them as
    /// placed. Those with settings get ids of their own, none the same as another's.
    pub fn place_objects(&mut self, list: Vec<Placement>) -> Result<Vec<Placement>, String> {
        let mut taken: BTreeSet<String> = self
            .terrain
            .read_placed(|placed| placed.all().filter_map(|p| p.id.clone()).collect());
        let mut out = Vec::new();
        let mut changes: BTreeMap<(i32, i32), Vec<Placement>> = BTreeMap::new();
        for mut p in list {
            p.by_hand = true;
            p.at = p.at.iter().map(|&v| quarter(v)).collect();
            p.turn = turn_of(p.turn);
            p.lift = quarter(p.lift);
            if p.y().is_none() && self.terrain.height_at(p.x(), p.z()).is_none() {
                return Err(format!(
                    "there's no ground at {},{} to stand {} on",
                    p.x(),
                    p.z(),
                    p.kind
                ));
            }
            if let Some(s) = &p.settings {
                if let Some(problem) = settings_problem(s) {
                    return Err(problem);
                }
                if let Some(Value::Object(loot)) = s.get("loot")
                    && let Some(problem) = self.loot_problem(loot)
                {
                    return Err(problem);
                }
                if let Some(problem) = self.present_problem(s) {
                    return Err(problem);
                }
                match &p.id {
                    Some(id) if !taken.contains(id) => {
                        taken.insert(id.clone());
                    }
                    _ => p.id = Some(new_id(&p, &mut taken)),
                }
            }
            p.check().map_err(|e| format!("{}: {e}", p.kind))?;
            let at = p.chunk();
            changes
                .entry(at)
                .or_insert_with(|| {
                    self.terrain
                        .read_placed(|placed| placed.chunk(at.0, at.1).to_vec())
                })
                .push(p.clone());
            out.push(p);
        }
        self.put(changes);
        Ok(out)
    }

    /// The object the ray from `from` along `along` meets first, within `within` lengths of
    /// `along`, as an upright cylinder its footprint's reach round and its height tall (those the
    /// packages haven't got 1 ft round and 4 ft tall); and how far along it meets it, in lengths
    /// of `along`.
    pub fn object_hit(&mut self, from: [f64; 3], along: [f64; 3], within: f64) -> Option<(Placement, f64)> {
        let objects = self.objects().unwrap_or_default();
        let slug = self.slug().to_string();
        let flat = along[0].hypot(along[2]);
        // The objects near the ray's line on the ground, every 64 ft along it.
        let steps = (within * flat / 64.0).ceil().max(1.0) as usize;
        let mut near: Vec<Placement> = Vec::new();
        for n in 0..=steps {
            let t = within * n as f64 / steps as f64;
            for p in self.objects_near([from[0] + along[0] * t, from[2] + along[2] * t], 64.0) {
                if !near.contains(&p) {
                    near.push(p);
                }
            }
        }
        let mut best: Option<(Placement, f64)> = None;
        for p in near {
            let Some(stand) = objects.stand(&self.terrain, &slug, &p) else {
                continue;
            };
            let (reach, height) = match stand.size {
                Some((r, h)) => (r.max(0.5), h.max(1.0)),
                None => (1.0, 4.0),
            };
            let foot = [p.x(), stand.foot, p.z()];
            // A repeating one is met at any of its segments, each a step further in its own axes.
            let step = objects
                .entry(&stand.kind)
                .and_then(|k| k.step)
                .filter(|_| p.segments > 1)
                .map(|s| s.map(|v| v * stand.scale));
            // A tilted, spun or repeating one is met in its own axes, the ray turned back as it's
            // turned.
            let (from, along, foot) = if p.tilt == 0.0 && p.spin == 0.0 && step.is_none() {
                (from, along, foot)
            } else {
                let back = |v: [f64; 3]| {
                    let (yaw, tilt, spin) = (p.turn.to_radians(), p.tilt.to_radians(), p.spin.to_radians());
                    wanderdelve_ground::turned(v, -spin, -tilt, -yaw)
                };
                let off = [0, 1, 2].map(|k| from[k] - foot[k]);
                (back(off), back(along), [0.0; 3])
            };
            let segments = if step.is_some() { p.segments } else { 1 };
            let step = step.unwrap_or_default();
            let Some(t) = (0..segments)
                .filter_map(|k| {
                    let at = [0, 1, 2].map(|i| foot[i] + step[i] * f64::from(k));
                    cylinder_hit(from, along, at, reach, height)
                })
                .min_by(f64::total_cmp)
            else {
                continue;
            };
            if t <= within && best.as_ref().is_none_or(|b| t < b.1) {
                best = Some((p, t));
            }
        }
        best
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

    /// Assigns an id to an object a quest refers to, in the quest's stroke.
    pub fn quest_object_id(&mut self, picked: &Placement) -> Result<String, String> {
        if let Some(id) = &picked.id {
            return Ok(id.clone());
        }
        let mut taken = self
            .terrain
            .read_placed(|all| all.all().filter_map(|p| p.id.clone()).collect());
        let id = new_id(picked, &mut taken);
        self.alter(std::slice::from_ref(picked), |p| {
            p.id = Some(id.clone());
            p.settings = Some(Map::new());
            Ok(())
        })?;
        Ok(id)
    }

    /// Makes `change` to the objects `picked`. Gives them as they stand after.
    pub fn change_objects(
        &mut self,
        picked: &[Placement],
        change: &Change,
    ) -> Result<Vec<Placement>, String> {
        // Loot and flags set name only what there is; those left as they were stay, whatever they name.
        if let Some(Value::Object(loot)) = change.settings.as_ref().and_then(|s| s.get("loot"))
            && let Some(problem) = self.loot_problem(loot)
        {
            return Err(problem);
        }
        if let Some(problem) = change.settings.as_ref().and_then(|s| self.present_problem(s)) {
            return Err(problem);
        }
        if let Some(Value::Object(texts)) = change.settings.as_ref().and_then(|s| s.get("texts"))
            && let Some(problem) = self.texts_problem(picked, texts)
        {
            return Err(problem);
        }
        let terrain = self.terrain.clone();
        let objects = self.objects().unwrap_or_default();
        let slug = self.slug().to_string();
        let mut taken: BTreeSet<String> = self
            .terrain
            .read_placed(|placed| placed.all().filter_map(|p| p.id.clone()).collect());
        // A plain object can still need its id as a quest target.
        let mut referenced = BTreeSet::new();
        for (_, q) in self.land_rows(crate::catalog_quests::QUESTS) {
            for key in ["giverObject", "turnInObject"] {
                if let Some(id) = q.get(key).and_then(Value::as_str) {
                    referenced.insert(id.to_owned());
                }
            }
            for o in ["objectives", "sourceItems"]
                .iter()
                .flat_map(|k| q.get(*k).and_then(Value::as_array).into_iter().flatten())
            {
                if let Some(id) = o["use"].as_str() {
                    referenced.insert(id.to_owned());
                }
                for entry in ["act", "drops"]
                    .iter()
                    .flat_map(|k| o[*k].as_array().into_iter().flatten())
                {
                    if let Some(id) = entry["object"].as_str() {
                        referenced.insert(id.to_owned());
                    }
                }
            }
        }
        self.alter(picked, |p| {
            if let Some(scale) = change.scale {
                p.scale = (scale * 100.0).round() / 100.0;
            }
            if let Some(lift) = change.lift {
                p.lift = quarter(lift);
            }
            if let Some(tilt) = change.tilt {
                p.tilt = ten_thousandth(tilt);
            }
            if let Some(spin) = change.spin {
                p.spin = ten_thousandth(spin.rem_euclid(360.0)) % 360.0;
            }
            if let Some(segments) = change.segments {
                p.segments = segments;
            }
            if let Some(spots) = change.spots {
                p.spots = match spots {
                    OwnOr::Own(s) => Some(s),
                    OwnOr::AsKind => None,
                };
            }
            if let Some(blocking) = change.blocking {
                p.blocking = match blocking {
                    OwnOr::Own(b) => Some(b),
                    OwnOr::AsKind => None,
                };
            }
            match change.keep_height {
                Some(true) if p.y().is_none() => {
                    let stand = objects.stand(&terrain, &slug, p);
                    let foot = stand.ok_or("there's no ground under it")?.foot;
                    p.at = vec![p.x(), quarter(foot), p.z()];
                    p.lift = 0.0;
                }
                Some(false) if let Some(y) = p.y() => {
                    (p.at, p.lift) = (vec![p.x(), p.z()], 0.0);
                    let stand = objects.stand(&terrain, &slug, p);
                    let ground = stand.ok_or("there's no ground under it")?.foot;
                    p.lift = quarter(y - ground).clamp(LIFT.0, LIFT.1);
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
            if settings.is_empty() && !p.id.as_ref().is_some_and(|id| referenced.contains(id)) {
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
    pub(crate) fn put(&mut self, changes: impl IntoIterator<Item = ((i32, i32), Vec<Placement>)>) {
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
pub(crate) fn new_id(p: &Placement, taken: &mut BTreeSet<String>) -> String {
    ids::from_seed(&format!("{}{:?}", p.kind, p.at), "obj", 5, taken)
}

/// How far along the ray from `from` along `along` it first meets the upright cylinder `reach` ft
/// round its foot's middle `foot` and `height` tall, through its side or its top, in lengths of
/// `along`; None where it misses it, or meets it only behind.
pub fn cylinder_hit(from: [f64; 3], along: [f64; 3], foot: [f64; 3], reach: f64, height: f64) -> Option<f64> {
    let (ox, oz) = (from[0] - foot[0], from[2] - foot[2]);
    let a = along[0] * along[0] + along[2] * along[2];
    let b = 2.0 * (ox * along[0] + oz * along[2]);
    let c = ox * ox + oz * oz - reach * reach;
    let (top, low) = (foot[1] + height, foot[1]);
    let at_height = |y: f64| (along[1].abs() > 1e-12).then(|| (y - from[1]) / along[1]);
    // The stretch of the ray inside the cylinder's round, seen from above.
    let (t0, t1) = if a < 1e-12 {
        if c > 0.0 {
            return None;
        }
        (f64::NEG_INFINITY, f64::INFINITY)
    } else {
        let d = b * b - 4.0 * a * c;
        if d < 0.0 {
            return None;
        }
        ((-b - d.sqrt()) / (2.0 * a), (-b + d.sqrt()) / (2.0 * a))
    };
    // ...and the stretch between its foot and top.
    let (h0, h1) = match (at_height(low), at_height(top)) {
        (Some(l), Some(t)) => (l.min(t), l.max(t)),
        _ if (low..=top).contains(&from[1]) => (f64::NEG_INFINITY, f64::INFINITY),
        _ => return None,
    };
    let (enter, leave) = (t0.max(h0).max(0.0), t1.min(h1));
    (enter <= leave).then_some(enter)
}
