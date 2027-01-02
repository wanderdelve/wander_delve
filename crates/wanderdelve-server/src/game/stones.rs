//! Travelling by Linkstone: a player who uses one is shown where it goes, and picks one of those to come
//! out by. Everything's checked again as it goes: where it stands, what the stone's connected to and
//! whether it can go at all.

use wanderdelve_nav::NavGround;
use wanderdelve_protocol::messages::{LinkPlace, LinkstoneFromServer, ServerMessage};
use wanderdelve_protocol::rails::Position;
use wanderdelve_saves::CameIn;
use wanderdelve_world::dungeons::{Dungeon, Place, place_of};
use wanderdelve_world::joins::StonePortal;
use wanderdelve_world::linkstones::Linkstone;

use super::Game;

/// What a Linkstone's key starts with, before its name.
pub const LINKSTONE_PREFIX: &str = "linkstone:";
/// What a portal end's key in a stone's list starts with, before its name.
pub const PORTAL_PREFIX: &str = "portal:";
/// How near a Linkstone's middle a player has to stand to use it, in feet: a little farther than
/// its app has it.
pub const LINKSTONE_REACH_FT: f64 = 18.0;
/// The nearest anyone comes out to a Linkstone's middle, in feet, clear of any holder.
const NEAREST_FT: f64 = 4.0;

/// Where one who'd come out at `want`, round a stone at `stone`, can stand on `g` (clear_place),
/// or `want` itself where there's nowhere.
fn clear_place(g: &dyn NavGround, stone: [f64; 3], want: [f64; 3]) -> [f64; 3] {
    wanderdelve_nav::clear_place(g, stone, want, NEAREST_FT).unwrap_or(want)
}

/// A dungeon's levels and how many it's for, as the list shows them.
fn about(d: &Dungeon) -> String {
    let levels = match d.levels {
        [a, b] if a == b => format!("Level {a}"),
        [a, b] => format!("Levels {a} to {b}"),
    };
    match d.players() {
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
    /// The Linkstone a key names, where a player is, unless it's dormant.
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
            .find(|s| s.name == name && !s.dormant)
            .cloned()
    }

    /// The Linkstones `s` is connected to that the World has, and the portal ends joined to it, as its
    /// list shows them to a player.
    fn places_from(&self, id: i64, s: &Linkstone) -> Vec<LinkPlace> {
        let to = self.combat.state.linkstones.iter().filter(|o| s.connects_to(o));
        let mut all: Vec<LinkPlace> = to.filter_map(|o| self.link_place(id, o)).collect();
        let ends = self.world.stone_portals.iter().filter(|j| j.stone == s.name);
        all.extend(ends.filter_map(|j| self.portal_place(id, j)));
        all.sort_by(|a, b| (&a.name, &a.key).cmp(&(&b.name, &b.key)));
        all
    }

    /// A Linkstone as a place for a player to go, or None for one on a Land the World hasn't got.
    fn link_place(&self, id: i64, s: &Linkstone) -> Option<LinkPlace> {
        let (place, about, why) = self.place_shown(id, &s.place)?;
        Some(LinkPlace {
            key: format!("{LINKSTONE_PREFIX}{}", s.name),
            name: s.title.clone().unwrap_or(place),
            about,
            why: why.unwrap_or_default(),
        })
    }

    /// A portal end joined to a stone as a place for a player to go, or None for one on a Land the
    /// World hasn't got.
    fn portal_place(&self, id: i64, j: &StonePortal) -> Option<LinkPlace> {
        let (name, about, why) = self.place_shown(id, &j.end.place)?;
        Some(LinkPlace {
            key: format!("{PORTAL_PREFIX}{}", j.end.name),
            name,
            about,
            why: why.unwrap_or_default(),
        })
    }

    /// A place's name, what more's said of it and why a player can't go there now, or None for a
    /// Land the World hasn't got.
    fn place_shown(&self, id: i64, place: &Place) -> Option<(String, String, Option<String>)> {
        match place {
            Place::Land(land) => {
                let land = self.world.continents.iter().find(|c| c.key == *land)?;
                Some((land.name.clone(), String::new(), None))
            }
            Place::Dungeon(dungeon) => {
                let d = self.world.dungeons.get(dungeon)?;
                let why = match self.copy_in(id, dungeon) {
                    Some(_) => None,
                    None => self.kept_from(id, dungeon),
                };
                Some((d.name.clone(), about(d), why))
            }
        }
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
        if let Some(name) = to.strip_prefix(PORTAL_PREFIX) {
            let joined = self
                .world
                .stone_portals
                .iter()
                .find(|j| j.stone == s.name && j.end.name == name);
            let Some(j) = joined.filter(|_| there).cloned() else {
                self.answer(id, "error", "That Linkstone doesn't go there.");
                return;
            };
            let went = self.travel_to_portal(id, &j);
            return self.went_by(id, &s, went);
        }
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
        self.went_by(id, &s, went);
    }

    /// Keeps stone `s` as a player's return stone once it's gone by it from out in the world, or says
    /// why it couldn't go.
    fn went_by(&mut self, id: i64, s: &Linkstone, went: Result<(), String>) {
        match went {
            Ok(()) if matches!(s.place, Place::Land(_)) => self.keep_return_stone(id, &s.name),
            Ok(()) => {}
            Err(why) => self.answer(id, "error", &why),
        }
    }

    /// Puts a player in front of portal end `j`, in its copy of the dungeon it's in, as if it had
    /// walked through it; or says why it can't go.
    fn travel_to_portal(&mut self, id: i64, j: &StonePortal) -> Result<(), String> {
        let end = j.end.end;
        match &j.end.place {
            Place::Land(land) => {
                self.come_out(id, land, &end);
                Ok(())
            }
            Place::Dungeon(dungeon) => match self.copy_in(id, dungeon) {
                Some(key) => {
                    self.come_out(id, &key, &end);
                    Ok(())
                }
                None => {
                    let came_in = CameIn {
                        dungeon: dungeon.clone(),
                        way: j.end.name.clone(),
                        stone: false,
                    };
                    self.come_into(id, came_in, |game, key| game.come_out(id, key, &end))
                }
            },
        }
    }

    /// Brings a player who's walked into portal end `j` out beside the stone it's joined to, in its
    /// copy of the dungeon the stone's in; or says why it can't go.
    pub(super) fn out_by_stone(&mut self, id: i64, j: &StonePortal) -> Result<(), String> {
        let stones = &self.combat.state.linkstones;
        let s = stones
            .iter()
            .find(|s| s.name == j.stone)
            .cloned()
            .ok_or("That doesn't lead anywhere.")?;
        let beside = |game: &mut Game, key: &str| {
            let p = game.combat.state.beside(&s, key);
            game.arrive(id, key, p.at, p.yaw);
        };
        match &s.place {
            Place::Land(land) if self.world.has_continent(land) => {
                beside(self, land);
                Ok(())
            }
            Place::Land(_) => Err("That doesn't lead anywhere.".into()),
            Place::Dungeon(dungeon) => match self.copy_in(id, dungeon) {
                Some(key) => {
                    beside(self, &key);
                    Ok(())
                }
                None => {
                    let came_in = CameIn {
                        dungeon: dungeon.clone(),
                        way: s.name.clone(),
                        stone: true,
                    };
                    self.come_into(id, came_in, beside)
                }
            },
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
