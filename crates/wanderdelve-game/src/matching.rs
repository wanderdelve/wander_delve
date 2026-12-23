//! Matching a save against a newer World: whatever a character has that the World no longer
//! defines is kept out of play, in the save's `hidden` table, and whatever hidden thing the World
//! defines again comes back.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use wanderdelve_protocol::rails::{
    AchievementProgress, Character, FoundSecret, KnownProfession, QuestProgress, Standing,
};
use wanderdelve_saves::{Hidden, Saves};
use wanderdelve_world::World;

/// The ids of everything a World defines that a character can have.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Defined {
    pub quests: BTreeSet<String>,
    pub flags: BTreeSet<String>,
    /// Each profession, with its recipes, those left out for want of their makings too.
    pub professions: BTreeMap<String, BTreeSet<String>>,
    pub factions: BTreeSet<String>,
    /// Each secret's key, as a found one names it, when they're known: they're in the
    /// continents' ground, which `of` doesn't read. Unknown, found secrets are left as they are.
    pub secrets: Option<BTreeSet<String>>,
    pub achievements: BTreeSet<String>,
}

impl Defined {
    /// What `world` defines.
    pub fn of(world: &World) -> Defined {
        let ids = |list: &mut dyn Iterator<Item = &String>| list.cloned().collect::<BTreeSet<_>>();
        Defined {
            quests: ids(&mut world.quests.by_id.keys()),
            flags: ids(&mut world.flags.keys()),
            professions: world
                .professions
                .iter()
                .map(|(id, p)| {
                    let left_out = world.left_out.get(id).into_iter().flatten();
                    (
                        id.clone(),
                        p.recipes.iter().chain(left_out).map(|r| r.id.clone()).collect(),
                    )
                })
                .collect(),
            factions: ids(&mut world.factions.iter().map(|f| &f.id)),
            secrets: None,
            achievements: ids(&mut world.achievements.by_id.keys()),
        }
    }
}

/// What matching did to one character: the kind and id of each thing hidden and brought back.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Matched {
    pub character: i64,
    pub name: String,
    pub hidden: Vec<(String, String)>,
    pub restored: Vec<(String, String)>,
}

impl Matched {
    /// Whether matching changed nothing.
    pub fn is_empty(&self) -> bool {
        self.hidden.is_empty() && self.restored.is_empty()
    }
}

/// A thing to keep out of play: its kind, its id and itself.
pub type ToHide = (String, String, Value);

/// Matches character `c` against what a World defines, given what of its is hidden already: it
/// takes out of `c` what's gone and puts back what's defined again. Gives what to hide, the
/// hidden rows to take away, and what changed.
pub fn match_character(
    c: &mut Character,
    hidden: &[Hidden],
    d: &Defined,
) -> (Vec<ToHide>, Vec<i64>, Matched) {
    let mut m = Matching {
        hide: Vec::new(),
        unhide: Vec::new(),
        matched: Matched {
            character: c.id,
            name: c.name.clone(),
            ..Default::default()
        },
    };
    let id = c.id;
    for h in hidden.iter().filter(|h| h.character_id == id) {
        m.restore(c, h, d);
    }
    m.hide_gone(c, d);
    (m.hide, m.unhide, m.matched)
}

struct Matching {
    hide: Vec<ToHide>,
    unhide: Vec<i64>,
    matched: Matched,
}

impl Matching {
    /// Puts hidden thing `h` back into `c` if the World defines it again. One `c` has again
    /// already, as a quest taken anew, just goes.
    fn restore(&mut self, c: &mut Character, h: &Hidden, d: &Defined) {
        let back = match h.kind.as_str() {
            "quest" if d.quests.contains(&h.thing) => {
                put_back(&mut c.quests, h, |q: &QuestProgress| &q.quest)
            }
            "flag" if d.flags.contains(&h.thing) => {
                if !c.flags.contains(&h.thing) {
                    c.flags.push(h.thing.clone());
                }
                true
            }
            "profession" if d.professions.contains_key(&h.thing) => {
                put_back(&mut c.professions, h, |p: &KnownProfession| &p.id)
            }
            "recipe" => {
                let profession = h.value["profession"].as_str().unwrap_or_default();
                let defined = d
                    .professions
                    .get(profession)
                    .is_some_and(|r| r.contains(&h.thing));
                match c.professions.iter_mut().find(|p| p.id == profession) {
                    Some(p) if defined => {
                        if !p.recipes.contains(&h.thing) {
                            p.recipes.push(h.thing.clone());
                        }
                        true
                    }
                    _ => false,
                }
            }
            "standing" if d.factions.contains(&h.thing) => {
                put_back(&mut c.standings, h, |s: &Standing| &s.faction)
            }
            "secret" if d.secrets.as_ref().is_some_and(|s| s.contains(&h.thing)) => {
                put_back(&mut c.found, h, |f: &FoundSecret| &f.secret)
            }
            "achievement" if d.achievements.contains(&h.thing) => {
                put_back(&mut c.achievements, h, |a: &AchievementProgress| &a.id)
            }
            "title" if d.achievements.contains(&h.thing) => {
                if c.title.is_empty() {
                    c.title = h.thing.clone();
                }
                true
            }
            _ => false,
        };
        if back {
            self.unhide.push(h.id);
            self.matched.restored.push((h.kind.clone(), h.thing.clone()));
        }
    }

    /// Takes out of `c` whatever the World doesn't define.
    fn hide_gone(&mut self, c: &mut Character, d: &Defined) {
        self.take(&mut c.quests, "quest", |q| &q.quest, |q| d.quests.contains(q));
        let flags = std::mem::take(&mut c.flags);
        for flag in flags {
            if d.flags.contains(&flag) {
                c.flags.push(flag);
            } else {
                self.note("flag", &flag, Value::Bool(true));
            }
        }
        self.take(
            &mut c.professions,
            "profession",
            |p| &p.id,
            |p| d.professions.contains_key(p),
        );
        for p in &mut c.professions {
            let recipes = &d.professions[&p.id];
            for r in std::mem::take(&mut p.recipes) {
                if recipes.contains(&r) {
                    p.recipes.push(r);
                } else {
                    self.hide.push((
                        "recipe".into(),
                        r.clone(),
                        serde_json::json!({"profession": p.id}),
                    ));
                    self.matched.hidden.push(("recipe".into(), r));
                }
            }
        }
        self.take(
            &mut c.standings,
            "standing",
            |s| &s.faction,
            |f| d.factions.contains(f),
        );
        if let Some(secrets) = &d.secrets {
            self.take(&mut c.found, "secret", |f| &f.secret, |s| secrets.contains(s));
        }
        self.take(
            &mut c.achievements,
            "achievement",
            |a| &a.id,
            |a| d.achievements.contains(a),
        );
        if !c.title.is_empty() && !d.achievements.contains(&c.title) {
            let title = std::mem::take(&mut c.title);
            self.note("title", &title, Value::Null);
        }
    }

    /// Takes each of `list` whose id isn't `defined` out of it, to hide as a `kind`.
    fn take<T: Serialize>(
        &mut self,
        list: &mut Vec<T>,
        kind: &str,
        id: impl Fn(&T) -> &String,
        defined: impl Fn(&String) -> bool,
    ) {
        for t in std::mem::take(list) {
            if defined(id(&t)) {
                list.push(t);
            } else {
                let thing = id(&t).clone();
                self.note(kind, &thing, serde_json::to_value(&t).unwrap_or_default());
            }
        }
    }

    fn note(&mut self, kind: &str, thing: &str, value: Value) {
        self.hide.push((kind.into(), thing.into(), value));
        self.matched.hidden.push((kind.into(), thing.into()));
    }
}

/// Puts hidden `h` back on `list`, unless one with its id is there already. Whether `h` is done
/// with: true unless its value doesn't read as a `T`.
fn put_back<T: DeserializeOwned>(list: &mut Vec<T>, h: &Hidden, id: impl Fn(&T) -> &String) -> bool {
    if list.iter().any(|t| *id(t) == h.thing) {
        return true;
    }
    match serde_json::from_value(h.value.clone()) {
        Ok(t) => {
            list.push(t);
            true
        }
        Err(_) => false,
    }
}

/// Matches every character in `saves` against what a World defines, all in one transaction, and
/// gives what changed for each character that changed.
pub fn match_save(saves: &mut Saves, d: &Defined) -> wanderdelve_saves::Result<Vec<Matched>> {
    let hidden = saves.hidden()?;
    let mut changed = Vec::new();
    let mut writes = Vec::new();
    for id in saves.character_ids()? {
        let Some(mut c) = saves.character(id)? else {
            continue;
        };
        let (hide, unhide, matched) = match_character(&mut c, &hidden, d);
        if !matched.is_empty() {
            writes.push((c, hide, unhide));
            changed.push(matched);
        }
    }
    saves.save_matched(&writes)?;
    Ok(changed)
}
