//! Portals: a step into one end brings a player out at the other. The server goes by the steps it
//! accepts, so no one asks to go through; a portal that won't have a player stops it at its surface,
//! and so does an open end nothing's joined to. An end the World joins to a Linkstone brings a
//! player out beside the stone.
//! Each app's told which portals won't have its player and why, so it says so itself.

use wanderdelve_combat::death::Corpse;
use wanderdelve_protocol::messages::{CorrectFromServer, PortalsFromServer, ServerMessage, ShutPortal};
use wanderdelve_world::dungeons::{End, Way, place_of};

use super::Game;

/// How near where it came out a player's first report from there is, in feet. It's less than how
/// far that is from the portal, so one walking into it isn't taken for one who's come out.
const ARRIVED_FT: f64 = 2.5;

/// How long reports from before a player heard it went through are let go by, in seconds.
const HEARS_WITHIN: f64 = 2.0;

/// How often players are told which portals won't have them, in seconds.
const TELLS_EVERY: f64 = 0.5;

/// Where a player has just come out of a portal, and till when reports from elsewhere are ones it
/// sent before it heard.
#[derive(Debug, Clone, Copy)]
pub(super) struct CameOut {
    at: [f64; 3],
    until: f64,
}

/// A portal a step goes into.
struct Into {
    dungeon: String,
    way: String,
    /// The Land's end, for one walked out of the dungeon by.
    out: Option<(String, End)>,
}

impl Game {
    /// Whether a report is from before the player heard it had gone through a portal. Its two ends
    /// can be so near each other that such a step would count as one back through it.
    pub(super) fn still_going_through(&mut self, id: i64, at: [f64; 3], now: f64) -> bool {
        let Some(mut p) = self.player_mut(id) else {
            return false;
        };
        let Some(out) = p.came_out else {
            return false;
        };
        let arrived = (at[0] - out.at[0]).hypot(at[2] - out.at[2]) <= ARRIVED_FT;
        if arrived || now >= out.until {
            p.came_out = None;
            return false;
        }
        true
    }

    /// Takes a player whose next step, to `to`, goes into a portal through it, or stops it there if it
    /// can't go. False for a step into none. A hireling's body is stopped at every portal: it comes
    /// and goes with its leader.
    pub(super) fn walk_through(&mut self, id: i64, to: [f64; 3]) -> bool {
        let Some((key, from)) = self.player(id).map(|p| (p.continent.clone(), p.at)) else {
            return false;
        };
        let hireling = super::hiring::is_hireling(id);
        let Some(into) = self.portal_between(&key, from, to) else {
            let world = self.world.clone();
            let mut to_stones = world.stone_portals.iter().filter(|j| j.end.is_in(&key));
            if let Some(j) = to_stones.find(|j| j.end.end.touches(from, to)) {
                if hireling {
                    self.stop_at_portal(id);
                    return true;
                }
                if let Err(why) = self.out_by_stone(id, j) {
                    self.stop_at_portal(id);
                    self.answer(id, "error", &why);
                }
                return true;
            }
            let mut dormant = self.world.dormant.iter().filter(|e| e.is_in(&key));
            if dormant.any(|e| e.end.touches(from, to)) {
                self.stop_at_portal(id);
                return true;
            }
            return false;
        };
        if hireling {
            self.stop_at_portal(id);
            return true;
        }
        let through = match &into.out {
            Some((land, end)) if self.world.has_continent(land) => {
                self.come_out(id, land, end);
                true
            }
            Some(_) => false,
            None => {
                let entered = self.enter_dungeon(id, &into.dungeon, &into.way).is_ok();
                if entered {
                    self.come_back_at_the_door(id);
                }
                entered
            }
        };
        if !through {
            self.stop_at_portal(id);
        }
        true
    }

    /// Brings a ghost that's just come into the copy its body lies in back to life where it stands,
    /// at the door, its body with it, so it doesn't run through the dungeon for it.
    fn come_back_at_the_door(&mut self, id: i64) {
        let Some(u) = self.combat.get(id) else {
            return;
        };
        let (continent, at) = (u.body.continent.clone(), u.body.at);
        let ghost = u.death.state == wanderdelve_combat::death::Life::Ghost;
        if !ghost || u.death.corpse.as_ref().is_none_or(|c| c.continent != continent) {
            return;
        }
        self.combat.move_corpse(id, Corpse { continent, at });
        self.combat.resurrect_for(id, false);
    }

    /// Keeps a player where it stands, in front of a portal that won't have it. Its app stops it
    /// itself once it's been told the portal's shut, so this is for one that's only just shut.
    fn stop_at_portal(&mut self, id: i64) {
        let back = self
            .player(id)
            .map(|p| CorrectFromServer { at: p.at, yaw: p.yaw });
        if let Some(back) = back {
            self.send(id, &ServerMessage::Correct(back));
        }
        self.tell_shut_to(id);
    }

    /// Tells each player which portals on its continent won't have it now, when that's changed.
    pub(super) fn tell_shut_portals(&mut self, now: f64) {
        if self.world.dungeons.is_empty() || now - self.copies.told_shut < TELLS_EVERY {
            return;
        }
        self.copies.told_shut = now;
        let mut query = self.combat.state.ecs.query::<&super::Player>();
        let players: Vec<i64> = query.iter().map(|p| p.id).collect();
        drop(query);
        for id in players {
            self.tell_shut_to(id);
        }
    }

    /// Tells a player which portals on its continent won't have it now, if that's changed.
    fn tell_shut_to(&mut self, id: i64) {
        let Some(continent) = self.player(id).map(|p| p.continent.clone()) else {
            return;
        };
        let shut = self.shut_to(id, &continent);
        let Some(mut p) = self.player_mut(id) else {
            return;
        };
        // Its app has them all open as it comes to a continent.
        let same = match p.shut_portals.0 == continent {
            true => p.shut_portals.1 == shut,
            false => shut.is_empty(),
        };
        p.shut_portals = (continent, shut.clone());
        drop(p);
        if !same {
            self.send(id, &ServerMessage::Portals(PortalsFromServer { shut }));
        }
    }

    /// The portals on a continent that won't have a player, and why.
    fn shut_to(&self, id: i64, continent: &str) -> Vec<ShutPortal> {
        let mut out = Vec::new();
        for d in self.world.dungeons.values() {
            let here = |w: &&Way| {
                let Way::Portal { world, .. } = w;
                world.land == continent
            };
            let mut ways = d.ways.iter().filter(here).peekable();
            if ways.peek().is_none() {
                continue;
            }
            if let Some(why) = self.kept_from(id, &d.id) {
                out.extend(ways.map(|w| ShutPortal {
                    dungeon: d.id.clone(),
                    portal: w.id().into(),
                    why: why.clone(),
                }));
            }
        }
        out
    }

    /// The portal a step in the place `key` goes into, if any.
    fn portal_between(&self, key: &str, from: [f64; 3], to: [f64; 3]) -> Option<Into> {
        let dungeon = place_of(key);
        let within = dungeon != key;
        for d in self
            .world
            .dungeons
            .values()
            .filter(|d| !within || d.id == dungeon)
        {
            for Way::Portal {
                id, inside, world, ..
            } in &d.ways
            {
                let end = if within { inside } else { &world.end };
                if (within || world.land == key) && end.touches(from, to) {
                    return Some(Into {
                        dungeon: d.id.clone(),
                        way: id.clone(),
                        out: within.then(|| (world.land.clone(), world.end)),
                    });
                }
            }
        }
        None
    }

    /// Puts a player in the place `key`, in front of the end of a portal there and facing away.
    pub(super) fn come_out(&mut self, id: i64, key: &str, end: &End) {
        self.arrive(id, key, end.clear(), end.yaw);
    }

    /// Puts a player at `at` in the place `key`, letting go by its reports from before it hears.
    pub(super) fn arrive(&mut self, id: i64, key: &str, at: [f64; 3], yaw: f64) {
        let until = self.seconds() + HEARS_WITHIN;
        self.put(id, key, at, yaw);
        if let Some(mut p) = self.player_mut(id) {
            p.came_out = Some(CameOut { at, until });
        }
    }
}
