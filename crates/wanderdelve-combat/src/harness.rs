//! What the tests drive combat with, as the Go tests drive a hub: a state that keeps what each
//! player hears, a clock moved by hand, and dice that come up as told.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use wanderdelve_nav::NavGround;
use wanderdelve_protocol::messages::{Move, MovedFromServer, ServerMessage};
use wanderdelve_rules::combat::{Class, LevelCurve, level_health};

use crate::fighter::Entering;
use crate::state::{CombatState, Seen};
use crate::time::{Time, seconds};
use crate::unit::Use;
use crate::{Combat, Creature, Held, Mind, Placed, StatusKey};
use wanderdelve_world::{Levels, Spot};

/// The state the tests run combat on: it keeps what each player hears, in order.
#[derive(Default)]
pub struct Recorder {
    /// Each player's continent, for who's near enough to hear.
    pub players: BTreeMap<i64, String>,
    pub heard: BTreeMap<i64, Vec<Value>>,
    pub grounds: BTreeMap<String, Arc<dyn NavGround>>,
    /// The graveyards on every continent, as a world's graveyards are.
    pub graveyards: Vec<crate::death::Graveyard>,
    /// Each arrival asked for, its continent, place and spread, in order; each lands on its place.
    pub arrivals: Vec<(String, [f64; 3], f64)>,
    /// Each ghost's body shown (false) or taken away (true), in order.
    pub bodies: Vec<(i64, bool)>,
    /// Each player's death as the state was last told it.
    pub deaths: BTreeMap<i64, crate::death::Death>,
    /// Those who lay dead, as the state heard.
    pub fell: Vec<i64>,
    /// When each player last opened each lootable object, by its looted key.
    pub looted: BTreeMap<(i64, String), Time>,
    /// The lootable objects no one may open, as a quest's gate has them.
    pub closed: BTreeSet<String>,
    /// Each lootable object with text read: the player, the object, and whether it was shown.
    pub reads: Vec<(i64, String, bool)>,
    /// Each player's level and experience as last kept.
    pub progress: BTreeMap<i64, crate::xp::SavedProgress>,
    /// Those resting in a rest area.
    pub resting: BTreeSet<i64>,
    /// Those in a copy of a dungeon for one.
    pub solo: BTreeSet<i64>,
    /// The world's level cap, when it sets one.
    pub level_cap: Option<i64>,
    /// Each mob that came back: where it is, and where it fell.
    pub came_back: Vec<(i64, [f64; 3], [f64; 3])>,
    pub debugging: BTreeSet<i64>,
    pub killed: Vec<(i64, Vec<i64>)>,
    /// Each quest kept for a player, None when it was forgotten.
    pub quests_saved: Vec<(i64, String, Option<wanderdelve_protocol::rails::QuestProgress>)>,
    /// Each standing kept for a player.
    pub standings_saved: Vec<(i64, wanderdelve_protocol::rails::Standing)>,
    pub flags_saved: Vec<(i64, String, bool)>,
    pub professions_saved: Vec<(i64, String, Option<crate::professions::Known>)>,
    pub relocated: Vec<(i64, [f64; 3])>,
    /// Each player's speed and swimming speed, as shares of plain, as its motion would hold them.
    pub speeds: BTreeMap<i64, (f64, f64)>,
    /// Every message told of a unit, as a layer hands them to the combat log.
    pub told: Vec<Vec<u8>>,
    /// The parties, each its players' ids.
    pub parties: Vec<Vec<i64>>,
    /// The parties' loot rule and threshold.
    pub loot_rule: (String, String),
    /// The last mob id given out, counting down from well below the placed mobs'.
    pub last_mob_id: i64,
    /// Summons shown, each with its summoner, and those taken away.
    pub appeared: Vec<(i64, i64)>,
    pub vanished: Vec<i64>,
    /// How many times what a player wears or carries changed.
    pub carried: usize,
}

impl Recorder {
    fn hear(&mut self, player: i64, m: &ServerMessage) {
        let v = serde_json::to_value(m).expect("a message encodes");
        self.heard.entry(player).or_default().push(v);
    }
}

impl CombatState for Recorder {
    fn tell_of(&mut self, about: &Seen, m: &ServerMessage) {
        self.told.push(serde_json::to_vec(m).expect("a message encodes"));
        if about.player {
            self.hear(about.id, m);
        }
        let near: Vec<i64> = self
            .players
            .iter()
            .filter(|(id, c)| **id != about.id && c.as_str() == about.continent)
            .map(|(id, _)| *id)
            .collect();
        for o in near {
            self.hear(o, m);
        }
    }

    fn tell_continent(&mut self, continent: &str, m: &ServerMessage) {
        let on: Vec<i64> = self
            .players
            .iter()
            .filter(|(_, c)| c.as_str() == continent)
            .map(|(id, _)| *id)
            .collect();
        for o in on {
            self.hear(o, m);
        }
    }

    fn send(&mut self, player: i64, m: &ServerMessage) {
        self.hear(player, m);
    }

    fn carried_changed(&mut self, _id: i64) {
        self.carried += 1;
    }

    fn debugs(&self, player: i64) -> bool {
        self.debugging.contains(&player)
    }

    fn ground(&self, continent: &str) -> Option<Arc<dyn NavGround>> {
        self.grounds.get(continent).cloned()
    }

    fn relocate(
        &mut self,
        id: i64,
        continent: &str,
        at: [f64; 3],
        own: &ServerMessage,
        seen: &ServerMessage,
    ) {
        self.players.insert(id, continent.to_string());
        self.relocated.push((id, at));
        self.hear(id, own);
        let near: Vec<i64> = self
            .players
            .iter()
            .filter(|(o, c)| **o != id && c.as_str() == continent)
            .map(|(o, _)| *o)
            .collect();
        for o in near {
            self.hear(o, seen);
        }
    }

    fn fall_dead(&mut self, id: i64, _now: Time) {
        self.fell.push(id);
    }

    fn death_changed(&mut self, id: i64, death: &crate::death::Death) {
        self.deaths.insert(id, death.clone());
    }

    fn graveyards(&self, _id: i64) -> Vec<crate::death::Graveyard> {
        self.graveyards.clone()
    }

    fn arrival(&mut self, continent: &str, at: [f64; 3], within: f64) -> [f64; 3] {
        self.arrivals.push((continent.into(), at, within));
        at
    }

    fn show_body(&mut self, id: i64, _corpse: &crate::death::Corpse, gone: bool) {
        self.bodies.push((id, gone));
    }

    fn may_open(&self, _id: i64, _continent: &str, lootable: &wanderdelve_world::Lootable) -> bool {
        !self.closed.contains(&lootable.id)
    }

    fn opened(&mut self, id: i64, continent: &str, lootable: &wanderdelve_world::Lootable, now: Time) {
        let key = crate::lootables::looted_key(continent, &lootable.id);
        self.looted.insert((id, key), now);
    }

    fn looted_at(&self, id: i64, key: &str) -> Option<Time> {
        self.looted.get(&(id, key.to_string())).copied()
    }

    fn read_object(&mut self, id: i64, _continent: &str, object: &str, show: bool) {
        self.reads.push((id, object.to_string(), show));
    }

    fn level_cap(&self) -> i64 {
        self.level_cap.unwrap_or(wanderdelve_rules::combat::MAX_LEVEL)
    }

    fn resting(&self, id: i64) -> bool {
        self.resting.contains(&id)
    }

    fn solo(&self, id: i64) -> bool {
        self.solo.contains(&id)
    }

    fn save_progress(&mut self, id: i64, progress: &crate::xp::SavedProgress) {
        self.progress.insert(id, progress.clone());
    }

    fn came_back(&mut self, mob: &Seen, _fell_on: &str, fell: [f64; 3]) {
        self.came_back.push((mob.id, mob.at, fell));
    }

    fn set_speed(&mut self, id: i64, speed: f64, swim: f64, _now: Time) -> bool {
        let was = self.speeds.insert(id, (speed, swim)).unwrap_or((1.0, 1.0));
        was != (speed, swim)
    }

    fn slowed(&self, id: i64) -> bool {
        self.speeds.get(&id).is_some_and(|s| s.0 < 1.0)
    }

    fn save_quest(&mut self, id: i64, quest: &str, p: Option<&wanderdelve_protocol::rails::QuestProgress>) {
        self.quests_saved.push((id, quest.to_string(), p.cloned()));
    }
    fn save_standing(&mut self, id: i64, s: &wanderdelve_protocol::rails::Standing) {
        self.standings_saved.push((id, s.clone()));
    }
    fn save_flag(&mut self, id: i64, flag: &str, on: bool) {
        self.flags_saved.push((id, flag.to_string(), on));
    }
    fn save_profession(&mut self, id: i64, profession: &str, k: Option<&crate::professions::Known>) {
        self.professions_saved
            .push((id, profession.to_string(), k.cloned()));
    }
    fn killed(&mut self, mob: i64, by: &[i64], _now: Time) {
        self.killed.push((mob, by.to_vec()));
    }

    fn place_mob(&mut self, mob: &Seen, _from: [f64; 3], yaw: f64, mv: &Move, say: bool) {
        if !say {
            return;
        }
        let m = ServerMessage::Moved(MovedFromServer {
            id: mob.id,
            at: mob.at,
            yaw,
            r#move: mv.clone(),
        });
        self.tell_of(mob, &m);
    }

    fn new_mob_id(&mut self) -> i64 {
        self.last_mob_id = self.last_mob_id.min(-100) - 1;
        self.last_mob_id
    }

    fn add_summon(&mut self, m: &crate::Unit) {
        let owner = m
            .mob
            .as_ref()
            .and_then(|d| d.summon.as_ref())
            .map_or(0, |s| s.owner);
        self.appeared.push((m.id, owner));
    }

    fn remove_summon(&mut self, m: &Seen) {
        self.vanished.push(m.id);
    }

    fn loot_rule(&self, _id: i64) -> (String, String) {
        self.loot_rule.clone()
    }
    fn party_of(&self, id: i64) -> Vec<i64> {
        self.parties
            .iter()
            .find(|p| p.contains(&id))
            .cloned()
            .unwrap_or_else(|| vec![id])
    }
}

/// The Frost class the Go tests fight with (combat_test.go's fightWorld).
pub fn frost() -> Value {
    json!({
        "id": "frst0001", "name": "Frost", "primaryStats": ["intellect"],
        "resources": [{"key": "mana", "kind": "mana"}],
        "statuses": [{"id": "chill001", "name": "Chilled", "duration": 3}],
        "abilities": [
            {"id": "zap", "target": "enemy", "range": 30, "cost": [{"resource": "mana", "amount": 100}],
             "effects": [{"type": "damage", "affects": "target", "amount": 10}]},
            {"id": "jab", "target": "enemy", "range": "melee",
             "effects": [{"type": "damage", "affects": "target", "amount": 1}]},
            {"id": "bolt", "target": "enemy", "range": 30, "castTime": 2, "speed": 20, "cooldown": 8, "effects": [
                {"type": "damage", "affects": "target", "amount": 5},
                {"type": "status", "affects": "target", "status": "chill001"}]},
            {"id": "drain", "target": "enemy", "range": 30, "channel": {"duration": 3, "ticks": 3},
             "effects": [{"type": "damage", "affects": "target", "amount": 2}]},
            {"id": "siphon", "target": "enemy", "range": 30, "castTime": 1, "channel": {"duration": 2, "ticks": 2},
             "effects": [{"type": "damage", "affects": "target", "amount": 2}]},
            {"id": "mend", "target": "ally", "gcd": 0, "facing": true,
             "effects": [{"type": "heal", "affects": "target", "amount": 9}]},
            {"id": "nova", "target": "none",
             "effects": [{"type": "damage", "affects": "enemies", "around": "self", "radius": 25, "amount": 7}]},
            {"id": "far", "target": "none",
             "effects": [{"type": "damage", "affects": "enemies", "around": "self", "radius": 10, "amount": 7}]}
        ]
    })
}

/// Frost with more statuses and abilities, which every player who plays it shares.
pub fn frost_with(statuses: Value, abilities: Value) -> Arc<Class> {
    let mut v = frost();
    for (key, more) in [("statuses", statuses), ("abilities", abilities)] {
        let list = v[key].as_array_mut().expect("a list");
        list.extend(more.as_array().cloned().unwrap_or_default());
    }
    class_of(v)
}

/// A fight with a status for each of these, gained by an ability of its id on yourself or
/// `mark<id>` on the dummy, `hit` for 100 holy damage, `ouch` for 20 on yourself and `soothe` for
/// a heal of 10 (stats_test.go's statusFight). The statuses' effects are JSON text.
pub fn status_fight(statuses: &[(&str, &str)]) -> (Fight, i64) {
    let mut v = frost();
    for (id, text) in statuses {
        let effects: Value = serde_json::from_str(text).expect("effects");
        v["statuses"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id": id, "name": id, "effects": effects}));
        v["abilities"].as_array_mut().unwrap().extend([
            json!({"id": id, "name": id, "target": "self", "gcd": 0,
                "effects": [{"type": "status", "affects": "self", "status": id}]}),
            json!({"id": format!("mark{id}"), "name": format!("mark{id}"), "target": "enemy", "gcd": 0, "range": 100,
                "effects": [{"type": "status", "affects": "target", "status": id}]}),
        ]);
    }
    v["abilities"].as_array_mut().unwrap().extend([
        json!({"id": "hit", "name": "hit", "target": "enemy", "gcd": 0, "range": 100,
            "effects": [{"type": "damage", "affects": "target", "school": "holy", "amount": 100}]}),
        json!({"id": "ouch", "name": "ouch", "target": "self", "gcd": 0,
            "effects": [{"type": "damage", "affects": "self", "amount": 20}]}),
        json!({"id": "soothe", "name": "soothe", "target": "self", "gcd": 0,
            "effects": [{"type": "heal", "affects": "self", "amount": 10}]}),
    ]);
    let (mut f, p) = Fight::fighting_as(class_of(v));
    f.roomy(p);
    (f, p)
}

/// A goblin of a reaction, as mobMinds_test.go's fightingWorld has them.
pub fn goblin(id: &str, name: &str, reaction: &str) -> Creature {
    Creature {
        id: id.into(),
        name: name.into(),
        look: json!({"body": "goblin"}),
        reaction: reaction.into(),
        ..Creature::default()
    }
}

/// A creature placed on main at a level, wandering nowhere.
pub fn placing(id: &str, creature: &str, at: [f64; 3], level: i64) -> Placed {
    Placed {
        id: id.into(),
        creature: creature.into(),
        continent: "main".into(),
        at: Spot(at),
        levels: Some(Levels([level, level])),
        wander: Some(0.0),
        ..Placed::default()
    }
}

/// A class from its JSON.
pub fn class_of(v: Value) -> Arc<Class> {
    Arc::new(serde_json::from_value(v).expect("a class"))
}

/// Combat on a recorder, with a clock the test moves and dice the test sets.
pub struct Fight {
    pub cm: Combat<Recorder>,
    clock: Arc<Mutex<f64>>,
    dice: Arc<Mutex<f64>>,
    start: Time,
}

impl Fight {
    /// Combat with no one in it, its dice coming up 0.5: never a crit.
    pub fn new() -> Fight {
        let clock = Arc::new(Mutex::new(0.0));
        let dice = Arc::new(Mutex::new(0.5));
        let start = Time::unix(1_700_000_000, 0);
        let c = clock.clone();
        let d = dice.clone();
        let mut cm = Combat::new(
            Recorder::default(),
            Box::new(move || start.add(seconds(*c.lock().expect("the clock")))),
            Box::new(move || *d.lock().expect("the dice")),
        );
        cm.set_wear_rolls(Box::new(|| 1.0));
        // The Go tests take the game's level curve away (protocol_test.go), so amounts are as written.
        cm.set_game_curve(LevelCurve::default());
        Fight {
            cm,
            clock,
            dice,
            start,
        }
    }

    /// A player in the fight with Frost, at (100, 0, 100) facing the dummy 20 ft north of it,
    /// and a tick gone by (combat_test.go's fighting).
    pub fn fighting() -> (Fight, i64) {
        Fight::fighting_as(class_of(frost()))
    }

    /// fighting with another class.
    pub fn fighting_as(class: Arc<Class>) -> (Fight, i64) {
        let mut f = Fight::new();
        f.cm.add_dummy(-1, "main", [100.0, 0.0, 120.0]);
        let p = f.enter(1, Some(class), 1);
        f.tick();
        (f, p)
    }

    /// fightingWorld (mobMinds_test.go): the dummy, a hostile goblin, -2, 40 ft north of the spawn
    /// point, and a neutral one, -3, 40 ft south, neither wandering, and a player with Frost entered
    /// at the spawn point, its dice coming up `roll`.
    pub fn goblins(roll: f64) -> (Fight, i64) {
        Fight::goblins_as(roll, goblin("gobl0001", "Goblin", "hostile"))
    }

    /// goblins, with the hostile one a creature of its own.
    pub fn goblins_as(roll: f64, mean: Creature) -> (Fight, i64) {
        let mut f = Fight::goblins_alone(roll, mean);
        let p = f.enter(1, Some(class_of(frost())), 1);
        (f, p)
    }

    /// goblins_as with no one entered yet.
    pub fn goblins_alone(roll: f64, mean: Creature) -> Fight {
        let mut f = Fight::new();
        f.set_dice(roll);
        f.cm.add_dummy(-1, "main", [100.0, 0.0, 120.0]);
        let id = mean.id.clone();
        f.cm.add_placed(
            -2,
            &placing("mean", &id, [100.0, 0.0, 140.0], 1),
            Arc::new(mean),
            None,
        );
        let calm = goblin("gobl0002", "Calm Goblin", "neutral");
        f.cm.add_placed(
            -3,
            &placing("calm", "gobl0002", [100.0, 0.0, 60.0], 1),
            Arc::new(calm),
            None,
        );
        f
    }

    /// Puts a player somewhere else on a continent, as the layer's teleport does.
    pub fn teleport(&mut self, p: i64, continent: &str, at: [f64; 3]) {
        self.cm.state.players.insert(p, continent.to_string());
        let mv = self.cm.get(p).map(|u| u.body.mv.clone()).unwrap_or_default();
        self.cm.place(p, continent, at, 0.0, mv);
    }

    /// Walks p to (x, z), taking as long as walking there takes, by the clock (game_test.go's move).
    pub fn walk_to(&mut self, p: i64, x: f64, z: f64) {
        let at = self.cm.get(p).unwrap().body.at;
        *self.clock.lock().expect("the clock") +=
            wanderdelve_nav::horizontal(at, [x, 0.0, z]) / crate::WALK_FT + 0.1;
        let continent = self.cm.get(p).unwrap().body.continent.clone();
        let mv = Move {
            forward: 1,
            gait: "walk".to_string(),
            jump: true,
            ..Move::default()
        };
        self.cm.place(p, &continent, [x, 0.0, z], 1.0, mv);
    }

    /// Gives a player a share of a stat, as a status (quests_test.go's holdShare).
    pub fn hold_share(&mut self, p: i64, stat: &str, share: f64) {
        let def: wanderdelve_rules::combat::Status = serde_json::from_value(
            json!({"id": format!("share-{stat}"), "effects": [{"type": "stat", "stat": stat, "add": share}]}),
        )
        .expect("a status");
        let mut held = Held::new(Arc::new(def), "", None, Time::ZERO);
        held.serial = self.cm.serial();
        self.cm
            .get_mut(p)
            .unwrap()
            .statuses
            .insert(StatusKey::new(&format!("share-{stat}"), p), held);
    }

    /// Puts a status, from its JSON, on a unit from `from`, for a minute (ccmoves_test.go's
    /// putOnFor).
    pub fn put_on_for(&mut self, on: i64, from: i64, status: Value) {
        let def: wanderdelve_rules::combat::Status = serde_json::from_value(status).expect("a status");
        let id = def.id.clone();
        let now = self.now();
        let mut held = Held::new(Arc::new(def), "", None, now);
        held.until = now.add(seconds(60.0));
        held.serial = self.cm.serial();
        self.cm
            .get_mut(on)
            .unwrap()
            .statuses
            .insert(StatusKey::new(&id, from), held);
    }

    /// A mob of no creature at `at` on main, as the Go tests' fakeCombat has for its target, to
    /// walk about.
    pub fn walker(&mut self, id: i64, at: [f64; 3]) -> i64 {
        let mut m = crate::Unit::new(id, wanderdelve_rules::combat::plain(100.0), 100.0);
        m.body.continent = "main".into();
        m.body.at = at;
        m.mob = Some(crate::MobPart::default());
        self.cm.insert(m);
        id
    }

    /// Walks a mob toward a place a tick at a time, for up to `ticks` ticks, as a tick would, and
    /// says whether it got there.
    #[allow(clippy::too_many_arguments)]
    pub fn walk_for(
        &mut self,
        m: i64,
        to: [f64; 3],
        speed: f64,
        short: f64,
        gait: &str,
        ticks: usize,
    ) -> bool {
        let dt = crate::time::secs(crate::COMBAT_TICK);
        for _ in 0..ticks {
            let now = self.now();
            if self.cm.walk(m, to, speed, short, gait, dt, now) {
                return true;
            }
            self.wait(dt);
            self.cm.searches = 0;
        }
        false
    }

    pub fn at(&self, id: i64) -> [f64; 3] {
        self.cm.get(id).unwrap().body.at
    }

    /// A placed mob's mind.
    pub fn mind(&self, m: i64) -> &Mind {
        &self.cm.get(m).unwrap().mob.as_ref().unwrap().mind
    }

    pub fn mind_mut(&mut self, m: i64) -> &mut Mind {
        &mut self.cm.get_mut(m).unwrap().mob.as_mut().unwrap().mind
    }

    /// A player entering, at the spawn point.
    pub fn enter(&mut self, id: i64, class: Option<Arc<Class>>, level: i64) -> i64 {
        self.cm.state.players.insert(id, "main".to_string());
        self.cm.add_player(&Entering {
            id,
            name: format!("C{id}"),
            continent: "main".to_string(),
            at: [100.0, 0.0, 100.0],
            mv: Move {
                gait: "run".to_string(),
                ..Move::default()
            },
            look: json!({}),
            class,
            level,
            ..Entering::default()
        });
        id
    }

    pub fn now(&self) -> Time {
        self.start.add(seconds(*self.clock.lock().expect("the clock")))
    }

    /// A tick of combat, and of what the layer does with it each tick (Hub.Tick).
    pub fn tick(&mut self) {
        let now = self.now();
        self.cm.tick(now);
        self.cm.release_due(now);
    }

    /// Moves the clock on and combat with it, in small steps (combat_test.go's pass).
    pub fn pass(&mut self, mut s: f64) {
        while s > 0.0 {
            *self.clock.lock().expect("the clock") += 0.05;
            self.tick();
            s -= 0.05;
        }
    }

    /// Moves the clock on without a tick.
    pub fn wait(&mut self, s: f64) {
        *self.clock.lock().expect("the clock") += s;
    }

    pub fn set_dice(&mut self, n: f64) {
        *self.dice.lock().expect("the dice") = n;
    }

    /// A player uses an ability on the dummy (combat_test.go's use).
    pub fn use_(&mut self, p: i64, ability: &str) {
        self.use_on(p, ability, -1);
    }

    pub fn use_on(&mut self, p: i64, ability: &str, target: i64) {
        self.cm.use_ability(
            p,
            &Use {
                ability: ability.to_string(),
                target,
                spot: None,
            },
        );
    }

    /// What's waiting for p, keeping the types asked for (combat_test.go's heard).
    pub fn heard(&mut self, p: i64, types: &[&str]) -> Vec<Value> {
        let all = self.cm.state.heard.remove(&p).unwrap_or_default();
        all.into_iter()
            .filter(|m| types.iter().any(|t| m["type"] == *t))
            .collect()
    }

    /// Says p was refused once, for `why`.
    pub fn refusal(&mut self, p: i64, why: &str) {
        let got = self.heard(p, &["refused"]);
        assert!(
            got.len() == 1 && got[0]["why"] == why,
            "refusals = {got:?}, want {why:?}"
        );
    }

    /// Changes a player's class, as the Go tests change the class a fighter points at.
    pub fn class_mut(&mut self, p: i64) -> &mut Class {
        let f = self
            .cm
            .get_mut(p)
            .and_then(|u| u.fighter.as_mut())
            .expect("a fighter");
        Arc::make_mut(f.class.as_mut().expect("a class"))
    }

    /// Adds abilities to a player's class, from their JSON.
    pub fn add_abilities(&mut self, p: i64, abilities: Value) {
        let class = self.class_mut(p);
        for a in abilities.as_array().expect("a list") {
            class
                .abilities
                .push(serde_json::from_value(a.clone()).expect("an ability"));
        }
    }

    /// Adds statuses to a player's class, from their JSON.
    pub fn add_statuses(&mut self, p: i64, statuses: Value) {
        let class = self.class_mut(p);
        for s in statuses.as_array().expect("a list") {
            class
                .statuses
                .push(serde_json::from_value(s.clone()).expect("a status"));
        }
    }

    /// Adds a resource to a player's class, from its JSON.
    pub fn add_resource(&mut self, p: i64, resource: Value) {
        let class = self.class_mut(p);
        class
            .resources
            .push(serde_json::from_value(resource).expect("a resource"));
    }

    /// Puts a status of p's class on a unit by hand, from p, lasting till it's taken off, as the
    /// Go tests do when they set one in a unit's statuses.
    pub fn put_on(&mut self, on: i64, id: &str, from: i64) {
        let now = self.now();
        let class = self
            .cm
            .get(from)
            .unwrap()
            .fighter
            .as_ref()
            .unwrap()
            .class
            .clone()
            .unwrap();
        let def = Arc::new(class.status(id).expect("a status").clone());
        let mut held = Held::new(def, &class.id, Some(class.clone()), now);
        held.serial = self.cm.serial();
        self.cm
            .get_mut(on)
            .unwrap()
            .statuses
            .insert(StatusKey::new(id, from), held);
    }

    /// The held status from p on a unit.
    pub fn held(&mut self, on: i64, id: &str, from: i64) -> Option<&mut Held> {
        self.cm.get_mut(on)?.statuses.get_mut(&StatusKey::new(id, from))
    }

    pub fn resource(&self, p: i64, key: &str) -> f64 {
        let f = self.cm.get(p).unwrap().fighter.as_ref().unwrap();
        f.resources.get(key).copied().unwrap_or(0.0)
    }

    pub fn set_resource(&mut self, p: i64, key: &str, n: f64) {
        let f = self.cm.get_mut(p).unwrap().fighter.as_mut().unwrap();
        f.resources.insert(key.to_string(), n);
    }

    /// What a dummy's taken since its tally last reset.
    pub fn damage(&self, mob: i64) -> f64 {
        self.cm.get(mob).unwrap().mob.as_ref().unwrap().damage
    }

    pub fn casting(&self, p: i64) -> bool {
        self.cm.get(p).unwrap().fighter.as_ref().unwrap().cast.is_some()
    }

    /// Gives a bare test character its level's health (combat_test.go's roomy).
    pub fn roomy(&mut self, p: i64) {
        let u = self.cm.get_mut(p).unwrap();
        let level = u.fighter.as_ref().map_or(1, |f| f.level);
        u.base.max_health = level_health(level);
        u.max_health = u.base.max_health;
        u.health = u.base.max_health;
    }

    /// Whether a unit holds a status from someone.
    pub fn holds(&self, on: i64, id: &str, from: i64) -> bool {
        self.cm
            .get(on)
            .is_some_and(|u| u.statuses.contains_key(&StatusKey::new(id, from)))
    }

    pub fn health(&self, id: i64) -> f64 {
        self.cm.get(id).map_or(0.0, |u| u.health)
    }
}

/// A number in a message.
pub fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(f64::NAN)
}
