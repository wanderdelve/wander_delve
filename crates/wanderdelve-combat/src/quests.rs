//! Quests (game/quests.go, questsides.go, questspells.go): an NPC offers the quests it can and
//! takes the ones that are ready, as extra choices on a talk with it; a placed object does the
//! same in a window of its own, and an item in the bags offers what it starts. Combat keeps what
//! each player's on and counts its objectives, and the server keeps them in the save file.
//! `bring` objectives count what's carried, so they store nothing. Handing a quest in pays its
//! experience and money, gives its items and the one chosen, teaches what it teaches and changes
//! standings.

use wanderdelve_protocol::messages::{
    DialogueFromServer, LearnedFromServer, NpcQuest, QuestEntry, QuestFromServer, QuestLogFromServer,
    QuestMail, QuestMap, QuestMapArea, QuestMapSpot, QuestMark, QuestMarksFromServer, QuestMomentFromServer,
    QuestObjective, ReadTextFromServer, ServerMessage, ShownItem,
};
use wanderdelve_rules::combat::{
    CAP_MONEY_PER_XP, item_ability_id, quest_experience, quest_money, quest_share,
};
use wanderdelve_rules::items::Entry;
use wanderdelve_world::factions::{STANDINGS, standing_index};
use wanderdelve_world::quests::{Objective, Quest, QuestItem, QuestObject, QuestPlace, there};

use crate::combat::{Combat, distance};
use crate::loot::coin_words;
use crate::lore::{DAILY_KEY, DONE_KEY, QuestState, Talking, UNTIL_KEY};
use crate::state::CombatState;
use crate::talk::{TALK_LEAVE_FT, TALK_REACH_FT};
use crate::time::{SECOND, Time};
use crate::xp::SHARE_FT;

pub const OFFER: &str = "offer";

/// A readable's look, parchment when it doesn't say.
pub fn look_or(look: &str) -> String {
    if look.is_empty() {
        "parchment".into()
    } else {
        look.into()
    }
}
pub const ACTIVE: &str = "active";
pub const READY: &str = "ready";

/// The most daily quests a character hands in a day.
pub const MAX_DAILIES: usize = 25;

/// How near an object's edge you have to be to use it.
pub const USE_REACH_FT: f64 = 15.0;

/// How near an object's middle, across the ground, a player has to be to use it.
pub fn object_reach(o: &QuestObject) -> f64 {
    USE_REACH_FT + o.edge
}

/// Who a player deals with over quests: an NPC it's talking to, a placed object it's opened, or
/// an item in its bags that starts a quest.
#[derive(Debug, Clone)]
pub enum Side {
    Npc(i64),
    Object(Box<QuestObject>, String),
    Item(String),
}

/// The latest daily reset, at `hour` UTC, at or before `now`, in Unix seconds.
pub fn last_reset(now: Time, hour: u32) -> i64 {
    const DAY: i64 = 24 * 3600;
    let secs = now.0.div_euclid(SECOND);
    let reset = secs.div_euclid(DAY) * DAY + i64::from(hour) * 3600;
    if reset > secs { reset - DAY } else { reset }
}

/// How far a player is from an object's middle, across the ground.
pub fn from_object(at: [f64; 3], o: &QuestObject) -> f64 {
    (at[0] - o.x).hypot(at[2] - o.z)
}

/// Whether a quest could be taken again by one who's had it before.
fn can_repeat(q: &Quest, state: Option<&QuestState>) -> bool {
    state.is_none_or(|s| (q.repeatable || q.daily) && s.completed)
}

impl<S: CombatState> Combat<S> {
    fn unix_now(&self) -> i64 {
        self.now().0.div_euclid(SECOND)
    }

    /// Where a side stands, or None for an item.
    fn place_of(&self, s: &Side) -> Option<QuestPlace> {
        match s {
            Side::Npc(m) => {
                let u = self.units.get(m)?;
                Some(QuestPlace {
                    continent: u.body.continent.clone(),
                    id: u.mob.as_ref()?.placing.id.clone(),
                    object: false,
                })
            }
            Side::Object(o, continent) => Some(QuestPlace {
                continent: continent.clone(),
                id: o.id.clone(),
                object: true,
            }),
            Side::Item(_) => None,
        }
    }

    /// How the protocol names a side: an NPC's id, an object's key, or an item's id.
    fn names(s: &Side) -> (i64, String, String) {
        match s {
            Side::Npc(m) => (*m, String::new(), String::new()),
            Side::Object(o, _) => (0, o.key(), String::new()),
            Side::Item(i) => (0, String::new(), i.clone()),
        }
    }

    /// The quests a side might give or take.
    fn quests_of(&self, s: &Side) -> Vec<Quest> {
        let w = &self.lore.world;
        match self.place_of(s) {
            Some(at) => w.quests.at(&at).cloned().collect(),
            None => match s {
                Side::Item(i) => w
                    .quests
                    .items_start
                    .get(i)
                    .into_iter()
                    .flatten()
                    .filter_map(|id| w.quests.get(id).cloned())
                    .collect(),
                _ => Vec::new(),
            },
        }
    }

    fn at_giver(&self, s: &Side, q: &Quest) -> bool {
        if let Side::Item(i) = s {
            return q.start_item == *i;
        }
        q.given_at().is_some_and(|g| Some(g) == self.place_of(s))
    }

    fn at_turn_in(&self, s: &Side, q: &Quest) -> bool {
        self.place_of(s).is_some_and(|at| q.taken_at() == Some(at))
    }

    /// How many daily quests a player has handed in since the last reset.
    fn dailies_done(&self, id: i64) -> usize {
        let w = &self.lore.world;
        let since = last_reset(self.now(), w.daily_reset);
        self.lore.players.get(&id).map_or(0, |l| {
            l.quests
                .iter()
                .filter(|(q, s)| {
                    w.quests.get(q).is_some_and(|q| q.daily) && s.completed && s.have(DAILY_KEY) >= since
                })
                .count()
        })
    }

    /// Whether a player can take a daily quest today: it hasn't handed it in since the reset,
    /// and hasn't done its most for the day.
    fn daily_open(&self, id: i64, q: &Quest) -> bool {
        let since = last_reset(self.now(), self.lore.world.daily_reset);
        let done_today = self
            .lore
            .players
            .get(&id)
            .and_then(|l| l.quests.get(&q.id))
            .is_some_and(|s| s.have(DAILY_KEY) >= since);
        !done_today && self.dailies_done(id) < MAX_DAILIES
    }

    /// Whether a player can be offered a quest.
    pub(crate) fn can_take(&self, id: i64, q: &Quest) -> bool {
        let lore = self.lore.players.get(&id);
        let state = lore.and_then(|l| l.quests.get(&q.id));
        let Some(f) = self.units.get(&id).and_then(|u| u.fighter.as_ref()) else {
            return false;
        };
        if !can_repeat(q, state) || f.level < q.required_level {
            return false;
        }
        if !q.classes.is_empty() && !f.class.as_ref().is_some_and(|c| q.classes.contains(&c.id)) {
            return false;
        }
        if let Some(need) = &q.requires_profession
            && self.skill_in(id, &need.profession) < need.skill
        {
            return false;
        }
        if let Some(need) = &q.requires_standing
            && !need.holds(self.standing_with(id, &need.faction))
        {
            return false;
        }
        if q.daily && !self.daily_open(id, q) {
            return false;
        }
        let finished = |qid: &str| lore.is_some_and(|l| l.finished(qid));
        if !q.after.iter().all(|a| finished(a)) {
            return false;
        }
        if !q.led_by.is_empty() && !q.led_by.iter().any(|a| finished(a)) {
            return false;
        }
        // Another of its exclusive group in the log or finished closes it off.
        let has = |qid: &str| lore.is_some_and(|l| l.quests.contains_key(qid));
        if q.others.iter().any(|o| has(o)) {
            return false;
        }
        q.breadcrumb_for.is_empty() || !has(&q.breadcrumb_for)
    }

    /// How many of an objective a player has done.
    pub(crate) fn have_of(&self, id: i64, o: &Objective, state: &QuestState) -> i64 {
        if !o.bring.is_empty() {
            return self.bags(id).holding(&o.bring).min(o.need());
        }
        if !o.standing.is_empty() {
            let at = standing_index(&o.at_least);
            return i64::from(at.is_some_and(|at| self.standing_with(id, &o.standing) >= at));
        }
        state.have(&o.key())
    }

    /// Whether every objective of a quest a player is on is met, and it carries what handing it
    /// in costs.
    pub(crate) fn is_ready(&self, id: i64, q: &Quest, state: &QuestState) -> bool {
        !state.failed
            && self.bags(id).gold >= q.cost
            && q.objectives
                .iter()
                .all(|o| self.have_of(id, o, state) >= o.need())
    }

    /// A quest's state for a player with a side, or "" for nothing there.
    fn state_at(&self, id: i64, s: &Side, q: &Quest) -> &'static str {
        let state = self.lore.players.get(&id).and_then(|l| l.quests.get(&q.id));
        if can_repeat(q, state) && self.at_giver(s, q) && self.can_take(id, q) {
            return OFFER;
        }
        let Some(state) = state.filter(|s| !s.completed) else {
            return "";
        };
        if !self.at_turn_in(s, q) {
            ""
        } else if self.is_ready(id, q, state) {
            READY
        } else {
            ACTIVE
        }
    }

    /// What a side has for a player: ready first, then new, then those under way, by name.
    pub(crate) fn quests_at(&self, id: i64, s: &Side) -> Vec<NpcQuest> {
        let mut out: Vec<NpcQuest> = self
            .quests_of(s)
            .iter()
            .filter_map(|q| {
                let state = self.state_at(id, s, q);
                (!state.is_empty()).then(|| NpcQuest {
                    id: q.id.clone(),
                    name: q.name.clone(),
                    state: state.into(),
                })
            })
            .collect();
        let rank = |s: &str| match s {
            READY => 0,
            OFFER => 1,
            _ => 2,
        };
        out.sort_by(|a, b| {
            rank(&a.state)
                .cmp(&rank(&b.state))
                .then_with(|| a.name.cmp(&b.name))
        });
        out
    }

    /// The placed NPCs, in order of id.
    fn placed_npcs(&self) -> Vec<i64> {
        let mut out: Vec<i64> = self
            .mob_order
            .iter()
            .copied()
            .filter(|m| {
                self.mob_of(*m)
                    .is_some_and(|d| d.npc() && !d.placing.id.is_empty())
            })
            .collect();
        out.sort();
        out
    }

    /// Tells a player what each NPC shows over its head for it.
    pub fn send_quest_marks(&mut self, id: i64) {
        if !self.present(id) {
            return;
        }
        let w = self.lore.world.clone();
        let mut marks = Vec::new();
        for m in self.placed_npcs() {
            let at = self.quests_at(id, &Side::Npc(m));
            let Some(first) = at.first() else { continue };
            let mut mark = first.state.clone();
            if w.quests.get(&first.id).is_some_and(|q| q.repeatable || q.daily) && mark != ACTIVE {
                mark = if mark == OFFER { "repeat" } else { "repeatReady" }.into();
            }
            let body = &self.units[&m].body;
            marks.push(QuestMark {
                npc: m,
                mark,
                quests: at,
                continent: body.continent.clone(),
                at: [body.at[0], body.at[2]],
            });
        }
        self.send(id, &ServerMessage::QuestMarks(QuestMarksFromServer { marks }));
    }

    /// How an objective shows: its own text, or what it's aimed at by name.
    pub(crate) fn objective_text(&self, o: &Objective, q: &Quest) -> String {
        if !o.text.is_empty() {
            return o.text.clone();
        }
        let w = &self.lore.world;
        if !o.kill.is_empty()
            && let Some(name) = self.creature_name(&o.kill)
        {
            return format!("{name} slain");
        }
        if !o.bring.is_empty() {
            let (it, known) = self.loot.items.resolve(&entry(&o.bring));
            if known {
                return it.name;
            }
        }
        if !o.talk.is_empty() {
            let (c, npc) = there(&q.continent, &o.talk);
            if let Some(name) = self.npc_name(c, npc) {
                return format!("Speak with {name}");
            }
        }
        if !o.standing.is_empty()
            && let (Some(f), Some(at)) = (w.faction(&o.standing), standing_index(&o.at_least))
        {
            return format!("{} with {}", STANDINGS[at].name, f.name);
        }
        "Objective".into()
    }

    /// The name of a creature, by the mobs placed of it.
    fn creature_name(&self, creature: &str) -> Option<String> {
        self.units.values().find_map(|u| {
            let c = u.mob.as_ref()?.creature.as_ref()?;
            (c.id == creature).then(|| c.name.clone())
        })
    }

    /// The name of a placed NPC, if it's in combat.
    fn npc_name(&self, continent: &str, placed: &str) -> Option<String> {
        self.mob_order.iter().find_map(|m| {
            let u = self.units.get(m)?;
            (u.body.continent == continent && u.mob.as_ref()?.placing.id == placed)
                .then(|| u.body.name.clone())
        })
    }

    /// The name of the NPC that takes a quest, and the type of the object that takes it instead.
    fn taker_name(&self, q: &Quest) -> (String, String) {
        let Some(at) = q.taken_at() else {
            return Default::default();
        };
        if !at.object {
            return (
                self.npc_name(&at.continent, &at.id).unwrap_or_default(),
                String::new(),
            );
        }
        let kind = self
            .lore
            .world
            .object_named(&at.continent, &at.id)
            .map(|o| o.r#type.clone());
        (String::new(), kind.unwrap_or_default())
    }

    fn shown_objectives(&self, id: i64, q: &Quest, state: Option<&QuestState>) -> Vec<QuestObjective> {
        q.objectives
            .iter()
            .map(|o| QuestObjective {
                text: self.objective_text(o, q),
                have: state.map_or(0, |s| self.have_of(id, o, s)),
                need: o.need(),
            })
            .collect()
    }

    /// How many seconds a player has left to hand in a quest, or 0 for one with no limit or
    /// that's failed.
    fn time_left(&self, state: &QuestState) -> f64 {
        let until = state.have(UNTIL_KEY);
        if until == 0 || state.failed {
            return 0.0;
        }
        (until as f64 - self.now().0 as f64 / 1e9).max(0.001)
    }

    /// Where the map shows a quest to a player: the areas of interest of the objectives it hasn't
    /// done, and the spots of the NPCs or objects that give and take it, where they were placed.
    /// An item that starts one has no spot.
    fn quest_map_of(&self, id: i64, q: &Quest, state: &QuestState) -> QuestMap {
        let mut out = QuestMap {
            areas: q
                .objectives
                .iter()
                .filter(|o| !o.map_areas.is_empty() && self.have_of(id, o, state) < o.need())
                .flat_map(|o| &o.map_areas)
                .filter_map(|entry| self.lore.world.map_outline(q, entry))
                .map(|points| QuestMapArea {
                    continent: q.continent.clone(),
                    points: points.iter().map(|p| p.to_vec()).collect(),
                })
                .collect(),
            spots: Vec::new(),
        };
        let mut add = |at: QuestPlace, kind: &str| {
            if at.id.is_empty() {
                return;
            }
            let spot = if at.object {
                self.lore
                    .world
                    .object_named(&at.continent, &at.id)
                    .map(|o| [o.x, o.z])
            } else {
                self.mob_order.iter().find_map(|m| {
                    let u = self.units.get(m)?;
                    let d = u.mob.as_ref()?;
                    (u.body.continent == at.continent && d.placing.id == at.id)
                        .then_some([d.home[0], d.home[2]])
                })
            };
            if let Some(spot) = spot {
                out.spots.push(QuestMapSpot {
                    continent: at.continent.clone(),
                    at: spot.to_vec(),
                    kind: kind.into(),
                });
            }
        };
        if let Some(at) = q.given_at() {
            add(at, "giver");
        }
        if let Some(at) = q.taken_at() {
            add(at, "turnIn");
        }
        out
    }

    /// Sends a player the quests it's on, by name.
    pub fn send_quest_log(&mut self, id: i64) {
        let w = self.lore.world.clone();
        let lore = self.lore(id);
        let mut quests = Vec::new();
        for (qid, state) in &lore.quests {
            let Some(q) = w.quests.get(qid).filter(|_| !state.completed) else {
                continue;
            };
            let (xp, money) = self.quest_pay(id, q);
            let (turn_in, turn_in_object) = self.taker_name(q);
            quests.push(QuestEntry {
                id: q.id.clone(),
                name: q.name.clone(),
                summary: q.text.summary.clone(),
                ready: self.is_ready(id, q, state),
                objectives: self.shown_objectives(id, q, Some(state)),
                cost: q.cost,
                level: q.level,
                text: q.text.offer.clone(),
                turn_in,
                turn_in_object,
                xp,
                money,
                items: self.rewards_shown(id, &q.rewards.items),
                choice: self.rewards_shown(id, &q.rewards.choice),
                mail: self.mail_shown(id, q),
                zone: q.zone.clone(),
                zone_name: q.zone_name.clone(),
                map: self.quest_map_of(id, q, state),
                time_left: self.time_left(state),
                failed: state.failed,
                reputation: self.standing_rewards(q),
            });
        }
        quests.sort_by(|a, b| a.name.cmp(&b.name));
        let finished = lore.quests.keys().filter(|q| lore.finished(q)).cloned().collect();
        self.send(
            id,
            &ServerMessage::QuestLog(QuestLogFromServer { quests, finished }),
        );
        self.send_wanted(id);
    }

    /// Tells a player what's changed, after a quest or its objectives have.
    pub(crate) fn quests_changed(&mut self, id: i64) {
        self.send_quest_log(id);
        self.send_quest_marks(id);
        self.send_quest_objects(id);
    }

    /// Tells a player entering what it's on and what NPCs and objects have for it. The page starts
    /// with none of that, so a player with none hears nothing.
    pub fn greet_quests(&mut self, id: i64) {
        let learned = self
            .units
            .get(&id)
            .and_then(|u| u.fighter.as_ref())
            .is_some_and(|f| !f.learned.is_empty());
        if learned {
            self.send_learned(id);
        }
        if self.lore.players.get(&id).is_some_and(|l| !l.quests.is_empty()) {
            self.send_quest_log(id);
        }
        if self
            .placed_npcs()
            .iter()
            .any(|m| !self.quests_at(id, &Side::Npc(*m)).is_empty())
        {
            self.send_quest_marks(id);
        }
        let continent = self
            .units
            .get(&id)
            .map(|u| u.body.continent.clone())
            .unwrap_or_default();
        if !self.usable_objects(id).is_empty()
            || !self.pooled_objects(id).is_empty()
            || !self.objects_with_quests(id, &continent).is_empty()
        {
            self.send_quest_objects(id);
        }
        if self.crafter(id).is_some_and(|c| !c.known.is_empty()) {
            self.send_professions(id);
        }
        self.send_nodes(id);
    }

    /// Adds to a player's objectives that `matches` says count, saving and telling it what
    /// changed.
    pub(crate) fn credit(&mut self, id: i64, matches: &mut dyn FnMut(&Self, &Quest, &Objective) -> bool) {
        let w = self.lore.world.clone();
        let mut changed = false;
        let ids: Vec<String> = self.lore(id).quests.keys().cloned().collect();
        for qid in ids {
            let Some(q) = w.quests.get(&qid) else { continue };
            let Some(state) = self
                .lore
                .players
                .get(&id)
                .and_then(|l| l.quests.get(&qid))
                .cloned()
            else {
                continue;
            };
            if !state.open() {
                continue;
            }
            let before = self.is_ready(id, q, &state);
            let mut touched = false;
            for o in &q.objectives {
                let key = o.key();
                let have = self.lore(id).quests[&qid].have(&key);
                if !o.bring.is_empty() || have >= o.need() || !matches(self, q, o) {
                    continue;
                }
                let st = self.lore_mut(id).quests.get_mut(&qid).unwrap();
                *st.have.entry(key).or_default() += 1;
                touched = true;
                let said = format!("{}: {}/{}", self.objective_text(o, q), have + 1, o.need());
                self.answer(id, "status", &said);
                if !o.done_text.is_empty() && have + 1 >= o.need() {
                    let m = QuestMomentFromServer {
                        quest: qid.clone(),
                        name: q.name.clone(),
                        text: o.done_text.clone(),
                    };
                    self.send(id, &ServerMessage::QuestMoment(m));
                }
            }
            if !touched {
                continue;
            }
            changed = true;
            self.save_quest(id, &qid);
            let state = self.lore(id).quests[&qid].clone();
            if !before && self.is_ready(id, q, &state) {
                self.answer(id, "status", &format!("{} is ready to hand in.", q.name));
            }
        }
        if changed {
            self.quests_changed(id);
        }
    }

    /// Fails the quests players are on whose time has run out, as combat ticks.
    pub fn fail_late_quests(&mut self) {
        let now = self.unix_now();
        let w = self.lore.world.clone();
        for id in self.player_ids() {
            let late: Vec<String> = self
                .lore(id)
                .quests
                .iter()
                .filter(|(q, s)| {
                    w.quests.get(q).is_some()
                        && s.open()
                        && s.have(UNTIL_KEY) != 0
                        && now >= s.have(UNTIL_KEY)
                })
                .map(|(q, _)| q.clone())
                .collect();
            for qid in &late {
                self.lore_mut(id).quests.get_mut(qid).unwrap().failed = true;
                self.save_quest(id, qid);
                let said = format!("Quest failed: {} (out of time)", w.quests.get(qid).unwrap().name);
                self.answer(id, "error", &said);
            }
            if !late.is_empty() {
                self.quests_changed(id);
            }
        }
    }

    /// Fails the quests a player's on that dying fails.
    pub(crate) fn fail_quests_on_death(&mut self, id: i64) {
        let w = self.lore.world.clone();
        let failing: Vec<String> = self
            .lore(id)
            .quests
            .iter()
            .filter(|(q, s)| s.open() && w.quests.get(q).is_some_and(|q| q.fail_on_death))
            .map(|(q, _)| q.clone())
            .collect();
        for qid in &failing {
            self.lore_mut(id).quests.get_mut(qid).unwrap().failed = true;
            self.save_quest(id, qid);
            let said = format!("Quest failed: {}", w.quests.get(qid).unwrap().name);
            self.answer(id, "error", &said);
        }
        if !failing.is_empty() {
            self.quests_changed(id);
        }
    }

    /// Whether a place on a continent is in an area there, or there's no area to be in.
    pub(crate) fn in_area(&self, continent: &str, r: &str, at: [f64; 3]) -> bool {
        if r.is_empty() {
            return true;
        }
        let (c, id) = there(continent, r);
        c == continent && self.lore.world.area(c, id).is_some_and(|a| a.holds(at[0], at[2]))
    }

    /// Whether a mob comes from an area: where it was placed is in it, wherever it's been led
    /// since, or there's no area. A mob that wasn't placed, a summon, is from where it is.
    pub(crate) fn came_from(&self, m: i64, r: &str) -> bool {
        let Some(u) = self.units.get(&m) else { return false };
        let at = match u.mob.as_ref() {
            Some(d) if !d.placing.id.is_empty() => d.placing.at.0,
            _ => u.body.at,
        };
        self.in_area(&u.body.continent, r, at)
    }

    /// Counts a mob's death for those who share it, and changes their standing as its kill
    /// does.
    pub(crate) fn credit_quest_kill(&mut self, m: i64, by: &[i64]) {
        let Some(creature) = self
            .mob_of(m)
            .and_then(|d| d.creature.as_ref())
            .map(|c| c.id.clone())
        else {
            return;
        };
        for &id in by {
            if !self.present(id) || self.lore.players.get(&id).is_none_or(|l| l.quests.is_empty()) {
                continue;
            }
            self.credit(id, &mut |cm, _, o| o.kill == creature && cm.came_from(m, &o.area));
        }
    }

    /// Counts talking to an NPC.
    pub(crate) fn credit_talk(&mut self, id: i64, npc: i64) {
        let Some(u) = self.units.get(&npc) else { return };
        let continent = u.body.continent.clone();
        let placed = u.mob.as_ref().map(|d| d.placing.id.clone()).unwrap_or_default();
        self.credit(id, &mut |_, q, o| {
            !o.talk.is_empty() && there(&q.continent, &o.talk) == (continent.as_str(), placed.as_str())
        });
    }

    /// Counts being in the areas `reach` objectives name, as a player moves.
    pub fn credit_reach(&mut self, id: i64) {
        let w = self.lore.world.clone();
        let wanted = self.lore.players.get(&id).is_some_and(|l| {
            l.quests.iter().any(|(qid, s)| {
                s.open()
                    && w.quests.get(qid).is_some_and(|q| {
                        q.objectives
                            .iter()
                            .any(|o| !o.reach.is_empty() && s.have(&o.key()) < o.need())
                    })
            })
        });
        let Some(p) = self.units.get(&id).filter(|_| wanted) else {
            return;
        };
        let (continent, at) = (p.body.continent.clone(), p.body.at);
        self.credit(id, &mut |cm, q, o| {
            if o.reach.is_empty() {
                return false;
            }
            let (c, a) = there(&q.continent, &o.reach);
            c == continent && cm.lore.world.area(c, a).is_some_and(|a| a.holds(at[0], at[2]))
        });
    }

    /// Updates what's shown when the bags or money change, since `bring` objectives count the
    /// one and a quest's cost needs the other.
    pub(crate) fn quest_bags_changed(&mut self, id: i64) {
        let w = self.lore.world.clone();
        let touched = self.lore.players.get(&id).is_some_and(|l| {
            l.quests.iter().any(|(qid, s)| {
                !s.completed
                    && w.quests.get(qid).is_some_and(|q| {
                        q.cost > 0
                            || q.objectives
                                .iter()
                                .any(|o| !o.bring.is_empty() || !o.act.is_empty())
                    })
            })
        });
        if touched {
            self.quests_changed(id);
        }
    }

    /// The experience and copper a quest pays a player: from the quest's level unless set,
    /// times its scale, and the experience less for one well over the quest's level. A quest
    /// that costs money pays none unless it's set. At the level cap the experience comes as
    /// money instead.
    pub(crate) fn quest_pay(&self, id: i64, q: &Quest) -> (i64, i64) {
        let scaled = |set: Option<i64>, worked: i64, scale: f64| match set {
            Some(n) => n as f64,
            None if scale > 0.0 => worked as f64 * scale,
            None => worked as f64,
        };
        let r = &q.rewards;
        let full = scaled(r.xp, quest_experience(q.level), r.xp_scale);
        let worked = if q.cost > 0 { 0 } else { quest_money(q.level) };
        let money = scaled(r.money, worked, r.money_scale);
        let more_xp = 1.0 + self.party_share_of(id, "questXp");
        let more_money = 1.0 + self.share_of(id, "questGold");
        let level = self
            .units
            .get(&id)
            .and_then(|u| u.fighter.as_ref())
            .map_or(1, |f| f.level);
        if level >= self.state.level_cap() {
            return (0, ((money + full * CAP_MONEY_PER_XP) * more_money).round() as i64);
        }
        (
            (full * quest_share(level, q.level) * more_xp).round() as i64,
            (money * more_money).round() as i64,
        )
    }

    /// The most of a share stat the player or any of its party holds who's alive and near
    /// enough to share a kill with it.
    fn party_share_of(&self, id: i64, stat: &str) -> f64 {
        let mut best = self.share_of(id, stat);
        let Some(p) = self.units.get(&id) else { return best };
        for q in self.state.party_of(id) {
            if let Some(u) = self.units.get(&q).filter(|u| u.player && q != id)
                && u.health > 0.0
                && u.body.continent == p.body.continent
                && distance(u.body.at, p.body.at) <= SHARE_FT
            {
                best = best.max(self.share_of(q, stat));
            }
        }
        best
    }

    /// What a quest sends by mail as it's handed in.
    fn mail_shown(&self, id: i64, q: &Quest) -> Option<QuestMail> {
        let m = q.rewards.mail.as_ref()?;
        Some(QuestMail {
            from: m.from.clone(),
            money: m.money,
            items: self.rewards_shown(id, &m.items),
            delay: m.delay,
        })
    }

    /// A quest's list of reward items, each as its bags would show it.
    fn rewards_shown(&self, id: i64, list: &[QuestItem]) -> Vec<ShownItem> {
        let mut out = Vec::new();
        for r in list {
            let e = Entry {
                item: r.item.clone(),
                count: r.amount(),
                ..Entry::default()
            };
            if self.loot.items.resolve(&e).1 {
                let at = format!("reward:{}", out.len());
                out.push(self.shown_item(id, &at, &e));
            }
        }
        out
    }

    /// Shows a player a quest, as a side speaks of it in its state there.
    fn send_quest(&mut self, id: i64, s: &Side, q: &Quest, state: &str) {
        let text = match state {
            ACTIVE => &q.text.waiting,
            READY => &q.text.done,
            _ => &q.text.offer,
        };
        let (xp, money) = self.quest_pay(id, q);
        let (npc, object, item) = Self::names(s);
        let progress = self
            .lore
            .players
            .get(&id)
            .and_then(|l| l.quests.get(&q.id))
            .cloned();
        let m = QuestFromServer {
            npc,
            object,
            item,
            id: q.id.clone(),
            name: q.name.clone(),
            state: state.into(),
            text: text.clone(),
            summary: q.text.summary.clone(),
            objectives: self.shown_objectives(id, q, progress.as_ref()),
            cost: q.cost,
            xp,
            money,
            items: self.rewards_shown(id, &q.rewards.items),
            choice: self.rewards_shown(id, &q.rewards.choice),
            mail: self.mail_shown(id, q),
            reputation: self.standing_rewards(q),
        };
        self.send(id, &ServerMessage::Quest(m));
    }

    /// Who a player names in a quest message, if the dealings can go on, and the quest.
    fn dealing_with(
        &mut self,
        id: i64,
        npc: i64,
        object: &str,
        item: &str,
        quest: &str,
    ) -> Option<(Side, Quest)> {
        let q = self.lore.world.quests.get(quest)?.clone();
        if !self.present(id) {
            return None;
        }
        if !item.is_empty() {
            let ok = !self.fallen(id) && self.bags(id).holding(item) > 0 && q.start_item == item;
            return ok.then(|| (Side::Item(item.to_string()), q));
        }
        let talk = self.lore(id).talk;
        if !object.is_empty() {
            let t = talk?;
            let o = t.object.filter(|o| o.key() == object)?;
            return (!self.object_talk_over(id)).then_some((Side::Object(Box::new(o), t.continent), q));
        }
        let t = talk.filter(|t| t.npc == npc && !t.shopping)?;
        let continent = self.units.get(&id)?.body.continent.clone();
        self.mob(t.npc, &continent)?;
        (!self.talk_over(id, npc)).then_some((Side::Npc(npc), q))
    }

    /// Shows a quest of the side a player's dealing with (questOpen).
    pub fn quest_open(&mut self, id: i64, npc: i64, object: &str, item: &str, quest: &str) {
        if let Some((s, q)) = self.dealing_with(id, npc, object, item, quest) {
            let state = self.state_at(id, &s, &q);
            if !state.is_empty() {
                self.send_quest(id, &s, &q, state);
            }
            return;
        }
        // An item that starts quests says why it can't when there's none to take (readItem).
        if !item.is_empty() && npc == 0 && object.is_empty() {
            self.read_item(id, item);
        }
    }

    /// Opens the quest an item starts, or says why it can't (readItem).
    /// Shows a player an item's text from its bags (readText), with the quest it starts when it
    /// can take that now, and keeps that it's read it.
    pub(crate) fn read_item_text(&mut self, id: i64, item: &str, it: &wanderdelve_rules::items::Item) {
        let readable = format!("item:{item}");
        self.state.note_read(id, &readable);
        let s = Side::Item(item.to_string());
        let quest = self
            .quests_of(&s)
            .into_iter()
            .find(|q| self.state_at(id, &s, q) == OFFER)
            .map(|q| q.id)
            .unwrap_or_default();
        let m = ReadTextFromServer {
            readable,
            item: item.into(),
            name: it.name.clone(),
            text: it.text.clone(),
            look: look_or(&it.look),
            quest,
            ..ReadTextFromServer::default()
        };
        self.send(id, &ServerMessage::ReadText(m));
    }

    /// The quest a placed object a player reads offers it now, if any, and the object's key: it
    /// deals with the object then, so Accept takes the quest as the quest window's would.
    pub fn object_offer(&mut self, id: i64, continent: &str, object: &str) -> Option<(String, String)> {
        let w = self.lore.world.clone();
        let o = w.object_named(continent, object)?.clone();
        let s = Side::Object(Box::new(o.clone()), continent.to_string());
        let q = self
            .quests_of(&s)
            .into_iter()
            .find(|q| self.state_at(id, &s, q) == OFFER)?;
        if self.lore(id).talk.is_some() {
            self.end_talk(id);
        }
        let key = o.key();
        self.lore_mut(id).talk = Some(Talking {
            object: Some(o),
            continent: continent.into(),
            ..Talking::default()
        });
        Some((q.id, key))
    }

    pub(crate) fn read_item(&mut self, id: i64, item: &str) {
        let s = Side::Item(item.to_string());
        let quests = self.quests_of(&s);
        if let Some(q) = quests.iter().find(|q| self.state_at(id, &s, q) == OFFER) {
            let q = q.clone();
            self.send_quest(id, &s, &q, OFFER);
            return;
        }
        let lore = self.lore(id);
        let why = if quests.iter().any(|q| lore.in_log(&q.id)) {
            "You're already on that quest."
        } else if quests.iter().any(|q| lore.finished(&q.id)) {
            "You've already done that quest."
        } else {
            "You can't take that quest yet."
        };
        self.answer(id, "error", why);
    }

    /// Takes a quest from the side a player's dealing with (questAccept). What the quest hands
    /// over has to fit, or it isn't taken. An item that starts it is used up, unless the quest
    /// has you bring it.
    pub fn quest_accept(&mut self, id: i64, npc: i64, object: &str, item: &str, quest: &str) {
        let Some((s, q)) = self.dealing_with(id, npc, object, item, quest) else {
            return;
        };
        if self.state_at(id, &s, &q) != OFFER {
            return;
        }
        for (k, given) in q.given.iter().enumerate() {
            if self.give(id, &entry(&given.item), given.amount()).is_err() {
                let b = self.loot.bags.entry(id).or_default();
                for back in &q.given[..k] {
                    b.take_item(&back.item, back.amount());
                }
                self.bags_changed(id);
                self.answer(id, "error", "You don't have room for what comes with that quest.");
                return;
            }
        }
        let mut state = QuestState::default();
        if self.lore(id).finished(&q.id) {
            state.have.insert(DONE_KEY.into(), 1);
        }
        if q.time_limit > 0.0 {
            let until = (self.now().0 as f64 / 1e9 + q.time_limit).round() as i64;
            state.have.insert(UNTIL_KEY.into(), until);
        }
        self.lore_mut(id).quests.insert(q.id.clone(), state);
        self.save_quest(id, &q.id);
        if let Side::Item(i) = &s
            && !q.objectives.iter().any(|o| o.bring == *i)
        {
            self.loot.bags.entry(id).or_default().take_item(i, 1);
            self.bags_changed(id);
        }
        self.answer(id, "status", &format!("Quest accepted: {}", q.name));
        for flag in &q.flags.accept {
            self.set_flag(id, flag, true);
        }
        self.quests_changed(id);
        self.credit_reach(id);
        self.say_again(id, &s);
    }

    /// Gives up a quest (questAbandon), taking back what it handed over.
    pub fn quest_abandon(&mut self, id: i64, quest: &str) {
        let lore = self.lore(id);
        let Some(state) = lore
            .quests
            .get(quest)
            .filter(|s| !s.completed && self.present(id))
        else {
            return;
        };
        if state.have(DONE_KEY) > 0 {
            let done = QuestState {
                completed: true,
                ..QuestState::default()
            };
            self.lore_mut(id).quests.insert(quest.to_string(), done);
            self.save_quest(id, quest);
        } else {
            self.lore_mut(id).quests.remove(quest);
            self.state.save_quest(id, quest, None);
        }
        let mut name = quest.to_string();
        if let Some(q) = self.lore.world.quests.get(quest).cloned() {
            name = q.name.clone();
            let b = self.loot.bags.entry(id).or_default();
            let took: i64 = q.given.iter().map(|g| b.take_item(&g.item, g.amount())).sum();
            if took > 0 {
                self.bags_changed(id);
            }
            self.take_sources(id, &q);
        }
        self.answer(id, "status", &format!("Quest abandoned: {name}"));
        self.quests_changed(id);
        if self.lore(id).talk.is_some_and(|t| t.object.is_some()) && !self.object_talk_over(id) {
            self.say_object(id);
        }
    }

    /// Takes away a quest's source items, as it ends.
    pub(crate) fn take_sources(&mut self, id: i64, q: &Quest) {
        let b = self.loot.bags.entry(id).or_default();
        let mut took = 0;
        for s in &q.source_items {
            let n = b.holding(&s.item);
            took += b.take_item(&s.item, n);
        }
        if took > 0 {
            self.bags_changed(id);
        }
    }

    /// Hands in a finished quest to the side a player's dealing with (questHandIn), taking what
    /// it needed brought and paying its rewards, with `choice` the one picked. The items have to
    /// fit, or it isn't handed in. Its next quest follows, if the same side gives it.
    pub fn quest_hand_in(&mut self, id: i64, npc: i64, object: &str, quest: &str, choice: i64) {
        let Some((s, q)) = self.dealing_with(id, npc, object, "", quest) else {
            return;
        };
        if self.state_at(id, &s, &q) != READY {
            return;
        }
        let mut given = q.rewards.items.clone();
        if !q.rewards.choice.is_empty() {
            let Some(c) = usize::try_from(choice).ok().and_then(|c| q.rewards.choice.get(c)) else {
                self.answer(id, "error", "Choose a reward first.");
                return;
            };
            given.push(c.clone());
        }
        let mut brought = Vec::new();
        for o in q.objectives.iter().filter(|o| !o.bring.is_empty()) {
            let n = self
                .loot
                .bags
                .entry(id)
                .or_default()
                .take_item(&o.bring, o.need());
            brought.push((o.bring.clone(), n));
        }
        for (k, reward) in given.iter().enumerate() {
            if self.give(id, &entry(&reward.item), reward.amount()).is_err() {
                let b = self.loot.bags.entry(id).or_default();
                for back in &given[..k] {
                    b.take_item(&back.item, back.amount());
                }
                for (item, n) in brought.iter().filter(|(_, n)| *n > 0) {
                    let _ = self.give(id, &entry(item), *n); // fits: it was just taken
                }
                self.bags_changed(id);
                self.answer(id, "error", "You don't have room for the rewards.");
                return;
            }
        }
        self.take_sources(id, &q);
        let (xp, copper) = self.quest_pay(id, &q);
        let mut done = QuestState {
            completed: true,
            ..QuestState::default()
        };
        if q.daily {
            done.have.insert(DAILY_KEY.into(), self.unix_now());
        }
        self.lore_mut(id).quests.insert(q.id.clone(), done);
        if q.daily && self.dailies_done(id) >= MAX_DAILIES {
            let said = format!("You've done the most daily quests you can today, {MAX_DAILIES}.");
            self.answer(id, "status", &said);
        }
        self.save_quest(id, &q.id);
        if !brought.is_empty() && given.is_empty() {
            self.bags_changed(id);
        }
        self.answer(id, "status", &format!("Quest completed: {}", q.name));
        if q.cost > 0 {
            self.add_gold(id, -q.cost);
            self.answer(id, "status", &format!("You pay {}.", coin_words(q.cost)));
        }
        if copper > 0 {
            self.add_gold(id, copper);
            self.answer(id, "status", &format!("You receive {}.", coin_words(copper)));
        }
        let classed = self.units.get(&id).and_then(|u| u.class()).is_some();
        if xp > 0 && classed {
            self.gain_xp(id, xp, 0);
        }
        self.teach(id, &q);
        self.cast_reward(id, &q);
        if let Some(m) = &q.rewards.mail {
            self.state.mail_reward(id, m);
            if m.delay > 0 {
                self.answer(id, "status", &format!("{} will send you a letter.", m.from));
            }
        }
        self.change_standings(id, &q.rewards.reputation);
        for flag in &q.flags.finish {
            self.set_flag(id, flag, true);
        }
        self.state.quest_done(id, &q.id);
        self.quests_changed(id);
        if let Some(next) = self.lore.world.quests.get(&q.next).cloned()
            && self.state_at(id, &s, &next) == OFFER
        {
            self.send_quest(id, &s, &next, OFFER);
            return;
        }
        self.say_again(id, &s);
    }

    /// Works out the byQuest abilities a player knows: those its finished quests have taught it,
    /// and those no quest teaches.
    pub(crate) fn relearn(&mut self, id: i64) {
        let w = self.lore.world.clone();
        let lore = self.lore(id);
        let mut learned = std::collections::BTreeSet::new();
        let mut taught = std::collections::BTreeSet::new();
        for (qid, q) in &w.quests.by_id {
            if q.rewards.teach.is_empty() {
                continue;
            }
            taught.insert(q.rewards.teach.clone());
            if lore.finished(qid) {
                learned.insert(q.rewards.teach.clone());
            }
        }
        let Some(f) = self.units.get_mut(&id).and_then(|u| u.fighter.as_mut()) else {
            return;
        };
        if let Some(c) = &f.class {
            for a in c
                .abilities
                .iter()
                .filter(|a| a.by_quest && !taught.contains(&a.id))
            {
                learned.insert(a.id.clone());
            }
        }
        f.learned = learned;
    }

    /// Tells a player the byQuest abilities it knows.
    pub fn send_learned(&mut self, id: i64) {
        let abilities = self
            .units
            .get(&id)
            .and_then(|u| u.fighter.as_ref())
            .map(|f| f.learned.iter().cloned().collect())
            .unwrap_or_default();
        self.send(id, &ServerMessage::Learned(LearnedFromServer { abilities }));
    }

    /// Gives a player the ability a quest it's just handed in teaches.
    fn teach(&mut self, id: i64, q: &Quest) {
        let a = &q.rewards.teach;
        let Some(f) = self.units.get(&id).and_then(|u| u.fighter.as_ref()) else {
            return;
        };
        if a.is_empty() || f.learned.contains(a) {
            return;
        }
        let name = f
            .class
            .as_ref()
            .and_then(|c| c.ability(a))
            .map(|a| a.name.clone());
        self.relearn(id);
        self.send_learned(id);
        if let Some(name) = name {
            self.answer(id, "status", &format!("You learn {name}."));
        }
    }

    /// Casts the use of the item a quest's `cast` names on the player handing it in, at once and
    /// whatever it costs.
    fn cast_reward(&mut self, id: i64, q: &Quest) {
        if q.rewards.cast.is_empty() {
            return;
        }
        let a = self
            .units
            .get(&id)
            .and_then(|u| u.class())
            .and_then(|c| c.ability(&item_ability_id(&q.rewards.cast)).cloned());
        if let Some(a) = a {
            self.release_now(id, std::sync::Arc::new(a), id);
        }
    }

    /// Lets an ability go at once on a target, whatever it costs.
    fn release_now(&mut self, id: i64, a: std::sync::Arc<wanderdelve_rules::combat::Ability>, target: i64) {
        let now = self.now();
        let mut c = crate::unit::Casting::new(a, target, None);
        c.release = now;
        c.ends = now;
        let key = self.keep_cast(c);
        self.release(id, key, now);
    }

    /// Shows a player what's left with the object it's dealing with, after it's taken or handed
    /// in a quest. Play shows an NPC's from its marks, and an item has nothing more to say.
    fn say_again(&mut self, id: i64, s: &Side) {
        if matches!(s, Side::Object(..)) {
            self.say_object(id);
        }
    }

    /// The placed object with a key on a player's continent that gives or takes quests.
    pub(crate) fn quest_object_at(&self, id: i64, key: &str) -> Option<(QuestObject, String)> {
        let continent = self.units.get(&id)?.body.continent.clone();
        let w = &self.lore.world;
        let o = w.objects.get(&continent)?.iter().find(|o| {
            let place = QuestPlace {
                continent: continent.clone(),
                id: o.id.clone(),
                object: true,
            };
            o.key() == key
                && !o.id.is_empty()
                && w.quests.at(&place).next().is_some()
                && self.object_there(id, &o.id, [o.x, o.z])
        })?;
        Some((o.clone(), continent))
    }

    /// Opens a placed object's quests to a player, as a talk with no NPC (openObject).
    pub fn open_object(&mut self, id: i64, key: &str) -> bool {
        let Some((o, continent)) = self.quest_object_at(id, key) else {
            return false;
        };
        let Some(at) = self.units.get(&id).map(|u| u.body.at) else {
            return false;
        };
        if from_object(at, &o) > object_reach(&o) {
            self.answer(id, "error", "You're too far away.");
            return true;
        }
        if self.lore(id).talk.is_some() {
            self.end_talk(id);
        }
        self.lore_mut(id).talk = Some(Talking {
            object: Some(o),
            continent,
            ..Talking::default()
        });
        self.say_object(id);
        true
    }

    /// Sends a player the quests the object it's dealing with has for it.
    fn say_object(&mut self, id: i64) {
        let Some(t) = self.lore(id).talk else { return };
        let Some(o) = t.object else { return };
        let s = Side::Object(Box::new(o.clone()), t.continent);
        let m = DialogueFromServer {
            npc: 0,
            object: o.key(),
            text: String::new(),
            choices: Vec::new(),
            quests: self.quests_at(id, &s),
        };
        self.send(id, &ServerMessage::Dialogue(m));
    }

    /// Whether a player's dealings with an object can't go on: it walked off or fell, or went to
    /// another continent.
    pub(crate) fn object_talk_over(&self, id: i64) -> bool {
        let Some(t) = self.lore.players.get(&id).and_then(|l| l.talk.as_ref()) else {
            return true;
        };
        let (Some(o), Some(p)) = (&t.object, self.units.get(&id)) else {
            return true;
        };
        self.fallen(id)
            || t.continent != p.body.continent
            || from_object(p.body.at, o) > object_reach(o) + TALK_LEAVE_FT - TALK_REACH_FT
    }
}

fn entry(item: &str) -> Entry {
    Entry {
        item: item.to_string(),
        ..Entry::default()
    }
}
