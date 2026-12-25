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
    pub fn tiers(&self) -> Vec<&String> {
        let mut out: Vec<&String> = self.talents.keys().collect();
        out.sort_by_key(|tier| atoi(tier));
        out
    }

    /// The level a tier opens at.
    pub fn tier_level(tier: &str) -> i64 {
        atoi(tier)
    }

    /// The talents in a tier someone of specialization `spec` can pick, with `above` picked in
    /// the tier above, or "" for none.
    pub fn offered<'a>(&'a self, tier: &str, spec: &str, above: &str) -> Vec<&'a Talent> {
        let all = self.talents.get(tier).map_or(&[][..], Vec::as_slice);
        all.iter()
            .filter(|t| !granted(t, spec).is_empty() && (t.requires.is_empty() || t.requires == above))
            .collect()
    }

    /// How many choices a character of this level and build has yet to make: its specialization
    /// once it's reached SPEC_LEVEL, and each tier it's reached with a talent it could pick and
    /// none picked.
    pub fn picks_left(&self, b: &Build, level: i64) -> usize {
        let b = self.allowed(b, level);
        let spec = level >= SPEC_LEVEL && !self.specializations.is_empty() && b.specialization.is_empty();
        let mut left = usize::from(spec);
        let mut above = "";
        for tier in self.tiers() {
            let picked = b.talent(tier);
            if atoi(tier) <= level
                && picked.is_empty()
                && !self.offered(tier, &b.specialization, above).is_empty()
            {
                left += 1;
            }
            above = picked;
        }
        left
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
    fn the_choices_left_are_a_specialization_reached_and_each_tier_reached_with_none_picked() {
        let data: Data = serde_json::from_str(&testdata("build.json")).unwrap();
        let class = &data.class;
        let build = |spec: &str, talents: &[(&str, &str)]| Build {
            specialization: spec.into(),
            talents: talents
                .iter()
                .map(|(t, p)| (t.to_string(), p.to_string()))
                .collect(),
        };
        assert_eq!(class.picks_left(&build("", &[]), 9), 0);
        assert_eq!(class.picks_left(&build("", &[]), 10), 1, "the specialization");
        assert_eq!(class.picks_left(&build("guard", &[]), 15), 1, "tier 15");
        assert_eq!(class.picks_left(&build("guard", &[("15", "both")]), 15), 0);
        assert_eq!(class.picks_left(&build("guard", &[("15", "both")]), 20), 1);
        assert_eq!(
            class.picks_left(&build("", &[("15", "nothing")]), 20),
            3,
            "it isn't one"
        );
        let ids = |ts: Vec<&Talent>| ts.iter().map(|t| t.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(class.offered("15", "", "")), ["both", "gift"]);
        assert_eq!(
            ids(class.offered("15", "guard", "")),
            ["both", "guardonly", "gift"]
        );
        assert_eq!(ids(class.offered("20", "guard", "gift")), ["free"]);
        assert_eq!(ids(class.offered("20", "guard", "both")), ["after", "free"]);
    }

    #[test]
    fn a_talent_says_what_it_does_then_what_it_does_for_your_specialization() {
        let talent: Talent = serde_json::from_value(serde_json::json!({
            "id": "t", "name": "T", "description": "Hits harder.",
            "specializations": {"guard": "And blocks.", "none": "Choose one to see more."}
        }))
        .unwrap();
        assert_eq!(talent.said_for("guard"), "Hits harder. And blocks.");
        assert_eq!(talent.said_for(""), "Hits harder. Choose one to see more.");
        assert_eq!(talent.said_for("blade"), "Hits harder. Choose one to see more.");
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
