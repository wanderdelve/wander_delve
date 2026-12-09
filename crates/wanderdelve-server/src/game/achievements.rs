//! Achievements per character (game/achievements.go): event counts go up as what they count
//! happens, and state checks are checked again whenever what they read changes. Earning one keeps
//! when, and shows a toast. Combat and the layer note what happens as deeds, which the game counts
//! once combat's done, where it can see everything a check reads.
//!
//! The game keeps where every character in the save file stands, not only those playing, so the
//! panel's account view and the account-wide achievements read an account's characters at once.

use std::collections::{BTreeMap, HashMap, VecDeque};

use wanderdelve_protocol::messages::{
    AchievementFromServer, AchievementsCaughtUpFromServer, AchievementsFromServer, ServerMessage,
    ShownAchievement,
};
use wanderdelve_protocol::rails::AchievementProgress;
use wanderdelve_protocol::rails::Entry;
use wanderdelve_saves::KeptLetter;
use wanderdelve_world::achievements::Achievement;

use super::Game;
use super::mail::{LIFETIME, after};
use crate::stamps::stamp;

/// How many characters the game checks each tick when they enter with an out-of-date version.
pub const CATCH_UPS_PER_TICK: usize = 2;
/// How many achievements the recent view lists.
pub const RECENT_MOST: usize = 20;
/// How many items a letter holds.
pub const LETTER_ITEMS: usize = 12;

/// Where a character stands with one achievement: its count, the parts of a set it has done, in
/// the order done, and when it was earned, empty until it is.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Achieved {
    pub count: i64,
    pub parts: Vec<String>,
    pub earned: String,
}

impl Achieved {
    fn from_progress(a: &AchievementProgress) -> Achieved {
        Achieved {
            count: a.count,
            parts: a.parts.clone(),
            earned: a.earned_at.clone().unwrap_or_default(),
        }
    }

    fn progress(&self, id: &str) -> AchievementProgress {
        AchievementProgress {
            id: id.into(),
            count: self.count,
            parts: self.parts.clone(),
            earned_at: (!self.earned.is_empty()).then(|| self.earned.clone()),
        }
    }
}

/// Something a player did that achievements count or check.
#[derive(Debug, Clone, PartialEq)]
pub enum Deed {
    /// It shared the kill of a creature, of a classification, rare or not, in a zone.
    Kill {
        id: i64,
        creature: String,
        classification: String,
        rare: bool,
        zone: String,
    },
    /// It handed in a quest.
    Quest(i64, String),
    /// It gathered or made something with a profession, from a kind of node.
    Work {
        id: i64,
        kind: &'static str,
        profession: String,
        node: String,
    },
    /// It earned copper.
    Coin(i64, i64),
    /// What these kinds of achievement read changed.
    Check(i64, &'static [&'static str]),
}

/// Where every character stands with the world's achievements, by character, the deeds waiting to
/// be counted, and the players entering whose version is out of date, to check a few a tick.
#[derive(Default)]
pub struct Achievers {
    pub of: HashMap<i64, BTreeMap<String, Achieved>>,
    pub deeds: Vec<Deed>,
    pub catch_ups: VecDeque<i64>,
}

impl Game {
    /// Takes in where every character the save file keeps stands with the achievements.
    pub fn with_achievements(mut self, all: Vec<(i64, AchievementProgress)>) -> Game {
        let of = &mut self.combat.state.achievers.of;
        for (c, a) in all {
            of.entry(c)
                .or_default()
                .insert(a.id.clone(), Achieved::from_progress(&a));
        }
        self
    }

    /// Reads where a character entering stands, and puts it on the queue of checks when the
    /// achievements changed since it was last checked.
    pub(super) fn start_achievements(
        &mut self,
        id: i64,
        achievements: &[AchievementProgress],
        version: &str,
    ) {
        let mine = achievements
            .iter()
            .map(|a| (a.id.clone(), Achieved::from_progress(a)))
            .collect();
        let a = &mut self.combat.state.achievers;
        a.of.insert(id, mine);
        if version != self.world.achievements.version && !a.catch_ups.contains(&id) {
            a.catch_ups.push_back(id);
        }
    }

    /// Counts and checks what players did, as combat and the layer noted it.
    pub(super) fn count_deeds(&mut self) {
        for deed in std::mem::take(&mut self.combat.state.achievers.deeds) {
            match deed {
                Deed::Kill {
                    id,
                    creature,
                    classification,
                    rare,
                    zone,
                } => {
                    self.count_toward(id, "kill", |a| {
                        let k = a.kill.as_ref().expect("a kill achievement counts kills");
                        let misses = (!k.creature.is_empty() && k.creature != creature)
                            || (!k.classification.is_empty() && k.classification != classification)
                            || (k.rare && !rare)
                            || (!k.zone.is_empty() && k.zone != zone);
                        (i64::from(!misses), None)
                    });
                    self.count_toward(id, "killEach", |a| {
                        let has = a.kill_each.iter().flatten().any(|c| *c == creature);
                        (0, has.then(|| creature.clone()))
                    });
                }
                Deed::Quest(id, quest) => {
                    let zone = self
                        .world
                        .quests
                        .by_id
                        .get(&quest)
                        .map(|q| q.zone.clone())
                        .unwrap_or_default();
                    self.count_toward(id, "quests", |a| {
                        let q = a.quests.as_ref().expect("a quests achievement counts quests");
                        (i64::from(q.zone.is_empty() || q.zone == zone), None)
                    });
                    self.check_achievements(id, false, &["questsDone"]);
                }
                Deed::Work {
                    id,
                    kind,
                    profession,
                    node,
                } => {
                    self.count_toward(id, kind, |a| {
                        let w = if kind == "craft" { &a.craft } else { &a.gather };
                        let w = w.as_ref().expect("a work achievement counts work");
                        (
                            i64::from(w.profession.is_empty() || w.profession == profession),
                            None,
                        )
                    });
                    if kind == "gather" && !node.is_empty() {
                        self.count_toward(id, "gatherEach", |a| {
                            let g = a
                                .gather_each
                                .as_ref()
                                .expect("a gatherEach achievement has nodes");
                            let has = g.profession == profession && g.nodes.contains(&node);
                            (0, has.then(|| node.clone()))
                        });
                    }
                }
                Deed::Coin(id, copper) if copper > 0 => {
                    self.count_toward(id, "coin", |_| (copper.min(1 << 30), None));
                }
                Deed::Coin(..) => {}
                Deed::Check(id, kinds) => {
                    self.check_achievements(id, false, kinds);
                }
            }
        }
    }

    fn achieved(&self, id: i64, achievement: &str) -> Option<&Achieved> {
        self.combat.state.achievers.of.get(&id)?.get(achievement)
    }

    fn achieved_mut(&mut self, id: i64, achievement: &str) -> &mut Achieved {
        let of = self.combat.state.achievers.of.entry(id).or_default();
        of.entry(achievement.into()).or_default()
    }

    /// Whether a character has earned an achievement.
    fn has_earned(&self, id: i64, achievement: &str) -> bool {
        self.achieved(id, achievement)
            .is_some_and(|a| !a.earned.is_empty())
    }

    /// Adds to the achievements of a kind that match a deed, each by how much `matches` says, or
    /// once for a part of a set it names, and grants those it completes.
    fn count_toward(&mut self, id: i64, kind: &str, matches: impl Fn(&Achievement) -> (i64, Option<String>)) {
        if self.player(id).is_none() {
            return;
        }
        let world = self.world.clone();
        for a in world.achievements.of_kind(kind) {
            if self.has_earned(id, &a.id) {
                continue;
            }
            let (add, part) = matches(a);
            if add <= 0 && part.is_none() {
                continue;
            }
            let s = self.achieved_mut(id, &a.id);
            if let Some(part) = part {
                if s.parts.contains(&part) {
                    continue;
                }
                s.parts.push(part);
            }
            s.count += add;
            if self.have(id, a) >= a.goal() {
                self.grant(id, a, false);
                continue;
            }
            self.save_achieved(id, &a.id);
        }
    }

    fn save_achieved(&self, id: i64, achievement: &str) {
        if let (Some(saver), Some(s)) = (self.saver(), self.achieved(id, achievement)) {
            saver.save_achievement(id, s.progress(achievement));
        }
    }

    /// How much of an achievement a player has: its count, the parts of a set it's done or has,
    /// or its level or skill.
    pub(super) fn have(&self, id: i64, a: &Achievement) -> i64 {
        let s = self.achieved(id, &a.id);
        let count_of = |has: &dyn Fn(&str) -> bool| a.need.iter().filter(|n| has(n)).count() as i64;
        if a.counted() {
            return match s {
                None => 0,
                Some(s) if !a.need.is_empty() => s.parts.len() as i64,
                Some(s) => s.count,
            };
        }
        if let Some(l) = &a.level {
            let Some(f) = self.combat.get(id).and_then(|u| u.fighter.as_ref()) else {
                return 0;
            };
            if !l.class.is_empty() && f.class.as_ref().is_none_or(|c| c.id != l.class) {
                return 0;
            }
            if !l.origin.is_empty() && self.played_as(id) != l.origin {
                return 0;
            }
            return f.level;
        }
        if a.explore.is_some() {
            let Some(p) = self.player(id) else { return 0 };
            return count_of(&|l| p.discovered.contains(l));
        }
        if a.quests_done.is_some() {
            let lore = self.combat.lore(id);
            return count_of(&|q| lore.finished(q));
        }
        if let Some(k) = &a.skill {
            return self
                .combat
                .crafter(id)
                .and_then(|c| c.known.get(&k.profession))
                .map_or(0, |k| k.skill);
        }
        if let Some(r) = &a.recipes {
            let Some(k) = self.combat.crafter(id).and_then(|c| c.known.get(&r.profession)) else {
                return 0;
            };
            return count_of(&|r| k.recipes.contains(r));
        }
        if a.achievements.is_some() {
            return count_of(&|n| self.has_earned(id, n));
        }
        0
    }

    /// The origin a player plays as: the one it was made as, or for one made before origins, the
    /// world's first.
    fn played_as(&self, id: i64) -> String {
        let origin = self.player(id).map(|p| p.origin.clone()).unwrap_or_default();
        self.world.made_as(&origin).map(|o| o.id).unwrap_or(origin)
    }

    /// Whether a player meets an achievement it hasn't earned, which only one character can: not
    /// one for the account, or a set with nothing in it.
    fn meets(&self, id: i64, a: &Achievement) -> bool {
        !self.has_earned(id, &a.id) && !a.account_wide() && a.goal() > 0 && self.have(id, a) >= a.goal()
    }

    /// Grants the achievements of these kinds that check state, and that the player now meets,
    /// quietly or with a toast each, and says how many it granted.
    pub(super) fn check_achievements(&mut self, id: i64, quiet: bool, kinds: &[&str]) -> i64 {
        if self.player(id).is_none() {
            return 0;
        }
        let world = self.world.clone();
        let mut n = 0;
        for kind in kinds {
            for a in world.achievements.of_kind(kind) {
                if self.meets(id, a) {
                    n += self.grant(id, a, quiet);
                }
            }
        }
        n
    }

    /// Gives a player an achievement, keeping when, and shows it unless it's quiet, and then the
    /// aggregates that completes. Says how many it granted. A quiet grant's items wait for the
    /// rest of the check, to come in as few letters as hold them.
    fn grant(&mut self, id: i64, a: &Achievement, quiet: bool) -> i64 {
        let now = stamp(self.time());
        self.achieved_mut(id, &a.id).earned = now;
        self.save_achieved(id, &a.id);
        if !quiet {
            self.send(id, &ServerMessage::Achievement(notice(a)));
            self.account_completed(id, &a.id);
            if !a.items.is_empty() {
                self.mail_achievements(id, &[a]);
            }
        }
        1 + self.check_achievements(id, quiet, &["achievements"])
    }

    /// Checks the next few players on the queue still playing.
    pub(super) fn catch_up_achievements(&mut self) {
        let mut done = 0;
        while done < CATCH_UPS_PER_TICK {
            let Some(id) = self.combat.state.achievers.catch_ups.pop_front() else {
                return;
            };
            if self.player(id).is_some() {
                self.catch_up(id);
                done += 1;
            }
        }
    }

    /// Grants a player every achievement it meets and hasn't earned, quietly, says how many in
    /// one line, mails what they give together, and keeps the version it's been checked against.
    pub(super) fn catch_up(&mut self, id: i64) {
        let world = self.world.clone();
        let before: Vec<String> = world
            .achievements
            .list
            .iter()
            .filter(|a| self.has_earned(id, &a.id))
            .map(|a| a.id.clone())
            .collect();
        let mut n = 0;
        for a in &world.achievements.list {
            if self.meets(id, a) {
                n += self.grant(id, a, true);
            }
        }
        let giving: Vec<&Achievement> = world
            .achievements
            .list
            .iter()
            .filter(|a| !a.items.is_empty() && self.has_earned(id, &a.id) && !before.contains(&a.id))
            .collect();
        if !giving.is_empty() {
            self.mail_achievements(id, &giving);
        }
        let version = world.achievements.version.clone();
        if let Some(saver) = self.saver() {
            saver.save_achievements_version(id, version);
        }
        if n > 0 {
            let m = AchievementsCaughtUpFromServer { count: n };
            self.send(id, &ServerMessage::AchievementsCaughtUp(m));
        }
    }

    /// The characters of a player's account, oldest first, itself among them, by id and name; or
    /// only itself, for a character with no account.
    fn account_of(&self, id: i64) -> Vec<(i64, String)> {
        let me = self.person(id);
        if me.user_id == 0 {
            return vec![(id, me.name)];
        }
        let mut out: Vec<(i64, String)> = self
            .social
            .people
            .values()
            .filter(|p| p.user_id == me.user_id)
            .map(|p| (p.id, p.name.clone()))
            .collect();
        out.sort();
        out
    }

    /// Answers the achievements panel (achievements): the world's achievements as they stand for
    /// the player, or for the account view, for every character of its account, and for the
    /// recent view, the latest the account's characters earned, newest first.
    pub(super) fn ask_achievements(&mut self, id: i64, view: &str) {
        let (view, shown) = match view {
            "account" | "recent" => {
                let shown = self.shown_achievements(id, Some(self.account_of(id)));
                (view, if view == "recent" { recent_of(shown) } else { shown })
            }
            _ => ("character", self.shown_achievements(id, None)),
        };
        let title = self.player(id).map(|p| p.title.clone()).unwrap_or_default();
        let m = AchievementsFromServer {
            view: view.into(),
            achievements: shown,
            title,
        };
        self.send(id, &ServerMessage::Achievements(m));
    }

    /// The world's achievements as the panel shows them to a player, merged with its account's
    /// other characters' when it's given them, leaving out hidden ones none of them has earned.
    /// One for the account shows only with them, earned once they've earned all its parts
    /// between them, when the last of those was.
    fn shown_achievements(&self, id: i64, account: Option<Vec<(i64, String)>>) -> Vec<ShownAchievement> {
        let name = self.player(id).map(|p| p.name.clone()).unwrap_or_default();
        let list = &self.world.achievements.list;
        let mut all: HashMap<&str, (ShownAchievement, String)> = HashMap::new();
        for a in list {
            let goal = a.goal();
            let mut shown = ShownAchievement {
                id: a.id.clone(),
                name: a.name.clone(),
                text: a.text.clone(),
                icon: a.icon.clone(),
                category: a.category.clone(),
                title: a.title.clone(),
                have: self.have(id, a).min(goal),
                goal,
                ..ShownAchievement::default()
            };
            let mut earned_at = String::new();
            if let Some(s) = self.achieved(id, &a.id).filter(|s| !s.earned.is_empty()) {
                (earned_at, shown.by) = (s.earned.clone(), name.clone());
            }
            for (other, other_name) in account.iter().flatten().filter(|(o, _)| *o != id) {
                let Some(kept) = self.achieved(*other, &a.id) else {
                    continue;
                };
                if !kept.earned.is_empty() && (earned_at.is_empty() || kept.earned < earned_at) {
                    (earned_at, shown.by) = (kept.earned.clone(), other_name.clone());
                }
                if a.counted() {
                    let have = if a.need.is_empty() {
                        kept.count
                    } else {
                        kept.parts.len() as i64
                    };
                    shown.have = shown.have.max(have.min(goal));
                }
            }
            all.insert(&a.id, (shown, earned_at));
        }
        let mut out = Vec::with_capacity(list.len());
        for a in list {
            let (mut shown, mut earned_at) = all[a.id.as_str()].clone();
            if a.account_wide() {
                if account.is_none() {
                    continue;
                }
                (shown.have, earned_at, shown.by) = (0, String::new(), String::new());
                let mut last = String::new();
                for part in &a.need {
                    let Some((p, at)) = all.get(part.as_str()).filter(|(_, at)| !at.is_empty()) else {
                        continue;
                    };
                    shown.have += 1;
                    if *at > last {
                        (last, shown.by) = (at.clone(), p.by.clone());
                    }
                }
                if shown.have == a.goal() && a.goal() > 0 {
                    earned_at = last;
                }
            }
            if !earned_at.is_empty() {
                (shown.have, shown.earned_at) = (a.goal(), earned_at);
            } else if a.hidden {
                continue;
            }
            if account.is_none() {
                shown.by.clear();
            }
            out.push(shown);
        }
        out
    }

    /// Picks the title of an achievement the player's earned, or with "", none, and shows the
    /// panel again (title).
    pub(super) fn pick_title(&mut self, id: i64, achievement: &str) {
        let has = self
            .world
            .achievements
            .get(achievement)
            .is_some_and(|a| !a.title.is_empty());
        if !achievement.is_empty() && !(has && self.has_earned(id, achievement)) {
            return self.answer(id, "error", "You haven't earned that title.");
        }
        let changed = self.player_mut(id).is_some_and(|mut p| {
            let changed = p.title != achievement;
            p.title = achievement.into();
            changed
        });
        if changed && let Some(saver) = self.saver() {
            saver.save_title(id, achievement.into());
        }
        self.ask_achievements(id, "character");
    }

    /// Sends a player the items achievements it's just earned give, in as few letters as hold
    /// them, from the world's mailFrom. Each letter's key is the achievements' ids, so saving it
    /// again never sends it twice.
    fn mail_achievements(&mut self, id: i64, earned: &[&Achievement]) {
        let entries: Vec<Entry> = earned
            .iter()
            .flat_map(|a| &a.items)
            .map(|it| Entry {
                item: it.item.clone(),
                count: it.amount(),
                ..Entry::default()
            })
            .collect();
        let names: Vec<&str> = earned.iter().map(|a| a.name.as_str()).collect();
        let ids: Vec<&str> = earned.iter().map(|a| a.id.as_str()).collect();
        let (subject, body) = match earned {
            [a] => (
                format!("Achievement: {}", a.name),
                format!("For earning {}.", a.name),
            ),
            _ if names.len() > 5 => (
                "Your achievements".into(),
                format!("For earning {} achievements.", names.len()),
            ),
            _ => (
                "Your achievements".into(),
                format!("For earning {}.", names.join(", ")),
            ),
        };
        let sum = fnv1a(ids.join("\n").as_bytes());
        let now = self.time();
        let from = self.world.achievements.mail_from.clone();
        let mut letters = Vec::new();
        for (n, part) in entries.chunks(LETTER_ITEMS).enumerate() {
            let mail = &mut self.combat.state.mail;
            letters.push(mail.post(KeptLetter {
                key: format!("achievements:{id}:{sum:016x}:{n}"),
                from_name: from.clone(),
                recipient: id,
                subject: subject.clone(),
                body: body.clone(),
                items: part.to_vec(),
                sent_at: stamp(now),
                expires_at: after(now, LIFETIME),
                ..KeptLetter::default()
            }));
            mail.coming.push((now, id));
        }
        if let Some(saver) = self.saver() {
            saver.save_letters(letters, None);
        }
    }

    /// Toasts each account-wide achievement a player's earning `part` just completed: its part
    /// has to be the last of them the account earned, and none of the account's other characters
    /// can have earned that part before it.
    fn account_completed(&mut self, id: i64, part: &str) {
        let world = self.world.clone();
        let wide: Vec<&Achievement> = world
            .achievements
            .of_kind("achievements")
            .filter(|a| a.account_wide() && a.need.iter().any(|n| n == part))
            .collect();
        if wide.is_empty() {
            return;
        }
        let name = self.player(id).map(|p| p.name.clone()).unwrap_or_default();
        let shown: HashMap<String, ShownAchievement> = self
            .shown_achievements(id, Some(self.account_of(id)))
            .into_iter()
            .map(|s| (s.id.clone(), s))
            .collect();
        if shown.get(part).is_none_or(|s| s.by != name) {
            return;
        }
        for a in wide {
            if shown
                .get(&a.id)
                .is_some_and(|s| !s.earned_at.is_empty() && s.by == name)
            {
                self.send(id, &ServerMessage::Achievement(notice(a)));
            }
        }
    }
}

fn notice(a: &Achievement) -> AchievementFromServer {
    AchievementFromServer {
        id: a.id.clone(),
        name: a.name.clone(),
        text: a.text.clone(),
        icon: a.icon.clone(),
    }
}

/// The achievements earned, newest first, up to RECENT_MOST.
fn recent_of(mut shown: Vec<ShownAchievement>) -> Vec<ShownAchievement> {
    shown.retain(|a| !a.earned_at.is_empty());
    shown.sort_by(|a, b| b.earned_at.cmp(&a.earned_at));
    shown.truncate(RECENT_MOST);
    shown
}

/// The 64-bit FNV-1a hash of some bytes.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}
