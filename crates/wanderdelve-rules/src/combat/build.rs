//! Builds: what a character chose, its specialization and talents, and what it allows.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{Class, Talent, TalentGrant};

/// When a character picks a specialization.
pub const SPEC_LEVEL: i64 = 10;

/// What a character chose: its specialization and a talent for each tier, by the tier's level.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Build {
    pub specialization: String,
    pub talents: BTreeMap<String, String>,
}

impl Build {
    /// The talent picked in a tier, or "" for none.
    fn talent(&self, tier: &str) -> &str {
        self.talents.get(tier).map_or("", String::as_str)
    }
}

/// What a talent gives someone of this specialization.
fn granted(t: &Talent, spec: &str) -> Vec<TalentGrant> {
    t.grants
        .iter()
        .filter(|g| g.spec.is_empty() || g.spec == spec)
        .cloned()
        .collect()
}

/// A number as Go's strconv.Atoi reads it, 0 when it isn't one.
fn atoi(s: &str) -> i64 {
    s.parse().unwrap_or(0)
}

impl Class {
    /// The class's talent tiers, lowest first.
    fn tiers(&self) -> Vec<&String> {
        let mut out: Vec<&String> = self.talents.keys().collect();
        out.sort_by_key(|tier| atoi(tier));
        out
    }

    /// A build with what a character of this level can't have left out. The client has the same
    /// rule (play/build.js), and testdata/build.json checks both.
    pub fn allowed(&self, b: &Build, level: i64) -> Build {
        let mut out = Build::default();
        if level >= SPEC_LEVEL && self.specializations.iter().any(|s| s.id == b.specialization) {
            out.specialization = b.specialization.clone();
        }
        let mut above = String::new();
        for tier in self.tiers() {
            let mut picked = String::new();
            if atoi(tier) <= level {
                for t in &self.talents[tier] {
                    let want = b.talent(tier);
                    if !want.is_empty()
                        && t.id == want
                        && !granted(t, &out.specialization).is_empty()
                        && (t.requires.is_empty() || t.requires == above)
                    {
                        picked = t.id.clone();
                    }
                }
            }
            if !picked.is_empty() {
                out.talents.insert(tier.clone(), picked.clone());
            }
            above = picked;
        }
        out
    }

    /// Everything an allowed build's talents give it.
    pub(crate) fn talent_grants(&self, b: &Build) -> Vec<TalentGrant> {
        let mut out = Vec::new();
        for tier in self.tiers() {
            let want = b.talent(tier);
            for t in &self.talents[tier] {
                if !want.is_empty() && t.id == want {
                    out.extend(granted(t, &b.specialization));
                }
            }
        }
        out
    }
}

/// Whether going from one allowed build to another changes a choice already made: a
/// specialization or a tier's talent picked before. Only a rest area allows that. Making a choice
/// not yet made, in a tier you've just reached or your specialization at SPEC_LEVEL, can be done
/// anywhere. The client has the same rule (play/build.js), and testdata/build.json checks both.
pub fn remakes(from: &Build, to: &Build) -> bool {
    if !from.specialization.is_empty() && to.specialization != from.specialization {
        return true;
    }
    from.talents
        .iter()
        .any(|(tier, picked)| !picked.is_empty() && to.talent(tier) != picked)
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::super::testutil::*;
    use super::super::*;

    #[derive(Deserialize)]
    struct Data {
        class: Class,
        cases: Vec<Case>,
        changes: Vec<Change>,
    }

    #[derive(Deserialize)]
    struct Case {
        name: String,
        level: i64,
        build: Build,
        want: Build,
        known: Vec<String>,
        held: Vec<String>,
    }

    #[derive(Deserialize)]
    struct Change {
        name: String,
        from: Build,
        to: Build,
        remakes: bool,
    }

    #[test]
    fn builds() {
        let data: Data = serde_json::from_str(&testdata("build.json")).unwrap();
        for mut c in data.cases {
            let got = data.class.allowed(&c.build, c.level);
            assert!(
                got.specialization == c.want.specialization && got.talents == c.want.talents,
                "{}: build = {got:?}, want {:?}",
                c.name,
                c.want
            );
            let mut known: Vec<String> = data
                .class
                .abilities
                .iter()
                .filter(|a| data.class.knows(a, c.level, &got))
                .map(|a| a.id.clone())
                .collect();
            known.sort();
            c.known.sort();
            assert_eq!(known, c.known, "{}: known", c.name);
            let mut held = data.class.held_from(c.level, &got);
            held.sort();
            c.held.sort();
            assert_eq!(held, c.held, "{}: held", c.name);
        }
        for c in data.changes {
            assert_eq!(remakes(&c.from, &c.to), c.remakes, "{}: remakes", c.name);
        }
    }
}
