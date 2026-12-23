//! Controls: what takes a unit's character away from it, or stops it moving, swinging or casting.

use super::{Ability, Status};

/// The controls that take your character away from you, each with what it says when you try
/// something.
const HELPLESS: &[(&str, &str)] = &[
    ("stun", "you're stunned"),
    ("incapacitate", "you're incapacitated"),
    ("disorient", "you're disoriented"),
    ("fear", "you're afraid"),
];

/// What a control says when you try something, or "" for one that doesn't take you away.
fn why_helpless(control: &str) -> &'static str {
    HELPLESS
        .iter()
        .find(|(c, _)| *c == control)
        .map_or("", |&(_, why)| why)
}

impl Status {
    /// The controls a status puts on its holder, in the order it lists them.
    pub fn controls(&self) -> Vec<String> {
        self.effects
            .iter()
            .filter(|e| e.r#type == "control" && !e.control.is_empty())
            .map(|e| e.control.clone())
            .collect()
    }

    /// Whether taking damage ends a status: one that says so, or one holding its holder with a
    /// control that damage breaks.
    pub fn breaks_on_damage(&self) -> bool {
        if self.breaks_on.iter().any(|b| b == "damage") {
            return true;
        }
        self.controls()
            .iter()
            .any(|c| c == "incapacitate" || c == "disorient" || c == "fear")
    }
}

impl Ability {
    /// Whether it's physical, as one of no school is, and not a spell.
    pub fn is_physical(&self) -> bool {
        (self.school.is_empty() && self.schools.is_empty())
            || self.school == "physical"
            || self.schools == ["physical"]
    }
}

/// Why controls stop you using an ability, or "" if they don't. Silence stops everything but
/// physical abilities, and disarm stops physical ones in melee. One used `whileControlled` is
/// never stopped.
pub fn blocked(controls: &[String], a: &Ability) -> &'static str {
    if a.while_controlled {
        return "";
    }
    for c in controls {
        let why = why_helpless(c);
        if !why.is_empty() {
            return why;
        }
    }
    let physical = a.is_physical();
    if controls.iter().any(|c| c == "silence") && !physical {
        return "you're silenced";
    }
    if controls.iter().any(|c| c == "disarm") && physical && a.range.melee {
        return "you're disarmed";
    }
    ""
}

/// Whether controls leave a unit able to auto-attack.
pub fn can_swing(controls: &[String]) -> bool {
    !controls
        .iter()
        .any(|c| !why_helpless(c).is_empty() || c == "disarm")
}

/// Whether controls stop a unit moving.
pub fn holds_still(controls: &[String]) -> bool {
    controls
        .iter()
        .any(|c| !why_helpless(c).is_empty() || c == "root")
}

/// Whether controls have taken a unit's character away from it.
pub fn helpless(controls: &[String]) -> bool {
    controls.iter().any(|c| !why_helpless(c).is_empty())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use serde::Deserialize;

    use super::super::testutil::*;
    use super::super::*;

    #[derive(Deserialize)]
    struct Data {
        abilities: BTreeMap<String, Ability>,
        cases: Vec<Case>,
    }

    #[derive(Deserialize)]
    struct Case {
        controls: Vec<String>,
        swing: bool,
        still: bool,
        blocked: BTreeMap<String, String>,
    }

    #[test]
    fn controls() {
        let data: Data = serde_json::from_str(&testdata("controls.json")).unwrap();
        for c in &data.cases {
            assert_eq!(can_swing(&c.controls), c.swing, "{:?}: can swing", c.controls);
            assert_eq!(holds_still(&c.controls), c.still, "{:?}: holds still", c.controls);
            for (id, a) in &data.abilities {
                let want = c.blocked.get(id).map_or("", String::as_str);
                assert_eq!(blocked(&c.controls, a), want, "{:?} on {id}", c.controls);
            }
        }
    }

    #[test]
    fn an_ability_used_while_controlled_is_never_blocked() {
        let a = Ability {
            school: "holy".into(),
            while_controlled: true,
            ..Ability::default()
        };
        for c in ["stun", "fear", "silence", "disarm"] {
            assert_eq!(blocked(&[c.to_string()], &a), "", "{c}");
        }
        let plain = Ability {
            school: "holy".into(),
            ..Ability::default()
        };
        assert_eq!(blocked(&["stun".to_string()], &plain), "you're stunned");
    }

    #[test]
    fn breaks_on_damage() {
        for (control, want) in [
            ("incapacitate", true),
            ("disorient", true),
            ("fear", true),
            ("stun", false),
            ("root", false),
        ] {
            let s = Status {
                effects: vec![Arc::new(StatusEffect {
                    r#type: "control".into(),
                    control: control.into(),
                    ..StatusEffect::default()
                })],
                ..Status::default()
            };
            assert_eq!(s.breaks_on_damage(), want, "{control}");
        }
        let s = Status {
            breaks_on: strs(&["damage"]),
            ..Status::default()
        };
        assert!(s.breaks_on_damage(), "a status that says so");
    }
}
