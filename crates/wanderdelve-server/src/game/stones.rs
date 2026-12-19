//! Travelling by Linkstone: a player who uses one is shown where it goes, and picks one of those to come
//! out by. Everything's checked again as it goes: where it stands, what the stone's connected to and
//! whether it can go at all.

use wanderdelve_nav::{NavGround, reaches, standing_on};
use wanderdelve_protocol::messages::{LinkPlace, LinkstoneFromServer, ServerMessage};
use wanderdelve_protocol::rails::Position;
use wanderdelve_saves::CameIn;
use wanderdelve_world::dungeons::{Dungeon, Place, place_of};
use wanderdelve_world::linkstones::Linkstone;

use super::Game;

/// What a Linkstone's key starts with, before its name.
pub const LINKSTONE_PREFIX: &str = "linkstone:";
/// How near a Linkstone's middle a player has to stand to use it, in feet: a little farther than
/// its app has it.
pub const LINKSTONE_REACH_FT: f64 = 18.0;
/// The nearest anyone comes out to a Linkstone's middle, in feet, clear of any holder.
const NEAREST_FT: f64 = 4.0;
/// How much nearer the stone each place that's tried is, in feet, and how many ways round it.
const NEARER_FT: f64 = 0.5;
const WAYS_ROUND: i32 = 16;

/// Where one who'd come out at `want`, round a stone at `stone`, can stand on `g`: there, or else as near
/// there toward the stone as it can walk to from by the stone and back, or else the same on another
/// side of it. `want` itself where there's nowhere.
fn clear_place(g: &dyn NavGround, stone: [f64; 3], want: [f64; 3]) -> [f64; 3] {
    let (dx, dz) = (want[0] - stone[0], want[2] - stone[2]);
    let (far, way) = (dx.hypot(dz).max(NEAREST_FT), dx.atan2(dz));
    let spot = |way: f64, far: f64| -> Option<[f64; 3]> {
        let (x, z) = (stone[0] + far * way.sin(), stone[2] + far * way.cos());
        let s = g.at(x, z).ok()??;
        Some([x, standing_on(g, &s, stone[1]), z])
    };
    for n in 0..WAYS_ROUND {
        // This way, then a little to each side in turn, round to the far side.
        let side = f64::from((n + 1) / 2) * if n % 2 == 0 { 1.0 } else { -1.0 };
        let way = way + side * std::f64::consts::TAU / f64::from(WAYS_ROUND);
        // It's told from a wall by a step out from there being clear.
        let Some((near, out)) = spot(way, NEAREST_FT).zip(spot(way, NEAREST_FT + NEARER_FT)) else {
            continue;
        };
        if !reaches(g, near, out) || !reaches(g, out, near) {
            continue;
        }
        let mut at = far;
        while at > NEAREST_FT {
            if let Some(p) = spot(way, at)
                && reaches(g, near, p)
                && reaches(g, p, near)
            {
                return p;
            }
            at -= NEARER_FT;
        }
        return near;
    }
    want
}

/// A dungeon's levels and how many it's for, as the list shows them.
fn about(d: &Dungeon) -> String {
    let levels = match d.levels {
        [a, b] if a == b => format!("Level {a}"),
        [a, b] => format!("Levels {a} to {b}"),
    };
    match d.players {
        1 => format!("{levels}, solo"),
        n => format!("{levels}, up to {n} players"),
    }
}

impl super::layer::Layer {
    /// Beside a Linkstone in the place `key`, and the way one put there faces.
    pub(super) fn beside(&self, s: &Linkstone, key: &str) -> Position {
        let (want, yaw) = s.beside();
        let ground = self.grounds.get(key);
        Position {
            continent: key.into(),
            at: ground.map_or(want, |g| clear_place(g.as_ref(), s.at, want)),
            yaw,
        }
    }

    /// Beside a character's return stone, the last it used out in the world, if that's still there.
    pub(super) fn by_return_stone(&self, id: i64) -> Option<Position> {
        let name = self.return_stones.get(&id)?;
        let mut lands = self.linkstones.iter().filter_map(|s| match &s.place {
            Place::Land(land) if self.world.has_continent(land) => Some((s, land)),
            _ => None,
        });
        let (s, land) = lands.find(|(s, _)| s.name == *name)?;
        Some(self.beside(s, land))
    }
}

impl Game {
    /// The Linkstone a key names, where a player is.
    fn linkstone_at(&self, id: i64, key: &str) -> Option<Linkstone> {
        let name = key.strip_prefix(LINKSTONE_PREFIX)?;
        let here = self.player(id)?.continent.clone();
        let at = |s: &&Linkstone| match &s.place {
            Place::Land(land) => *land == here,
            Place::Dungeon(dungeon) => place_of(&here) != here && dungeon == place_of(&here),
        };
        self.combat
            .state
            .linkstones
            .iter()
            .filter(at)
            .find(|s| s.name == name)
            .cloned()
    }

    /// The Linkstones `s` is connected to that the World has, as its list shows them to a player.
    fn places_from(&self, id: i64, s: &Linkstone) -> Vec<LinkPlace> {
        let to = self.combat.state.linkstones.iter().filter(|o| s.connects_to(o));
        let mut all: Vec<LinkPlace> = to.filter_map(|o| self.link_place(id, o)).collect();
        all.sort_by(|a, b| (&a.name, &a.key).cmp(&(&b.name, &b.key)));
        all
    }

    /// A Linkstone as a place for a player to go, or None for one on a Land the World hasn't got.
    fn link_place(&self, id: i64, s: &Linkstone) -> Option<LinkPlace> {
        let (place, about, why) = match &s.place {
            Place::Land(land) => {
                let land = self.world.continents.iter().find(|c| c.key == *land)?;
                (&land.name, String::new(), None)
            }
            Place::Dungeon(dungeon) => {
                let d = self.world.dungeons.get(dungeon)?;
                let why = match self.copy_in(id, dungeon) {
                    Some(_) => None,
                    None => self.kept_from(id, dungeon),
                };
                (&d.name, about(d), why)
            }
        };
        Some(LinkPlace {
            key: format!("{LINKSTONE_PREFIX}{}", s.name),
            name: s.title.clone().unwrap_or_else(|| place.clone()),
            about,
            why: why.unwrap_or_default(),
        })
    }

    /// The copy of `dungeon` a player's in, when it's in one.
    fn copy_in(&self, id: i64, dungeon: &str) -> Option<String> {
        let here = self.player(id)?.continent.clone();
        (here != dungeon && place_of(&here) == dungeon).then_some(here)
    }

    /// Why a player can't go anywhere by Linkstone now, or None when it can.
    fn kept_from_travel(&self, id: i64) -> Option<String> {
        if self.combat.fallen(id) {
            return Some(self.combat.dead_message(id).into());
        }
        let fighting = self.combat.in_combat(id, self.time());
        fighting.then(|| "You can't travel while you're in combat.".into())
    }

    /// The Linkstone a key names, if the player's by it, or else it's told why not.
    fn linkstone_by(&mut self, id: i64, key: &str) -> Option<Linkstone> {
        let Some(s) = self.linkstone_at(id, key) else {
            self.answer(id, "error", "You can't use that.");
            return None;
        };
        let at = self.player(id)?.at;
        if (s.at[0] - at[0]).hypot(s.at[2] - at[2]) > LINKSTONE_REACH_FT
            || (s.at[1] - at[1]).abs() > LINKSTONE_REACH_FT
        {
            self.answer(id, "error", "You're too far away.");
            return None;
        }
        Some(s)
    }

    /// Shows a player where a Linkstone goes (useObject).
    pub(super) fn use_linkstone(&mut self, id: i64, key: &str) {
        let Some(s) = self.linkstone_by(id, key) else {
            return;
        };
        let m = LinkstoneFromServer {
            key: key.into(),
            places: self.places_from(id, &s),
            why: self.kept_from_travel(id).unwrap_or_default(),
        };
        self.send(id, &ServerMessage::Linkstone(m));
    }

    /// Takes a player from the Linkstone `from` names to the one `to` does, if it can go.
    pub(super) fn travel(&mut self, id: i64, from: &str, to: &str) {
        let Some(s) = self.linkstone_by(id, from) else {
            return;
        };
        if let Some(why) = self.kept_from_travel(id) {
            self.answer(id, "error", &why);
            return;
        }
        let there = self.places_from(id, &s).into_iter().any(|p| p.key == to);
        let named = |o: &&Linkstone| to.strip_prefix(LINKSTONE_PREFIX) == Some(&o.name);
        let Some(to) = self
            .combat
            .state
            .linkstones
            .iter()
            .find(named)
            .filter(|_| there)
            .cloned()
        else {
            self.answer(id, "error", "That Linkstone doesn't go there.");
            return;
        };
        let went = match &to.place {
            Place::Land(land) => {
                self.arrive_by(id, land, &s, &to);
                Ok(())
            }
            // Between two in one dungeon, it stays in the copy it's in.
            Place::Dungeon(dungeon) => match self.copy_in(id, dungeon) {
                Some(key) => {
                    self.arrive_by(id, &key, &s, &to);
                    Ok(())
                }
                None => {
                    let came_in = CameIn {
                        dungeon: dungeon.clone(),
                        way: to.name.clone(),
                        stone: true,
                    };
                    self.come_into(id, came_in, |game, key| game.arrive_by(id, key, &s, &to))
                }
            },
        };
        match went {
            Ok(()) if matches!(s.place, Place::Land(_)) => self.keep_return_stone(id, &s.name),
            Ok(()) => {}
            Err(why) => self.answer(id, "error", &why),
        }
    }

    /// Keeps the Linkstone a player's just used out in the world as its return stone.
    fn keep_return_stone(&mut self, id: i64, name: &str) {
        self.combat.state.return_stones.insert(id, name.into());
        if let Some(saver) = self.saver() {
            saver.save_return_stone(id, name.into());
        }
    }

    /// Brings a player who's by Linkstone `from` out by `to`, in the place `key`.
    fn arrive_by(&mut self, id: i64, key: &str, from: &Linkstone, to: &Linkstone) {
        let Some((at, yaw)) = self.player(id).map(|p| (p.at, p.yaw)) else {
            return;
        };
        let (want, yaw) = to.arrival(from, at, yaw);
        let ground = self.combat.state.grounds.get(key);
        let at = ground.map_or(want, |g| clear_place(g.as_ref(), to.at, want));
        self.arrive(id, key, at, yaw);
    }
}
