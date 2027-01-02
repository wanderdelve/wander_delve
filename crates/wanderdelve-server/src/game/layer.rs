//! What combat works on, as the Go server's Layer: the players in their `hecs` world, the world,
//! each continent's ground and the saver, with the `CombatState` combat tells and moves players
//! through, and the server's part of death, experience and loot.
//!
//! Combat owns the layer while it works, so what the layer can't do on its own it leaves for the
//! game to finish once combat's done (`Game::settle`): dropping players who couldn't keep up,
//! showing those a move took near each other, and showing players the units that came near them,
//! which takes what combat holds of each.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use wanderdelve_combat::death::{Corpse, Death, Graveyard, Life, corpse_id};
use wanderdelve_combat::professions::Known;
use wanderdelve_combat::xp::SavedProgress;
use wanderdelve_combat::{CombatState, Seen, Time};
use wanderdelve_ground::Ground;
use wanderdelve_nav::NavGround;
use wanderdelve_protocol::messages::{AppearFromServer, Character as Shown};
use wanderdelve_protocol::messages::{Move, MovedFromServer, ServerMessage, VanishFromServer};
use wanderdelve_protocol::rails::{self, LootedObject, Position};
use wanderdelve_world::dungeons::place_of;
use wanderdelve_world::{Lootable, World};

use super::achievements::Deed;
use super::{Clock, Out, Player, nearby, time_of};
use crate::saver::Saver;
use crate::stamps::{parse_stamp, stamp};

/// A player a move effect put somewhere else, whom those it's come near are still to see.
pub(crate) struct Relocated {
    pub id: i64,
    /// Those it came near, who weren't near before.
    pub came: Vec<i64>,
    /// Where it was before.
    pub was_continent: String,
    pub was_at: [f64; 3],
}

/// Homes made, by player and innkeeper, and players sent home.
#[derive(Default)]
pub(crate) struct Homes {
    pub made: Vec<(i64, String)>,
    pub going: Vec<i64>,
}

pub struct Layer {
    pub(crate) world: Arc<World>,
    /// The World's Linkstones, on its Lands and in its dungeons.
    pub(crate) linkstones: Vec<wanderdelve_world::linkstones::Linkstone>,
    /// The game's clock, for when things are kept.
    pub(crate) clock: Clock,
    pub(crate) ecs: hecs::World,
    pub(crate) by_id: HashMap<i64, hecs::Entity>,
    /// Each continent's ground, by key; none for a game that doesn't know it (without_ground).
    pub(crate) grounds: HashMap<String, Arc<Ground>>,
    pub(crate) saver: Option<Saver>,
    /// Players whose outboxes filled while combat told them things, to drop once it's done.
    pub(crate) behind: Vec<i64>,
    /// Players combat moved, to finish showing once it's done.
    pub(crate) relocated: Vec<Relocated>,
    /// Units to show players as they come near them, once combat's done: whom, and to whom.
    pub(crate) appearing: Vec<(i64, i64)>,
    /// The lowest mob id given out: a new mob's is below it (Layer.lastMobID).
    pub(crate) last_mob_id: i64,
    /// Players whose carrying changed, to tell and keep once combat's done.
    pub(crate) carrying: Vec<i64>,
    /// The player whose numbered request is being answered, and whether it's been refused
    /// anything meanwhile (asks.go).
    pub(crate) asked: std::cell::Cell<Option<(i64, bool)>>,
    /// The parties, here so combat shares kills by them.
    pub(crate) parties: super::parties::Parties,
    /// The game's letters, here so quests can mail rewards.
    pub(crate) mail: super::mail::Mail,
    /// The readable placed objects and secrets.
    pub(crate) texts: super::texts::Texts,
    /// The ladders in each place, by its key.
    pub(crate) ladders: std::collections::BTreeMap<String, Vec<wanderdelve_ground::ladders::Ladder>>,
    /// Where each character stands with the achievements, and what's waiting to be counted.
    pub(crate) achievers: super::achievements::Achievers,
    /// The way each character most recently came into a dungeon.
    pub(crate) came_in: std::collections::BTreeMap<i64, wanderdelve_saves::CameIn>,
    /// The last Linkstone each character used out in the world, by name: its return stone.
    pub(crate) return_stones: std::collections::BTreeMap<i64, String>,
    /// When each lootable object in each dungeon's copy was last looted, by the copy's key, then
    /// the player and the object's looted key. It goes with the copy, so a new one's are full.
    pub(crate) looted_in_copies: HashMap<String, HashMap<(i64, String), Time>>,
    /// Homes made and players sent home, for the game to see to.
    pub(crate) homes: Homes,
    /// The Taverns' rosters, and who's asked one who's for hire.
    pub(crate) taverns: super::taverns::Taverns,
    /// What it's told of units since the combat log last read it, when the log's on.
    pub(crate) logging: Option<Vec<Vec<u8>>>,
    /// The ground every continent has in place of its own, as a sim's arena, when there is one.
    pub(crate) arena: Option<Arc<dyn NavGround>>,
    /// The sim's: every player is fighting alone in a dungeon for one, holding its solo buffs.
    pub(crate) alone: bool,
    /// The size of each copy of a dungeon, by its key.
    pub(crate) copy_sizes: HashMap<String, i64>,
}

impl Layer {
    pub(crate) fn new(
        world: Arc<World>,
        grounds: HashMap<String, Arc<Ground>>,
        saver: Option<Saver>,
    ) -> Layer {
        Layer {
            linkstones: wanderdelve_world::linkstones::linkstones(&world.source),
            world,
            clock: Arc::new(std::time::SystemTime::now),
            ecs: hecs::World::new(),
            by_id: HashMap::new(),
            grounds,
            saver,
            behind: Vec::new(),
            relocated: Vec::new(),
            appearing: Vec::new(),
            last_mob_id: 0,
            carrying: Vec::new(),
            asked: std::cell::Cell::new(None),
            parties: super::parties::Parties::default(),
            mail: super::mail::Mail::default(),
            texts: super::texts::Texts::default(),
            ladders: Default::default(),
            achievers: super::achievements::Achievers::default(),
            came_in: Default::default(),
            return_stones: Default::default(),
            looted_in_copies: HashMap::new(),
            homes: Homes::default(),
            taverns: Default::default(),
            logging: None,
            arena: None,
            alone: false,
            copy_sizes: HashMap::new(),
        }
    }

    pub fn player(&self, id: i64) -> Option<hecs::Ref<'_, Player>> {
        let e = *self.by_id.get(&id)?;
        self.ecs.get::<&Player>(e).ok()
    }

    pub(crate) fn player_mut(&self, id: i64) -> Option<hecs::RefMut<'_, Player>> {
        let e = *self.by_id.get(&id)?;
        self.ecs.get::<&mut Player>(e).ok()
    }

    /// Queues a message for a player. False when its outbox is full: it can't keep up.
    pub(crate) fn put(&self, id: i64, m: &ServerMessage) -> bool {
        let Ok(text) = serde_json::to_string(m) else {
            return true;
        };
        if let Some((asker, false)) = self.asked.get()
            && asker == id
            && refusal(m)
        {
            self.asked.set(Some((asker, true)));
        }
        match self.player(id) {
            // A lingering character's connection has ended: there's no one to tell.
            Some(p) if p.linger_until.is_some() => true,
            Some(p) => p.out.try_send(Out::Text(text)).is_ok(),
            None => true,
        }
    }

    /// Queues a message for a player, leaving one that can't keep up to be dropped.
    fn tell(&mut self, id: i64, m: &ServerMessage) {
        if !self.put(id, m) && !self.behind.contains(&id) {
            self.behind.push(id);
        }
    }

    /// The players near a place on a continent, in the tiles round its own, by id.
    pub(crate) fn players_near(&self, continent: &str, at: [f64; 3]) -> Vec<i64> {
        let mut out: Vec<i64> = self
            .ecs
            .query::<&Player>()
            .iter()
            .filter(|o| o.continent == continent && nearby(o.at, at))
            .map(|o| o.id)
            .collect();
        out.sort_unstable();
        out
    }

    /// Everyone else near a player.
    pub(crate) fn near(&self, id: i64) -> Vec<i64> {
        let Some((continent, at)) = self.player(id).map(|p| (p.continent.clone(), p.at)) else {
            return Vec::new();
        };
        let mut out = self.players_near(&continent, at);
        out.retain(|&o| o != id);
        out
    }

    /// Has the game show a unit to a player once combat's done.
    fn appear_to(&mut self, to: i64, who: i64) {
        if !self.appearing.contains(&(who, to)) {
            self.appearing.push((who, to));
        }
    }

    /// Whether a player's been left not seeing a unit, so it hears nothing of it.
    pub(crate) fn hides_from(&self, id: i64, from: i64) -> bool {
        self.player(id)
            .is_some_and(|p| p.shades.get(&from).copied() == Some(wanderdelve_combat::SHADE_HIDDEN))
    }

    /// A ghost's body as others see it: lying dead where it fell, and targetable (Layer.body).
    pub(crate) fn body(&self, id: i64) -> Option<Shown> {
        let p = self.player(id)?;
        let c = p.corpse.as_ref()?;
        Some(Shown {
            id: corpse_id(id),
            name: format!("Corpse of {}", p.name),
            look: p.look.clone(),
            continent: c.continent.clone(),
            at: c.at,
            yaw: p.yaw,
            r#move: Move {
                gait: "run".into(),
                ..Move::default()
            },
            class: p.class.clone(),
            dead: true,
            ..Shown::default()
        })
    }

    /// The bodies of ghosts near a place on a continent (Layer.bodiesNear).
    pub(crate) fn bodies_near(&self, continent: &str, at: [f64; 3]) -> Vec<Shown> {
        let mut ids: Vec<i64> = self
            .ecs
            .query::<&Player>()
            .iter()
            .filter(|p| {
                p.corpse
                    .as_ref()
                    .is_some_and(|c| c.continent == continent && nearby(c.at, at))
            })
            .map(|p| p.id)
            .collect();
        ids.sort_unstable();
        ids.into_iter().filter_map(|id| self.body(id)).collect()
    }

    /// The place at (x, z) on a continent standing on the ground there, if the game knows it.
    fn standing(&self, continent: &str, x: f64, z: f64) -> Option<[f64; 3]> {
        if let Some(a) = &self.arena {
            let s = a.at(x, z).ok()??;
            return Some([x, s.ground, z]);
        }
        let s = Ground::at(self.grounds.get(continent)?, x, z).ok()?;
        Some([x, s.ground, z])
    }

    /// Saves where a player is, if that's changed.
    pub(crate) fn save(&mut self, id: i64) {
        let Some(mut p) = self.player_mut(id) else {
            return;
        };
        let pos = Position {
            continent: p.continent.clone(),
            at: p.at,
            yaw: p.yaw,
        };
        if pos != p.saved {
            p.saved = pos.clone();
            if let Some(saver) = &self.saver {
                saver.save_position(id, pos);
            }
        }
    }
}

impl CombatState for Layer {
    fn save_quest(
        &mut self,
        id: i64,
        quest: &str,
        progress: Option<&wanderdelve_protocol::rails::QuestProgress>,
    ) {
        if let Some(s) = &self.saver {
            s.save_quest(id, quest, progress.cloned());
        }
    }

    fn party_of(&self, id: i64) -> Vec<i64> {
        let pt = self.parties.of.get(&id).and_then(|n| self.parties.list.get(n));
        pt.map_or_else(|| vec![id], |pt| pt.members.iter().map(|m| m.0).collect())
    }

    fn mail_reward(&mut self, id: i64, m: &wanderdelve_world::quests::RewardMail) {
        self.send_reward_mail(id, m);
    }

    fn note_read(&mut self, id: i64, readable: &str) {
        self.note_read_text(id, readable);
    }

    fn found_secret(&mut self, id: i64, continent: &str, object: &str) {
        self.find_secret(id, continent, object);
    }

    fn read_object(&mut self, id: i64, continent: &str, object: &str, show: bool) {
        if show {
            self.texts.reading.push((id, object.into()));
        } else {
            self.note_read_text(id, &super::texts::object_key(continent, object));
        }
    }

    fn open_tavern(&mut self, id: i64, npc: i64) {
        self.taverns.asking.push((id, npc));
    }

    fn open_mail(&mut self, id: i64, npc: i64) {
        self.mail.opening.push((id, npc));
    }

    fn loot_rule(&self, id: i64) -> (String, String) {
        let pt = self.parties.of.get(&id).and_then(|n| self.parties.list.get(n));
        pt.map(|pt| (pt.loot_rule.clone(), pt.threshold.clone()))
            .unwrap_or_default()
    }

    fn loot_turn(&mut self, id: i64, sharing: &[i64]) -> i64 {
        let n = self.parties.of.get(&id).copied();
        let Some(pt) = n.and_then(|n| self.parties.list.get_mut(&n)) else {
            return id;
        };
        if sharing.is_empty() {
            return id;
        }
        let len = pt.members.len() as i64;
        let last = pt
            .members
            .iter()
            .position(|m| m.0 == pt.next_loot)
            .map_or(-1, |i| i as i64);
        for k in 1..=len {
            let m = pt.members[(last + k + len).rem_euclid(len) as usize].0;
            if sharing.contains(&m) {
                pt.next_loot = m;
                return m;
            }
        }
        sharing[0]
    }

    fn save_profession(&mut self, id: i64, profession: &str, known: Option<&Known>) {
        if let Some(s) = &self.saver {
            s.save_profession(id, profession, known.map(|k| saved_profession(profession, k)));
        }
        self.achievers.deeds.push(Deed::Check(id, &["skill", "recipes"]));
    }

    fn counted_kill(
        &mut self,
        players: &[i64],
        creature: &wanderdelve_world::creatures::Creature,
        continent: &str,
        at: [f64; 3],
    ) {
        // A dungeon is a zone of its own.
        let dungeon = place_of(continent);
        let zone = match dungeon != continent {
            true => dungeon.to_string(),
            false => self
                .world
                .zones
                .get(continent)
                .and_then(|z| wanderdelve_world::zones::zone_at(z, at[0], at[2]))
                .map(|z| z.id.clone())
                .unwrap_or_default(),
        };
        for &id in players {
            self.achievers.deeds.push(Deed::Kill {
                id,
                creature: creature.id.clone(),
                classification: creature.classification.clone(),
                rare: creature.rare,
                zone: zone.clone(),
            });
        }
    }

    fn send_home(&mut self, id: i64) {
        self.homes.going.push(id);
    }

    fn make_home(&mut self, id: i64, placed: &str) {
        self.homes.made.push((id, placed.into()));
    }

    fn debugs(&self, id: i64) -> bool {
        self.player(id).is_some_and(|p| p.combat_debug)
    }

    fn acted(&mut self, id: i64, why: &str) {
        self.stop_logging_off(id, why);
    }

    fn quest_done(&mut self, id: i64, quest: &str) {
        self.achievers.deeds.push(Deed::Quest(id, quest.into()));
    }

    fn worked(&mut self, id: i64, kind: &str, profession: &str, node: &str) {
        let kind = if kind == "craft" { "craft" } else { "gather" };
        self.achievers.deeds.push(Deed::Work {
            id,
            kind,
            profession: profession.into(),
            node: node.into(),
        });
    }

    fn counted_coin(&mut self, id: i64, copper: i64) {
        self.achievers.deeds.push(Deed::Coin(id, copper));
    }

    fn save_standing(&mut self, id: i64, standing: &wanderdelve_protocol::rails::Standing) {
        if let Some(s) = &self.saver {
            s.save_standing(id, standing.clone());
        }
    }

    fn save_flag(&mut self, id: i64, flag: &str, on: bool) {
        if let Some(s) = &self.saver {
            s.save_flag(id, flag, on);
        }
    }

    fn hides_from(&self, id: i64, from: i64) -> bool {
        Layer::hides_from(self, id, from)
    }

    fn tell_of(&mut self, about: &Seen, m: &ServerMessage) {
        if let Some(told) = self.logging.as_mut()
            && matches!(
                m,
                ServerMessage::Used(_)
                    | ServerMessage::Swung(_)
                    | ServerMessage::Hit(_)
                    | ServerMessage::Died(_)
                    | ServerMessage::Aggro(_)
                    | ServerMessage::StatusOn(_)
                    | ServerMessage::StatusGone(_)
                    | ServerMessage::Stopped(_)
            )
            && let Ok(b) = serde_json::to_vec(m)
        {
            told.push(b);
        }
        if about.player {
            self.tell(about.id, m);
        }
        for o in self.players_near(about.continent, about.at) {
            if o != about.id && !self.hides_from(o, about.id) {
                self.tell(o, m);
            }
        }
    }

    fn tell_continent(&mut self, continent: &str, m: &ServerMessage) {
        let mut on: Vec<i64> = self
            .ecs
            .query::<&Player>()
            .iter()
            .filter(|o| o.continent == continent)
            .map(|o| o.id)
            .collect();
        on.sort_unstable();
        for o in on {
            self.tell(o, m);
        }
    }

    fn send(&mut self, player: i64, m: &ServerMessage) {
        self.tell(player, m);
    }

    fn ground(&self, continent: &str) -> Option<Arc<dyn NavGround>> {
        if let Some(a) = &self.arena {
            return Some(a.clone());
        }
        self.grounds
            .get(continent)
            .map(|g| g.clone() as Arc<dyn NavGround>)
    }

    /// Moves a player where a move effect put it, saving it there, and tells it and those near:
    /// those it's left see it vanish, and it them. Those it's come near see it once combat's done.
    fn relocate(
        &mut self,
        id: i64,
        continent: &str,
        at: [f64; 3],
        own: &ServerMessage,
        seen: &ServerMessage,
    ) {
        let before = self.near(id);
        let Some(was) = self.player_mut(id).map(|mut p| {
            let was = (p.continent.clone(), p.at);
            p.continent = continent.to_string();
            p.at = at;
            p.mv = Move {
                gait: "run".into(),
                ..Move::default()
            };
            was
        }) else {
            return;
        };
        self.save(id);
        self.tell(id, own);
        let mut came = Vec::new();
        for o in self.near(id) {
            if before.contains(&o) {
                self.tell(o, seen);
            } else {
                came.push(o);
            }
        }
        let after = self.near(id);
        for &o in before.iter().filter(|o| !after.contains(o)) {
            self.tell(o, &ServerMessage::Vanish(VanishFromServer { id }));
            self.tell(id, &ServerMessage::Vanish(VanishFromServer { id: o }));
        }
        self.relocated.push(Relocated {
            id,
            came,
            was_continent: was.0,
            was_at: was.1,
        });
    }

    fn motion_settled(&self, id: i64) -> bool {
        self.player(id).is_none_or(|p| p.motion.settled())
    }

    /// Changes a player's speed, and tells those near as its pace changes, so they see it move
    /// and step at the speed it goes.
    fn set_speed(&mut self, id: i64, speed: f64, swim: f64, now: Time) -> bool {
        let Some((changed, moved)) = self.player_mut(id).map(|mut p| {
            let changed = p.motion.set_speed(speed, swim, seconds_of(now));
            let pace = p.motion.pace_shown(&p.mv);
            let moved = (pace != p.mv.pace).then(|| {
                p.mv.pace = pace;
                ServerMessage::Moved(MovedFromServer {
                    id,
                    at: p.at,
                    yaw: p.yaw,
                    r#move: p.mv.clone(),
                })
            });
            (changed, moved)
        }) else {
            return false;
        };
        if let Some(moved) = moved {
            for o in self.near(id) {
                if o != id {
                    self.tell(o, &moved);
                }
            }
        }
        changed
    }

    fn teleported(&mut self, id: i64, until: Time) {
        if let Some(mut p) = self.player_mut(id) {
            p.motion.teleported(seconds_of(until));
        }
    }

    fn slowed(&self, id: i64) -> bool {
        self.player(id).is_some_and(|p| p.motion.slowed())
    }

    fn aloft(&self, id: i64) -> bool {
        self.player(id).is_some_and(|p| p.motion.aloft())
    }

    /// Keeps the player where it lies once it's fallen (Layer.fallDead's save).
    fn fall_dead(&mut self, id: i64, _now: Time) {
        self.save(id);
    }

    /// Somewhere within `within` feet of `at` the player can stand, on the continent's ground; `at`
    /// itself in an arena or where the ground isn't known.
    fn arrival(&mut self, continent: &str, at: [f64; 3], within: f64) -> [f64; 3] {
        if self.arena.is_some() {
            return at;
        }
        let Some(g) = self.grounds.get(continent) else {
            return at;
        };
        g.arrival(at, within, &mut wanderdelve_rules::combat::random)
            .unwrap_or_else(|e| {
                tracing::error!(%continent, err = %e, "reading the ground for an arrival");
                at
            })
    }

    /// Shows the player as dead, a ghost or alive from now on, and keeps its death.
    fn death_changed(&mut self, id: i64, d: &Death) {
        let Some(mut p) = self.player_mut(id) else {
            return;
        };
        p.dead = d.state == Life::Dead;
        p.ghost = d.state == Life::Ghost;
        p.corpse = d.corpse.clone().filter(|_| p.ghost);
        let kept = d.fallen().then(|| rails::Death {
            state: d.state.kept().to_string(),
            died_at: stamp(d.died_at),
            corpse: d.corpse.as_ref().map(|c| rails::Corpse {
                continent: c.continent.clone(),
                at: c.at,
            }),
        });
        drop(p);
        if let Some(saver) = &self.saver {
            saver.save_death(id, kept);
        }
    }

    /// The world's graveyards on the player's continent, or else its spawn when that's there, each
    /// standing on the ground (Layer.graveyardsOn).
    fn graveyards(&self, id: i64) -> Vec<Graveyard> {
        let Some((continent, spawn)) = self.player(id).map(|p| (p.continent.clone(), p.spawn.clone())) else {
            return Vec::new();
        };
        self.graveyards_on(&continent, spawn)
    }

    /// By the Linkstone a player came into the dungeon it's in by, if it came by one.
    fn revives_at(&self, id: i64) -> Option<(String, [f64; 3], f64)> {
        let key = self.player(id)?.continent.clone();
        let came_in = self.came_in.get(&id)?;
        if !came_in.stone || came_in.dungeon == key || came_in.dungeon != place_of(&key) {
            return None;
        }
        let there = self.way_in(came_in, &key)?;
        Some((there.continent, there.at, there.yaw))
    }

    /// The graveyard a ghost from a dungeon goes to: the one nearest the door it came in by, or
    /// the door itself where its Land has none.
    fn releases_to(&self, id: i64) -> Option<(String, Graveyard)> {
        let (key, spawn) = self.player(id).map(|p| (p.continent.clone(), p.spawn.clone()))?;
        if place_of(&key) == key {
            return None;
        }
        let door = self.door_of(id)?;
        let from = |g: &Graveyard| (g.at[0] - door.at[0]).hypot(g.at[2] - door.at[2]);
        let nearest = self
            .graveyards_on(&door.continent, spawn)
            .into_iter()
            .min_by(|a, b| from(a).total_cmp(&from(b)))
            .unwrap_or(Graveyard {
                id: String::new(),
                name: String::new(),
                at: door.at,
            });
        Some((door.continent, nearest))
    }

    /// Those near the player see it afresh, once combat's done (Layer.reshow).
    fn reshow(&mut self, id: i64) {
        for o in self.near(id) {
            self.appear_to(o, id);
        }
    }

    /// Those near a ghost's body see it, or see it go (Layer.showBody).
    fn show_body(&mut self, id: i64, corpse: &Corpse, gone: bool) {
        let m = if gone {
            ServerMessage::Vanish(VanishFromServer { id: corpse_id(id) })
        } else {
            let Some(mut body) = self.body(id) else {
                return;
            };
            (body.continent, body.at) = (corpse.continent.clone(), corpse.at);
            ServerMessage::Appear(AppearFromServer { character: body })
        };
        for o in self.players_near(&corpse.continent, corpse.at) {
            self.tell(o, &m);
        }
    }

    fn carried_changed(&mut self, id: i64) {
        if !self.carrying.contains(&id) {
            self.carrying.push(id);
        }
    }

    /// Keeps when the player opened a lootable object, full for it (fill).
    fn opened(&mut self, id: i64, continent: &str, lootable: &Lootable, now: Time) {
        let mut key = wanderdelve_combat::lootables::looted_key(continent, &lootable.id);
        if wanderdelve_world::dungeons::place_of(continent) != continent {
            if !lootable.secret {
                let copy = self.looted_in_copies.entry(continent.to_string()).or_default();
                copy.insert((id, key), now);
                return;
            }
            // A secret's found once, in whichever copy.
            key = super::copies::in_any_copy(&key);
        }
        if let Some(mut p) = self.player_mut(id) {
            p.looted.insert(key.clone(), now);
        }
        if let Some(saver) = &self.saver {
            saver.save_looted(
                id,
                LootedObject {
                    object: key,
                    at: stamp(now),
                },
            );
        }
    }

    fn looted_at(&self, id: i64, key: &str) -> Option<Time> {
        let in_copy = || {
            let mut copies = self.looted_in_copies.values();
            copies.find_map(|looted| looted.get(&(id, key.to_string())).copied())
        };
        let kept = super::copies::in_any_copy(key);
        self.player(id)?.looted.get(&kept).copied().or_else(in_copy)
    }

    fn level_cap(&self) -> i64 {
        self.world.level_cap
    }

    fn resting(&self, id: i64) -> bool {
        self.player(id)
            .is_some_and(|p| self.world.resting(&p.continent, p.at[0], p.at[2]))
    }

    fn solo(&self, id: i64) -> bool {
        self.alone && self.player(id).is_some()
            || self.player(id).is_some_and(|p| {
                let dungeon = wanderdelve_world::dungeons::place_of(&p.continent);
                dungeon != p.continent && self.copy_sizes.get(&p.continent) == Some(&1)
            })
    }

    fn save_progress(&mut self, id: i64, progress: &SavedProgress) {
        if let Some(saver) = &self.saver {
            saver.save_progress(
                id,
                wanderdelve_saves::Progress {
                    level: progress.level,
                    xp: progress.xp,
                    rested: progress.rested,
                    resting: progress.resting,
                    rested_at: stamp(time_of((self.clock)())),
                },
            );
        }
    }

    /// Others see the player at its new level.
    fn levelled(&mut self, id: i64, level: i64) {
        if let Some(mut p) = self.player_mut(id)
            && !p.class.is_empty()
        {
            p.level = level;
        }
        self.achievers.deeds.push(Deed::Check(id, &["level"]));
    }

    /// Those near where a mob is now and weren't near where it was see it come; those it's left
    /// lose it; and with `say`, those who still see it hear how it moves (Layer.placeMob).
    fn place_mob(&mut self, mob: &Seen, from: [f64; 3], yaw: f64, mv: &Move, say: bool) {
        let before = self.players_near(mob.continent, from);
        let update = ServerMessage::Moved(MovedFromServer {
            id: mob.id,
            at: mob.at,
            yaw,
            r#move: mv.clone(),
        });
        let after = self.players_near(mob.continent, mob.at);
        for &o in &after {
            if !before.contains(&o) {
                self.appear_to(o, mob.id);
            } else if say && !self.hides_from(o, mob.id) {
                self.tell(o, &update);
            }
        }
        for &o in before.iter().filter(|o| !after.contains(o)) {
            self.tell(o, &ServerMessage::Vanish(VanishFromServer { id: mob.id }));
        }
    }

    /// A dead mob came back where it was placed: those near see it, and those near only where it
    /// fell see its body go (Layer.comeBack).
    fn came_back(&mut self, mob: &Seen, fell_on: &str, fell: [f64; 3]) {
        let mut gone = self.players_near(fell_on, fell);
        for o in self.players_near(mob.continent, mob.at) {
            self.appear_to(o, mob.id);
            gone.retain(|&g| g != o);
        }
        for o in gone {
            self.tell(o, &ServerMessage::Vanish(VanishFromServer { id: mob.id }));
        }
    }

    fn new_mob_id(&mut self) -> i64 {
        self.last_mob_id -= 1;
        self.last_mob_id
    }

    /// A summon came: those near see it (Layer.addSummon).
    fn add_summon(&mut self, mob: &wanderdelve_combat::Unit) {
        for o in self.players_near(&mob.body.continent, mob.body.at) {
            self.appear_to(o, mob.id);
        }
    }

    /// A summon went: those near lose it (Layer.removeSummon).
    fn remove_summon(&mut self, mob: &Seen) {
        for o in self.players_near(mob.continent, mob.at) {
            self.tell(o, &ServerMessage::Vanish(VanishFromServer { id: mob.id }));
        }
    }
}

/// A moment combat keeps as the game's clock reads it, seconds.
fn seconds_of(t: Time) -> f64 {
    t.0 as f64 / 1e9
}

/// Whether a message refuses a player what it asked: a refusal, or an error in its log.
fn refusal(m: &ServerMessage) -> bool {
    match m {
        ServerMessage::Refused(_) => true,
        ServerMessage::Log(l) => l.kind == "error",
        _ => false,
    }
}

/// A character's saved professions as combat keeps them, by id.
pub(super) fn known_professions(saved: &[rails::KnownProfession]) -> BTreeMap<String, Known> {
    saved
        .iter()
        .map(|k| {
            let known = Known {
                skill: k.skill,
                rank: k.rank.clone(),
                recipes: k.recipes.iter().cloned().collect(),
                inspiration: k.inspiration,
                inspiration_at: k.inspiration_at.as_deref().and_then(parse_stamp),
            };
            (k.id.clone(), known)
        })
        .collect()
}

/// A profession as the save file keeps it.
fn saved_profession(id: &str, k: &Known) -> rails::KnownProfession {
    rails::KnownProfession {
        id: id.to_string(),
        skill: k.skill,
        rank: k.rank.clone(),
        recipes: k.recipes.iter().cloned().collect(),
        inspiration: k.inspiration,
        inspiration_at: k.inspiration_at.map(stamp),
    }
}

impl Layer {
    /// The world's graveyards on a continent, or else `spawn` when that's there, each standing on
    /// the ground.
    fn graveyards_on(&self, continent: &str, spawn: Option<(String, [f64; 2])>) -> Vec<Graveyard> {
        let at = |x: f64, z: f64| self.standing(continent, x, z).unwrap_or([x, 0.0, z]);
        let mut out: Vec<Graveyard> = self
            .world
            .graveyards
            .iter()
            .filter(|g| g.continent == continent)
            .map(|g| Graveyard {
                id: g.id.clone(),
                name: g.name.clone(),
                at: at(g.at[0], g.at[1]),
            })
            .collect();
        if out.is_empty()
            && let Some((on, spot)) = spawn
            && on == continent
        {
            out.push(Graveyard {
                id: Graveyard::SPAWN.into(),
                name: String::new(),
                at: at(spot[0], spot[1]),
            });
        }
        out
    }
}
