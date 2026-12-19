//! Portals: a step into one end brings a player out at the other. The server goes by the steps it
//! accepts, so no one asks to go through; a portal that won't have a player stops it at its surface,
//! saying why.

use wanderdelve_protocol::messages::{CorrectFromServer, ServerMessage};
use wanderdelve_world::dungeons::{End, Way, place_of};

use super::Game;

/// How near where it came out a player's first report from there is, in feet. It's less than how
/// far that is from the portal, so one walking into it isn't taken for one who's come out.
const ARRIVED_FT: f64 = 2.5;

/// How long reports from before a player heard it went through are let go by, in seconds.
const HEARS_WITHIN: f64 = 2.0;

/// How long a player leaves off walking into a portal that won't have it before it's told why again,
/// in seconds.
const TRIES_AGAIN: f64 = 2.0;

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

    /// Takes a player whose next step, to `to`, goes into a portal through it, or stops it there and
    /// says why it can't go. False for a step into none.
    pub(super) fn walk_through(&mut self, id: i64, to: [f64; 3]) -> bool {
        let Some((key, from)) = self.player(id).map(|p| (p.continent.clone(), p.at)) else {
            return false;
        };
        let Some(into) = self.portal_between(&key, from, to) else {
            return false;
        };
        let refused = match &into.out {
            Some((land, end)) if self.world.has_continent(land) => {
                self.come_out(id, land, end);
                None
            }
            Some(_) => Some("That doesn't lead anywhere.".to_string()),
            None => self.enter_dungeon(id, &into.dungeon, &into.way).err(),
        };
        if let Some(why) = refused {
            self.stop_at_portal(id, &why);
        }
        true
    }

    /// Keeps a player where it stands, in front of a portal that won't have it, and tells it why,
    /// once for as long as it goes on walking into it.
    fn stop_at_portal(&mut self, id: i64, why: &str) {
        let now = self.seconds();
        let Some((back, last)) = self.player_mut(id).map(|mut p| {
            let last = std::mem::replace(&mut p.stopped_at_portal, now);
            (CorrectFromServer { at: p.at, yaw: p.yaw }, last)
        }) else {
            return;
        };
        self.send(id, &ServerMessage::Correct(back));
        if now - last >= TRIES_AGAIN {
            self.answer(id, "error", why);
        }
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
            for Way::Portal { id, inside, world } in &d.ways {
                let end = if within { inside } else { &world.end };
                if (within || world.land == key) && end.goes_in(from, to) {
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
        let at = end.clear();
        let until = self.seconds() + HEARS_WITHIN;
        self.put(id, key, at, end.yaw);
        if let Some(mut p) = self.player_mut(id) {
            p.came_out = Some(CameOut { at, until });
        }
    }
}
