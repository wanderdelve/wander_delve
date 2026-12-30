//! Rotations, the priority lists bots play a spec by, and what a rotation uses next. A port of the
//! Go server's `internal/rotation`. Each of a class's specializations carries its own, named for
//! when they're played (class.schema.json's `rotation`), which hirelings play by. The sims still
//! read files of them, as data/stock-gameplay/rotations/<class>.json for the stock classes, with
//! gear focuses beside them; the schema is schema/rotations.schema.json.
//!
//! ```json
//! {
//!   "class": "stock-gameplay:warrior",
//!   "rotations": [{
//!     "name": "steady", "spec": "praesidium", "for": "damage", "about": "builds momentum, spends it at 3",
//!     "variables": { "flush": "momentum >= 3" },
//!     "lists": {
//!       "main": [
//!         { "call": "pack", "if": "enemies(10) >= 3" },
//!         { "use": "smitekn", "if": "var.flush" },
//!         { "use": "strikekn" }
//!       ],
//!       "pack": [{ "use": "sweepkn" }]
//!     }
//!   }],
//!   "focuses": [
//!     { "name": "haste", "about": "haste over the rest", "weights": { "hasteRating": 2, "critRating": 1 } },
//!     { "name": "mastery", "spec": "praesidium", "weights": { "masteryRating": 1 } }
//!   ]
//! }
//! ```
//!
//! A rotation starts at its "main" list each time it picks. Each entry uses an ability, or calls
//! another of its lists, when its condition ("if", expr.rs) holds, or always without one; the
//! first ability whose entry holds and that can be used now is used. What the rotation doesn't
//! name is never used. Variables are conditions named once, used as var.<name>.
//!
//! Focuses are gear focuses: the weights typical gear's secondary ratings share their third of
//! each item's budget by (the Go server's game.Typical). One with no spec is for every spec of the
//! class.

mod expr;
mod names;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Deserializer, Serialize};

use crate::items::SECONDARIES;
use crate::{Error, Result, bail};

pub use expr::*;
pub use names::{REFRESHABLE, call_kind};

/// A class's rotations.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct File {
    pub class: String,
    #[serde(deserialize_with = "null_default")]
    pub rotations: Vec<Rotation>,
    #[serde(skip_serializing_if = "Vec::is_empty", deserialize_with = "null_default")]
    pub focuses: Vec<Focus>,
}

/// A gear focus: what typical gear's secondary ratings lean to.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Focus {
    pub name: String,
    /// The specialization it's for, or empty for all of them.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub spec: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub about: String,
    /// The secondary ratings' shares, by stat.
    #[serde(deserialize_with = "null_default")]
    pub weights: BTreeMap<String, f64>,
}

/// One way to play a spec.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Rotation {
    pub name: String,
    pub spec: String,
    pub about: String,
    /// The job it's played at, one of JOBS; left out, DAMAGE. A sweep ranks a job's rotations.
    pub r#for: String,
    #[serde(skip_serializing_if = "BTreeMap::is_empty", deserialize_with = "null_default")]
    pub variables: BTreeMap<String, String>,
    #[serde(deserialize_with = "null_default")]
    pub lists: BTreeMap<String, Vec<Entry>>,

    #[serde(skip)]
    vars: BTreeMap<String, Expr>,
}

/// A step of a list: use an ability, or call another list, when if holds.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub r#use: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub call: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub r#if: String,

    #[serde(skip)]
    cond: Option<Expr>,
}

/// Reads null as the default, as Go reads it into a nil map or slice.
fn null_default<'de, D, T>(d: D) -> std::result::Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

/// The list a rotation starts from.
pub const MAIN: &str = "main";

// The jobs a rotation can be for: damage on one long fight, on a pack of 2 or 3 (cleave), or on a
// pack of 5 or more (aoe), questing alone, tanking a group's mobs, or healing a group.
pub const DAMAGE: &str = "damage";
pub const CLEAVE: &str = "cleave";
pub const AOE: &str = "aoe";
pub const SOLO: &str = "solo";
pub const TANKING: &str = "tanking";
pub const HEALING: &str = "healing";

/// The jobs a rotation can be for.
pub const JOBS: &[&str] = &[DAMAGE, CLEAVE, AOE, SOLO, TANKING, HEALING];

/// Reads a class's rotations from a file, reading their conditions; check says whether they fit
/// the class.
pub fn read(path: impl AsRef<Path>) -> Result<File> {
    let path = path.as_ref();
    let raw = std::fs::read(path).map_err(|e| Error::new(format!("{}: {e}", path.display())))?;
    let mut f: File =
        serde_json::from_slice(&raw).map_err(|e| Error::new(format!("{}: {e}", path.display())))?;
    f.prepare().map_err(|e| e.context(path.display()))?;
    Ok(f)
}

impl File {
    /// A class's rotations as a file has them, their conditions read and their lists checked.
    pub fn of_rotations(class: &str, rotations: Vec<Rotation>) -> Result<File> {
        let mut f = File {
            class: class.into(),
            rotations,
            focuses: Vec::new(),
        };
        f.prepare()?;
        Ok(f)
    }

    /// Reads each rotation's conditions and checks its lists hang together.
    fn prepare(&mut self) -> Result<()> {
        let mut seen = BTreeSet::new();
        for (i, r) in self.rotations.iter_mut().enumerate() {
            if r.name.is_empty() {
                bail!("rotation {} has no name", i + 1);
            }
            if !seen.insert(format!("{}/{}", r.spec, r.name)) {
                bail!("two rotations of {} are called {}", r.spec, r.name);
            }
            if r.r#for.is_empty() {
                r.r#for = DAMAGE.to_string();
            }
            if !JOBS.contains(&r.r#for.as_str()) {
                bail!(
                    "rotation {} is for {:?}, which is none of {}",
                    r.name,
                    r.r#for,
                    JOBS.join(", ")
                );
            }
            r.prepare()
                .map_err(|e| e.context(format!("rotation {}", r.name)))?;
        }
        self.prepare_focuses()
    }

    /// Checks each focus has a name its specs see once, and weights only on secondary ratings.
    fn prepare_focuses(&self) -> Result<()> {
        for (i, fo) in self.focuses.iter().enumerate() {
            if fo.name.is_empty() {
                bail!("focus {} has no name", i + 1);
            }
            for other in &self.focuses[..i] {
                if other.name == fo.name
                    && (other.spec == fo.spec || other.spec.is_empty() || fo.spec.is_empty())
                {
                    let spec = [fo.spec.as_str(), other.spec.as_str(), "every spec"]
                        .into_iter()
                        .find(|s| !s.is_empty())
                        .unwrap_or_default();
                    bail!("two focuses for {spec} are called {}", fo.name);
                }
            }
            if fo.weights.is_empty() {
                bail!("focus {} has no weights", fo.name);
            }
            for (stat, &w) in &fo.weights {
                if !SECONDARIES.contains(&stat.as_str()) {
                    bail!(
                        "focus {} weighs {stat}, which isn't a secondary rating ({})",
                        fo.name,
                        SECONDARIES.join(", ")
                    );
                }
                if w <= 0.0 {
                    bail!("focus {} weighs {stat} at {w}; weights are above 0", fo.name);
                }
            }
        }
        Ok(())
    }

    /// Says what in the file doesn't fit the class: abilities, statuses and resources it doesn't
    /// have, names no Env knows, and variables never set. Each problem's a line.
    pub fn check(&self, c: &dyn Class) -> Vec<String> {
        let mut out = Vec::new();
        for r in &self.rotations {
            let mut say = |where_: &str, what: &str| {
                out.push(format!("{}/{} {where_}: {what}", r.spec, r.name));
            };
            let check = |where_: &str, e: &Expr, say: &mut dyn FnMut(&str, &str)| {
                e.uses(|n, args, is_call| {
                    let problem = names::known(n, args, is_call, c, &r.vars);
                    if !problem.is_empty() {
                        say(where_, &problem);
                    }
                });
            };
            for (k, e) in &r.vars {
                check(&format!("variable {k}"), e, &mut say);
            }
            for (list, entries) in &r.lists {
                for (i, e) in entries.iter().enumerate() {
                    let where_ = format!("{list}'s entry {}", i + 1);
                    if !e.r#use.is_empty() && !c.has_ability(&e.r#use) {
                        say(&where_, &format!("the class has no ability {}", e.r#use));
                    }
                    if let Some(cond) = &e.cond {
                        check(&where_, cond, &mut say);
                    }
                }
            }
        }
        out.sort();
        out
    }

    /// The file's rotations for a spec.
    pub fn of(&self, spec: &str) -> Vec<&Rotation> {
        self.rotations.iter().filter(|r| r.spec == spec).collect()
    }

    /// The file's rotations of a spec for a job (Go's For).
    pub fn for_job(&self, spec: &str, job: &str) -> Vec<&Rotation> {
        self.of(spec).into_iter().filter(|r| r.r#for == job).collect()
    }

    /// The file's gear focuses for a spec: those for every spec, and its own.
    pub fn focuses_of(&self, spec: &str) -> Vec<&Focus> {
        self.focuses
            .iter()
            .filter(|fo| fo.spec.is_empty() || fo.spec == spec)
            .collect()
    }

    /// The spec's gear focus called name, or None.
    pub fn focus_named(&self, spec: &str, name: &str) -> Option<&Focus> {
        self.focuses_of(spec).into_iter().find(|fo| fo.name == name)
    }

    /// The spec's rotation called name, or None.
    pub fn named(&self, spec: &str, name: &str) -> Option<&Rotation> {
        self.of(spec).into_iter().find(|r| r.name == name)
    }
}

impl Rotation {
    fn prepare(&mut self) -> Result<()> {
        if self.lists.get(MAIN).is_none_or(Vec::is_empty) {
            bail!("it has no main list");
        }
        self.vars.clear();
        for (k, text) in &self.variables {
            let e = parse(text).map_err(|e| e.context(format!("variable {k}")))?;
            self.vars.insert(k.clone(), e);
        }
        let names: BTreeSet<String> = self.lists.keys().cloned().collect();
        for (list, entries) in &mut self.lists {
            for (i, e) in entries.iter_mut().enumerate() {
                if e.r#use.is_empty() == e.call.is_empty() {
                    bail!("{list}'s entry {} needs one of use or call", i + 1);
                }
                if !e.call.is_empty() && !names.contains(&e.call) {
                    bail!("{list}'s entry {} calls {}, which it doesn't have", i + 1, e.call);
                }
                if !e.r#if.is_empty() {
                    let cond =
                        parse(&e.r#if).map_err(|err| err.context(format!("{list}'s entry {}", i + 1)))?;
                    e.cond = Some(cond);
                }
            }
        }
        // A list calling itself round would pick forever.
        self.visit(MAIN, &[])
    }

    fn visit(&self, list: &str, path: &[&str]) -> Result<()> {
        if path.contains(&list) {
            let mut round = path.to_vec();
            round.push(list);
            bail!("its lists call round: {}", round.join(" -> "));
        }
        let mut path = path.to_vec();
        path.push(list);
        for e in self.lists.get(list).into_iter().flatten() {
            if !e.call.is_empty() {
                self.visit(&e.call, &path)?;
            }
        }
        Ok(())
    }

    /// The ability the rotation uses now, or "" for none, with env answering its conditions and can
    /// saying whether an ability can be used now: off cooldown, affordable, in reach and the rest.
    pub fn next(&self, env: &dyn Env, mut can: impl FnMut(&str) -> bool) -> Result<String> {
        let env = VarEnv {
            env,
            vars: &self.vars,
        };
        self.pick(MAIN, &env, &mut can)
    }

    fn pick(&self, list: &str, env: &dyn Env, can: &mut dyn FnMut(&str) -> bool) -> Result<String> {
        for e in self.lists.get(list).into_iter().flatten() {
            if let Some(cond) = &e.cond {
                let ok = cond
                    .is_true(env)
                    .map_err(|err| err.context(format!("{}/{} {cond}", self.spec, self.name)))?;
                if !ok {
                    continue;
                }
            }
            if !e.call.is_empty() {
                let id = self.pick(&e.call, env, can)?;
                if !id.is_empty() {
                    return Ok(id);
                }
                continue;
            }
            if can(&e.r#use) {
                return Ok(e.r#use.clone());
            }
        }
        Ok(String::new())
    }

    /// Every ability the rotation names, in its lists' order, main's first.
    pub fn uses(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut done = BTreeSet::new();
        self.visit_uses(MAIN, &mut done, &mut out);
        out
    }

    fn visit_uses<'a>(&'a self, list: &'a str, done: &mut BTreeSet<&'a str>, out: &mut Vec<String>) {
        if !done.insert(list) {
            return;
        }
        for e in self.lists.get(list).into_iter().flatten() {
            if !e.r#use.is_empty() && !out.contains(&e.r#use) {
                out.push(e.r#use.clone());
            }
            if !e.call.is_empty() {
                self.visit_uses(&e.call, done, out);
            }
        }
    }
}

/// What check needs of a class: whether it has an ability, a status or a resource.
pub trait Class {
    fn has_ability(&self, id: &str) -> bool;
    fn has_status(&self, id: &str) -> bool;
    fn has_resource(&self, key: &str) -> bool;
}

/// Answers var.<name> from a rotation's variables, and the rest from env.
struct VarEnv<'a> {
    env: &'a dyn Env,
    vars: &'a BTreeMap<String, Expr>,
}

impl Env for VarEnv<'_> {
    fn value(&self, n: &str) -> Result<f64> {
        if let Some(k) = n.strip_prefix("var.") {
            let Some(e) = self.vars.get(k) else {
                bail!("there's no variable {k}");
            };
            return e.eval(self);
        }
        self.env.value(n)
    }

    fn call(&self, n: &str, args: &[Arg]) -> Result<f64> {
        self.env.call(n, args)
    }
}

#[cfg(test)]
mod tests;
