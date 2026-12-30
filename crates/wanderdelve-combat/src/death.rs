//! Death (death.go): a player whose health runs out lies dead where it fell, until it lets go of
//! its body or RELEASE_AFTER passes. Then it's a ghost at the nearest graveyard: faster, and
//! nothing attacks it or can be done by it. It comes back to life near its body, or at a
//! graveyard's spirit healer, weak for a while from WEAK_FROM.
//!
//! Combat keeps each player's death on its unit. The server keeps the graveyards, how a player and
//! a ghost's body are shown, and saving them, through the state's hooks; it asks combat with
//! release_for, resurrect_for and accept_for as a player does, and calls release_due each tick.

use wanderdelve_protocol::messages::{
    Corpse as ShownCorpse, DeathFromServer, DiedFromServer, GraveyardsFromServer, Move, MovedFromServer,
    NamedSpot, ResurrectOfferFromServer, ServerMessage, TeleportFromServer,
};
use wanderdelve_rules::combat::{GHOST_ID, WEAKNESS_ID};

use crate::combat::Combat;
use crate::state::CombatState;
use crate::time::{Duration, MINUTE, Time, secs};
use crate::unit::{Held, StatusKey};

/// How long a player lies dead before it's let go of its body anyway.
pub const RELEASE_AFTER: Duration = 6 * MINUTE;
/// How near its body a ghost has to be to come back there.
pub const CORPSE_REACH_FT: f64 = 120.0;
/// How near a graveyard a ghost has to be to ask its spirit healer.
pub const HEALER_REACH_FT: f64 = 30.0;
/// The share of health, and of resources that fill, a player comes back with.
pub const RESURRECT_SHARE: f64 = 0.5;
/// The first level that comes back weak from the spirit healer.
pub const WEAK_FROM: i64 = 11;
/// The longest weakness, in minutes.
pub const WEAK_MOST: i64 = 10;
/// How long a player has to accept being brought back to life.
pub const OFFER_LASTS: Duration = MINUTE;
/// Of each piece's most durability, as you die (durability.go's deathWear).
pub const DEATH_WEAR: f64 = 0.1;
/// Of each worn piece's most, back at a spirit healer (durability.go's healerWear).
pub const HEALER_WEAR: f64 = 0.25;
/// Corpse ids start past every mob's id, below zero: a ghost's body is CORPSE_IDS less its id.
pub const CORPSE_IDS: i64 = -1 << 40;

/// Whether a player's alive, dead where it fell, or a ghost.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Life {
    #[default]
    Alive,
    Dead,
    Ghost,
}

impl Life {
    /// How it's kept: "" alive, "dead" or "ghost".
    pub fn kept(self) -> &'static str {
        match self {
            Life::Alive => "",
            Life::Dead => "dead",
            Life::Ghost => "ghost",
        }
    }
}

/// Where a ghost's body lies.
#[derive(Debug, Clone, PartialEq)]
pub struct Corpse {
    pub continent: String,
    pub at: [f64; 3],
}

/// Someone bringing a fallen player back to life, until it accepts or `until` passes.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub from: i64,
    pub share: f64,
    pub until: Time,
}

/// A player's death: its state, when it died, where its body lies once it's a ghost, and who's
/// offered to bring it back.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Death {
    pub state: Life,
    pub died_at: Time,
    pub corpse: Option<Corpse>,
    pub offer: Option<Offer>,
}

impl Death {
    /// Whether it's dead or a ghost (Player.fallen).
    pub fn fallen(&self) -> bool {
        self.state != Life::Alive
    }
}

/// A place ghosts go: a graveyard, or the spawn point serving as one.
#[derive(Debug, Clone, PartialEq)]
pub struct Graveyard {
    pub id: String,
    pub name: String,
    pub at: [f64; 3],
}

impl Graveyard {
    /// The id of the spawn point serving as a graveyard.
    pub const SPAWN: &str = "spawn";

    /// How far from it ghosts arriving land: as far as from a spawn, where it's the spawn.
    pub fn spread(&self) -> f64 {
        if self.id == Self::SPAWN {
            wanderdelve_world::SPAWN_SPREAD_FT
        } else {
            wanderdelve_world::PLACE_SPREAD_FT
        }
    }
}

/// A player's death as it's kept between visits, or None while it's alive (Player.deathKept).
#[derive(Debug, Clone, PartialEq)]
pub struct KeptDeath {
    /// "dead" or "ghost".
    pub state: String,
    pub died_at: Time,
    pub corpse: Option<Corpse>,
}

/// The id a ghost's body is shown with.
pub fn corpse_id(player: i64) -> i64 {
    CORPSE_IDS - player
}

fn horizontal_distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

impl<S: CombatState> Combat<S> {
    /// A player's death, as it stands.
    pub fn death(&self, id: i64) -> Option<&Death> {
        self.units.get(&id).filter(|u| u.player).map(|u| &u.death)
    }

    /// Whether a player is dead or a ghost.
    pub fn fallen(&self, id: i64) -> bool {
        self.death(id).is_some_and(Death::fallen)
    }

    /// What a fallen player hears when it tries to do something.
    pub fn dead_message(&self, id: i64) -> &'static str {
        if self.death(id).is_some_and(|d| d.state == Life::Ghost) {
            return "You can't do that while you're a ghost.";
        }
        "You can't do that while you're dead."
    }

    /// The graveyard nearest a player, or None when its continent has none.
    pub fn nearest_graveyard(&self, id: i64) -> Option<Graveyard> {
        let at = self.units.get(&id)?.body.at;
        let mut best: Option<Graveyard> = None;
        for g in self.state.graveyards(id) {
            if best
                .as_ref()
                .is_none_or(|b| horizontal_distance(g.at, at) < horizontal_distance(b.at, at))
            {
                best = Some(g);
            }
        }
        best
    }

    /// The graveyards message for a player's continent.
    pub fn graveyards_for(&self, id: i64) -> ServerMessage {
        ServerMessage::Graveyards(GraveyardsFromServer {
            graveyards: self
                .state
                .graveyards(id)
                .into_iter()
                .map(|g| NamedSpot {
                    id: g.id,
                    name: g.name,
                    at: g.at,
                })
                .collect(),
        })
    }

    /// Tells a player whether it's alive, dead or a ghost.
    pub fn send_death(&mut self, id: i64, now: Time) {
        let Some(d) = self.death(id) else {
            return;
        };
        let mut m = DeathFromServer {
            state: d.state.kept().to_string(),
            corpse: d.corpse.as_ref().map(|c| ShownCorpse {
                continent: c.continent.clone(),
                at: c.at,
            }),
            release_in: 0.0,
        };
        match d.state {
            Life::Alive => m.state = "alive".to_string(),
            Life::Dead => {
                m.release_in = secs(d.died_at.add(RELEASE_AFTER).sub(now)).ceil().max(0.0);
            }
            Life::Ghost => {}
        }
        self.send(id, &ServerMessage::Death(m));
    }

    /// Puts a player somewhere else, as the layer's teleport does: it stops what it was doing, its
    /// movement checks start over, and it and those near hear (Layer.teleport).
    pub fn teleport(&mut self, id: i64, continent: &str, at: [f64; 3]) {
        self.stop_cast(id);
        self.stop_attacking(id);
        let now = self.now();
        self.state.teleported(id, now);
        let still = Move {
            gait: "run".to_string(),
            ..Move::default()
        };
        let Some(u) = self.units.get_mut(&id) else {
            return;
        };
        u.body.continent = continent.to_string();
        u.body.at = at;
        u.body.mv = still.clone();
        u.relocations += 1;
        let yaw = u.body.yaw;
        let own = ServerMessage::Teleport(TeleportFromServer {
            continent: continent.to_string(),
            at,
            yaw,
        });
        let seen = ServerMessage::Moved(MovedFromServer {
            id,
            at,
            yaw,
            r#move: still,
        });
        self.state.relocate(id, continent, at, &own, &seen);
    }

    /// A player's health running out, once the tick that did it is done: it lies where it fell,
    /// stops what it was doing and loses what it held but what its class gives it for good and
    /// what's kept through death (Layer.fallDead).
    pub(crate) fn fall_dead(&mut self, id: i64, now: Time) {
        let Some(u) = self.units.get(&id) else {
            return;
        };
        if !u.player || u.death.fallen() {
            return;
        }
        self.stop_cast(id);
        self.stop_attacking(id);
        for key in self.status_keys(id) {
            let kept = self.units[&id]
                .statuses
                .get(&key)
                .is_some_and(|h| h.granted || h.def.kept_through_death);
            if !kept {
                self.remove_status(id, &key);
            }
        }
        self.set_health(id, 0.0);
        let Some(u) = self.units.get_mut(&id) else {
            return;
        };
        u.death = Death {
            state: Life::Dead,
            died_at: now,
            corpse: None,
            offer: None,
        };
        u.body.mv = Move {
            gait: "run".to_string(),
            ..Move::default()
        };
        self.state.acted(id, "you died");
        self.answer(id, "status", "You died.");
        self.state.fall_dead(id, now);
        self.fail_quests_on_death(id);
        self.wear_share(id, DEATH_WEAR);
        self.tell_of(id, &ServerMessage::Died(DiedFromServer { id, yielded: false }));
        self.send_death(id, now);
        self.changed_death(id);
    }

    /// Tells the state a player's death changed.
    fn changed_death(&mut self, id: i64) {
        if let Some(d) = self.death(id).cloned() {
            self.state.death_changed(id, &d);
        }
    }

    /// Lets a dead player go of its body: it's a ghost at the graveyard nearest it, or where it is
    /// when its continent has none (Layer.release), or where the server sends it from a dungeon.
    /// One that came into a dungeon by a Linkstone comes back to life by it.
    pub fn release_body(&mut self, id: i64, now: Time) {
        let back = self.state.revives_at(id);
        let Some(u) = self.units.get_mut(&id) else {
            return;
        };
        if u.death.state != Life::Dead {
            return;
        }
        if let Some((continent, at, yaw)) = back {
            u.body.yaw = yaw;
            self.resurrect(id, &continent, at, RESURRECT_SHARE, false, now);
            return;
        }
        u.death.state = Life::Ghost;
        let corpse = Corpse {
            continent: u.body.continent.clone(),
            at: u.body.at,
        };
        u.death.corpse = Some(corpse.clone());
        let at = u.body.at;
        self.changed_death(id);
        self.put_on(id, GHOST_ID, 0, now);
        let there = || Some((corpse.continent.clone(), self.nearest_graveyard(id)?));
        let (continent, at) = match self.state.releases_to(id).or_else(there) {
            Some((continent, g)) => {
                let at = self.state.arrival(&continent, g.at, g.spread());
                (continent, at)
            }
            None => (corpse.continent.clone(), at),
        };
        self.teleport(id, &continent, at);
        self.state.reshow(id);
        self.state.show_body(id, &corpse, false);
        self.send_death(id, now);
    }

    /// Puts a ghost's body somewhere else, as when the place it lay in is gone.
    pub fn move_corpse(&mut self, id: i64, to: Corpse) {
        let Some(u) = self.units.get_mut(&id) else {
            return;
        };
        let Some(was) = u.death.corpse.replace(to.clone()) else {
            u.death.corpse = None;
            return;
        };
        self.state.show_body(id, &was, true);
        self.changed_death(id);
        self.state.show_body(id, &to, false);
        self.send_death(id, self.now());
    }

    /// A player asking to let go of its body.
    pub fn release_for(&mut self, id: i64) {
        if self.death(id).is_none_or(|d| d.state != Life::Dead) {
            self.answer(id, "error", "You aren't dead.");
            return;
        }
        let now = self.now();
        self.release_body(id, now);
    }

    /// A ghost asking to come back to life: where it stands, near its body, or with `healer`, at
    /// the spirit healer of the graveyard it's at.
    pub fn resurrect_for(&mut self, id: i64, healer: bool) {
        let Some(u) = self.units.get(&id).filter(|u| u.player) else {
            return;
        };
        if u.death.state != Life::Ghost {
            self.answer(id, "error", "You aren't a ghost.");
            return;
        }
        let now = self.now();
        let (continent, at) = (u.body.continent.clone(), u.body.at);
        if !healer {
            match &u.death.corpse {
                Some(c) if c.continent == continent && crate::distance(c.at, at) <= CORPSE_REACH_FT => {
                    let on = c.continent.clone();
                    self.resurrect(id, &on, at, RESURRECT_SHARE, false, now);
                }
                _ => self.answer(id, "error", "You need to be nearer your body."),
            }
            return;
        }
        match self.nearest_graveyard(id) {
            Some(g) if horizontal_distance(g.at, at) <= HEALER_REACH_FT => {}
            _ => {
                self.answer(id, "error", "You need to be at a graveyard's spirit healer.");
                return;
            }
        }
        self.resurrect(id, &continent, at, RESURRECT_SHARE, true, now);
        self.wear_share(id, HEALER_WEAR);
        self.answer(id, "status", "Your gear has lost a quarter of its durability.");
    }

    /// Brings fallen player `id` back to life where it lies, whole, and says whether it did.
    pub fn revive_where_lying(&mut self, id: i64) -> bool {
        if !self.fallen(id) {
            return false;
        }
        let Some((continent, at)) = self.lies_at(id) else {
            return false;
        };
        let now = self.now();
        self.resurrect(id, &continent, at, 1.0, false, now);
        true
    }

    /// Brings a dead player or ghost back to life at a place, with `share` of its health and of
    /// the resources that fill, and weak when it came back at a spirit healer from WEAK_FROM
    /// (Layer.resurrect).
    pub fn resurrect(&mut self, id: i64, continent: &str, at: [f64; 3], share: f64, weak: bool, now: Time) {
        if !self.units.contains_key(&id) {
            return;
        }
        self.take_off(id, &StatusKey::new(GHOST_ID, id));
        if let Some(c) = self.death(id).and_then(|d| d.corpse.clone()) {
            self.state.show_body(id, &c, true);
        }
        let Some(u) = self.units.get_mut(&id) else {
            return;
        };
        u.death = Death::default();
        let most = u.max_health;
        self.changed_death(id);
        self.set_health(id, (most * share).max(1.0));
        let resources = self
            .units
            .get(&id)
            .and_then(|u| u.fighter.as_ref())
            .filter(|f| f.class.is_some())
            .map(|f| f.own_resources());
        if let Some(resources) = resources {
            for r in resources {
                let pool = self.pool(id, &r);
                if let Some(f) = self.units.get_mut(&id).and_then(|u| u.fighter.as_mut()) {
                    f.resources.insert(r.key.clone(), pool.rest.min(pool.max * share));
                }
            }
            if let Some(f) = self.units.get_mut(&id).and_then(|u| u.fighter.as_mut()) {
                f.res_changed = true;
            }
        }
        let level = self
            .units
            .get(&id)
            .and_then(|u| u.fighter.as_ref())
            .map_or(0, |f| f.level);
        if weak && level >= WEAK_FROM {
            let minutes = (level - WEAK_FROM + 1).min(WEAK_MOST);
            self.put_on(id, WEAKNESS_ID, minutes * MINUTE, now);
        }
        self.teleport(id, continent, at);
        self.state.reshow(id);
        let u = &self.units[&id];
        let m = ServerMessage::Health(wanderdelve_protocol::messages::HealthFromServer {
            id,
            health: u.health.round(),
            max_health: u.max_health,
        });
        self.tell_of(id, &m);
        self.answer(id, "status", "You come back to life.");
        self.send_death(id, now);
    }

    /// The player whose body has that id, if it's a ghost's (Layer.corpseOf).
    pub fn body_of(&self, body: i64) -> Option<i64> {
        let p = CORPSE_IDS - body;
        let d = self.death(p)?;
        (d.state == Life::Ghost && d.corpse.is_some()).then_some(p)
    }

    /// Asks a fallen player whether it wants to come back to life with `health` percent of its
    /// health, from `from`'s ability.
    pub(crate) fn offer_resurrect(&mut self, from: i64, on: i64, health: f64, now: Time) {
        if !self.fallen(on) {
            return;
        }
        let share = if health > 0.0 {
            health.min(100.0) / 100.0
        } else {
            RESURRECT_SHARE
        };
        let name = self
            .units
            .get(&from)
            .map(|u| u.body.name.clone())
            .unwrap_or_default();
        if let Some(u) = self.units.get_mut(&on) {
            u.death.offer = Some(Offer {
                from,
                share,
                until: now.add(OFFER_LASTS),
            });
        }
        let m = ServerMessage::ResurrectOffer(ResurrectOfferFromServer {
            from,
            name,
            expires_in: secs(OFFER_LASTS),
        });
        self.send(on, &m);
    }

    /// A fallen player accepting, or turning down, being brought back to life: it comes back where
    /// its body lies.
    pub fn accept_for(&mut self, id: i64, accept: bool) {
        let now = self.now();
        let Some(u) = self.units.get_mut(&id).filter(|u| u.player) else {
            return;
        };
        let o = u.death.offer.take();
        if !accept {
            return;
        }
        let fallen = u.death.fallen();
        let Some(o) = o.filter(|o| fallen && !now.after(o.until)) else {
            self.answer(id, "error", "No one's bringing you back to life.");
            return;
        };
        let Some((continent, at)) = self.lies_at(id) else {
            return;
        };
        self.resurrect(id, &continent, at, o.share, false, now);
    }

    /// Puts one of the statuses every class has on a player, for `lasts`, or until it's taken off
    /// when that's 0 (Layer.putOn).
    pub(crate) fn put_on(&mut self, id: i64, status: &str, lasts: Duration, now: Time) {
        let Some(class) = self.units.get(&id).and_then(|u| u.class()).cloned() else {
            return;
        };
        let Some(s) = class.status(status) else {
            return;
        };
        let mut held = Held::new(
            std::sync::Arc::new(s.clone()),
            &class.id,
            Some(class.clone()),
            now,
        );
        if lasts > 0 {
            held.until = now.add(lasts);
        }
        self.add_status(id, StatusKey::new(status, id), held, now);
    }

    /// Lets go of the bodies of those who've lain dead long enough.
    pub fn release_due(&mut self, now: Time) {
        for id in self.player_ids() {
            if self
                .death(id)
                .is_some_and(|d| d.state == Life::Dead && !now.before(d.died_at.add(RELEASE_AFTER)))
            {
                self.release_body(id, now);
            }
        }
    }

    /// A player's death, to keep, or None while it's alive.
    pub fn death_kept(&self, id: i64) -> Option<KeptDeath> {
        let d = self.death(id).filter(|d| d.fallen())?;
        Some(KeptDeath {
            state: d.state.kept().to_string(),
            died_at: d.died_at,
            corpse: d.corpse.clone(),
        })
    }

    /// Puts back a player's death as it enters: dead where it lies, or a ghost.
    pub fn restore_death(&mut self, id: i64, kept: Option<&KeptDeath>, now: Time) {
        let Some(k) = kept else {
            return;
        };
        let state = match k.state.as_str() {
            "dead" => Life::Dead,
            "ghost" => Life::Ghost,
            _ => return,
        };
        let Some(u) = self.units.get_mut(&id) else {
            return;
        };
        u.death.state = state;
        u.death.died_at = k.died_at;
        if let Some(c) = &k.corpse {
            u.death.corpse = Some(c.clone());
        }
        if state == Life::Ghost && u.death.corpse.is_none() {
            u.death.corpse = Some(Corpse {
                continent: u.body.continent.clone(),
                at: u.body.at,
            });
        }
        u.health = 0.0;
        self.changed_death(id);
        if state == Life::Ghost {
            self.put_on(id, GHOST_ID, 0, now);
        }
    }
}
