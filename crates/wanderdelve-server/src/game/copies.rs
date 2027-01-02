//! Dungeons' copies: each a place of its own, apart from every other copy, with its own mobs, loot
//! and bodies. A copy is kept as a continent is, under a key of its own, its dungeon's id and a
//! number, so whatever tells continents apart tells copies apart. The copies of a dungeon share its
//! ground and what's read from it.
//!
//! A party has one copy of a dungeon between them, and a character in no party one of its own. Only
//! those a copy belongs to get into it, and only as many at once as its size allows. A copy is of
//! one of its dungeon's sizes, and has only that size's units.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use wanderdelve_combat::PlaceObjects;
use wanderdelve_combat::death::Corpse;
use wanderdelve_ground::Ground;
use wanderdelve_ground::lootables::{Readable, Secret, read_lootables, read_texts};
use wanderdelve_ground::stations::{read_levers, read_pools, read_stations};
use wanderdelve_protocol::messages::{CopiesFromServer, ServerMessage, ShownCopy};
use wanderdelve_protocol::rails::{Character, Kept, Position};
use wanderdelve_rules::combat::HOMEWARD_ID;
use wanderdelve_saves::CameIn;
use wanderdelve_world::World;
use wanderdelve_world::dungeons::{COPY_MARK as MARK, Place as In, Way, place_of, test_copy};
use wanderdelve_world::linkstones::Linkstone;

use super::Game;

/// How long a copy is kept with no one in it, in seconds.
pub const KEPT_EMPTY: f64 = 3.0 * 3600.0;

/// How long someone in a copy that isn't theirs any more has to get out, in seconds.
pub const GET_OUT_WITHIN: f64 = 60.0;

/// A lootable object's looted key in any copy of its dungeon.
pub fn in_any_copy(looted: &str) -> String {
    match looted.split_once(MARK) {
        Some((before, rest)) => {
            format!(
                "{before}{}",
                rest.trim_start_matches(|c: char| c.is_ascii_digit())
            )
        }
        None => looted.to_string(),
    }
}

/// What every copy of a dungeon has the same.
pub(crate) struct Place {
    pub(crate) ground: Arc<Ground>,
    objects: PlaceObjects,
    readables: Vec<Readable>,
    secrets: Vec<Secret>,
}

/// The World's dungeons, by id, and the copies there are of them, by key.
#[derive(Default)]
pub(crate) struct Copies {
    pub(crate) places: BTreeMap<String, Place>,
    pub(crate) list: BTreeMap<String, Copy>,
    /// Those in a copy that isn't theirs any more, and when they're sent home, by the clock.
    leaving: BTreeMap<i64, f64>,
    /// The last copy's number.
    last: u64,
    /// When players were last told which portals won't have them, by the clock.
    pub(super) told_shut: f64,
}

/// One copy.
pub(crate) struct Copy {
    pub(crate) owner: Owner,
    /// Those who've been in it, and not in a newer copy of its dungeon since.
    been: BTreeSet<i64>,
    /// When the last of them left it, by the clock, while it's empty.
    empty_since: Option<f64>,
    pub(crate) dungeon: String,
    /// The size of its dungeon it is: the most characters in it at once.
    pub(crate) size: i64,
}

/// Whom a copy belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Owner {
    /// A party, by number: whoever's in it.
    Party(i64),
    /// These characters.
    People(BTreeSet<i64>),
}

impl Copies {
    /// Gives a party its leader's copies, as they start it.
    pub(super) fn pass_to_party(&mut self, leader: i64, party: i64) {
        for copy in self.list.values_mut() {
            if matches!(&copy.owner, Owner::People(people) if people.contains(&leader)) {
                copy.owner = Owner::Party(party);
            }
        }
    }

    /// Gives a party's copies to those who were in it as it ended, so they can still go back.
    pub(super) fn pass_to_people(&mut self, party: i64, people: BTreeSet<i64>) {
        for copy in self.list.values_mut() {
            if copy.owner == Owner::Party(party) {
                copy.owner = Owner::People(people.clone());
            }
        }
    }

    /// Takes a character's own copies from it, as it joins a party, which has its own.
    pub(super) fn give_up(&mut self, id: i64) {
        for copy in self.list.values_mut() {
            if let Owner::People(people) = &mut copy.owner {
                people.remove(&id);
            }
        }
    }

    pub(crate) fn of(world: &World) -> Copies {
        let mut out = Copies::default();
        for (id, dungeon) in &world.dungeons {
            let Some(ground) = Ground::of_dungeon(world.source.clone(), dungeon) else {
                continue;
            };
            let lootables = read_lootables(world, &ground);
            let (readables, secrets) = read_texts(world, &ground, &lootables);
            let used: std::collections::BTreeSet<&str> = dungeon
                .switches
                .iter()
                .flat_map(|s| s.when.named().objects)
                .collect();
            let place = Place {
                objects: PlaceObjects {
                    lootables: lootables.into_iter().map(Arc::new).collect(),
                    stations: read_stations(world, &ground),
                    pools: read_pools(world, &ground),
                    levers: read_levers(&ground, &used),
                },
                readables,
                secrets,
                ground: Arc::new(ground),
            };
            out.places.insert(id.clone(), place);
        }
        out
    }
}

/// What one's told who tries a way that isn't there.
const NO_WAY: &str = "That doesn't lead anywhere.";

impl super::layer::Layer {
    /// The portal end joined to a stone that a character came into a dungeon by, when it came in by
    /// one.
    fn stone_portal(&self, came_in: &CameIn) -> Option<&wanderdelve_world::joins::StonePortal> {
        let inside = |p: &In| matches!(p, In::Dungeon(d) if *d == came_in.dungeon);
        let mut all = self.world.stone_portals.iter();
        all.find(|j| !came_in.stone && j.end.name == came_in.way && inside(&j.end.place))
    }

    /// Outside the way into a dungeon a character came by: its portal's end in the world, the stone a
    /// portal's joined to, or its return stone for one that came by a Linkstone.
    pub(super) fn door_of(&self, id: i64) -> Option<Position> {
        let came_in = self.came_in.get(&id)?;
        if came_in.stone {
            return self.by_return_stone(id);
        }
        if let Some(j) = self.stone_portal(came_in) {
            let s = self.linkstones.iter().find(|s| s.name == j.stone)?;
            return match &s.place {
                In::Land(land) if self.world.has_continent(land) => Some(self.beside(s, land)),
                _ => self.by_return_stone(id),
            };
        }
        let dungeon = self.world.dungeons.get(&came_in.dungeon)?;
        let Way::Portal { world: out, .. } = dungeon.ways.iter().find(|w| w.id() == came_in.way)?;
        self.world.has_continent(&out.land).then(|| Position {
            continent: out.land.clone(),
            at: out.end.clear(),
            yaw: out.end.yaw,
        })
    }
}

impl super::layer::Layer {
    /// Where one who comes into a dungeon by `came_in` begins, in its copy `key`. None for a way that's
    /// gone.
    pub(super) fn way_in(&self, came_in: &CameIn, key: &str) -> Option<Position> {
        if came_in.stone {
            let inside = |s: &&Linkstone| matches!(&s.place, In::Dungeon(d) if *d == came_in.dungeon);
            let mut stones = self.linkstones.iter().filter(inside);
            let s = stones.find(|s| s.name == came_in.way)?;
            return Some(self.beside(s, key));
        }
        if let Some(j) = self.stone_portal(came_in) {
            return Some(Position {
                continent: key.into(),
                at: j.end.end.clear(),
                yaw: j.end.end.yaw,
            });
        }
        let dungeon = self.world.dungeons.get(&came_in.dungeon)?;
        let Way::Portal { inside, .. } = dungeon.ways.iter().find(|w| w.id() == came_in.way)?;
        Some(Position {
            continent: key.into(),
            at: inside.clear(),
            yaw: inside.yaw,
        })
    }
}

impl Game {
    /// Takes in the way each character most recently came into a dungeon, and its return stone, from
    /// the save file.
    pub fn with_ways_in(mut self, all: Vec<(i64, CameIn)>, stones: Vec<(i64, String)>) -> Game {
        self.combat.state.came_in = all.into_iter().collect();
        self.combat.state.return_stones = stones.into_iter().collect();
        self
    }

    /// Makes a copy of a dungeon for `owner`, in its smallest size, giving its key; None for one
    /// the World hasn't got.
    #[cfg(test)]
    pub(super) fn make_copy(&mut self, dungeon: &str, owner: Owner) -> Option<String> {
        let size = self.world.dungeons.get(dungeon)?.smallest();
        self.make_copy_sized(dungeon, owner, size)
    }

    /// Makes a copy of a dungeon for `owner` in size `size`, as `make_copy` does.
    pub(super) fn make_copy_sized(&mut self, dungeon: &str, owner: Owner, size: i64) -> Option<String> {
        // Numbered by the clock, so no key comes round again, even after the server restarts, and
        // a character saved in one copy never comes back in another.
        self.copies.last = (self.copies.last + 1).max((self.seconds() * 1000.0) as u64);
        let key = format!("{dungeon}{MARK}{}", self.copies.last);
        self.make_copy_at(key, dungeon, owner, size)
    }

    /// Makes the copy a character tries a dungeon out in, when that's where it is and there's none.
    pub(super) fn make_test_copy(&mut self, c: &Character) {
        let Some(left) = &c.position else { return };
        let dungeon = place_of(&left.continent).to_string();
        if left.continent == test_copy(&dungeon) && !self.copies.list.contains_key(&left.continent) {
            let Some(size) = self.world.dungeons.get(&dungeon).map(|d| d.smallest()) else {
                return;
            };
            self.make_copy_at(
                left.continent.clone(),
                &dungeon,
                Owner::People([c.id].into()),
                size,
            );
        }
    }

    /// Makes a copy of a dungeon for `owner` in size `size`, under `key`, as `make_copy` does.
    fn make_copy_at(&mut self, key: String, dungeon: &str, owner: Owner, size: i64) -> Option<String> {
        let world = self.world.clone();
        let read = world.dungeons.get(dungeon)?;
        let placed = read.placed_in(size);
        let place = self.copies.places.get(dungeon)?;
        let state = &mut self.combat.state;
        state.grounds.insert(key.clone(), place.ground.clone());
        if !place.readables.is_empty() {
            state.texts.readables.insert(key.clone(), place.readables.clone());
        }
        if !place.secrets.is_empty() {
            state.texts.secrets.insert(key.clone(), place.secrets.clone());
        }
        self.combat.add_place(&key, &place.objects);
        self.combat.add_switches(&key, &read.switches, &placed);
        state_sizes(&mut self.combat.state, &key, size);
        // The World's own mobs take their ids first.
        self.place_mobs();
        for p in &placed {
            let Some(c) = world.creature_of(p) else {
                continue;
            };
            let mut p = p.clone();
            p.continent = key.clone();
            // As long as the dungeon says, when its placing doesn't.
            if p.respawn <= 0.0 {
                p.respawn = read.respawn;
            }
            // A boss stays dead till its copy goes.
            let classification = match p.classification.is_empty() {
                true => &c.classification,
                false => &p.classification,
            };
            p.stays_dead = classification == "boss";
            // It chases till those it fights leave the copy or die, unless it has a leash.
            p.chases_anywhere = true;
            self.combat.state.last_mob_id -= 1;
            let id = self.combat.state.last_mob_id;
            // Built for the group the copy's size is for, unless the placement says its own.
            let built = wanderdelve_combat::ZoneGroup {
                group_size: size,
                scales_to_group: false,
            };
            match p.appears.is_empty() {
                true => self.combat.add_placed(id, &p, c.clone(), Some(built)),
                false => self.combat.hold_placed(id, &p, c.clone(), Some(built)),
            }
        }
        let copy = Copy {
            dungeon: dungeon.into(),
            size,
            owner,
            been: BTreeSet::new(),
            empty_since: None,
        };
        self.copies.list.insert(key.clone(), copy);
        Some(key)
    }

    /// Whether a copy belongs to a character.
    fn has_copy(&self, id: i64, copy: &Copy) -> bool {
        match &copy.owner {
            Owner::Party(n) => self.combat.state.parties.of.get(&id) == Some(n),
            Owner::People(people) => people.contains(&id),
        }
    }

    /// The key of a character's copy of a dungeon, its party's or its own.
    pub(super) fn copy_of(&self, id: i64, dungeon: &str) -> Option<String> {
        let mine = |(_, c): &(&String, &Copy)| c.dungeon == dungeon && self.has_copy(id, c);
        self.copies.list.iter().find(mine).map(|(key, _)| key.clone())
    }

    /// Everyone in a copy but `id`, by name. A ghost whose body's in it keeps its place while it
    /// runs back.
    fn others_in(&self, key: &str, id: i64) -> Vec<String> {
        let mut query = self.combat.state.ecs.query::<&super::Player>();
        let body = |p: &super::Player| p.corpse.as_ref().is_some_and(|c| c.continent == key);
        let others = query
            .iter()
            .filter(|p| (p.continent == key || body(p)) && p.id != id);
        let mut names: Vec<String> = others.map(|p| p.name.clone()).collect();
        names.sort();
        names
    }

    /// Why a copy has no room for a character, or None when it has.
    pub(super) fn no_room(&self, key: &str, id: i64) -> Option<String> {
        let copy = self.copies.list.get(key)?;
        let dungeon = self.world.dungeons.get(&copy.dungeon)?;
        let others = self.others_in(key, id);
        if (others.len() as i64) < copy.size {
            return None;
        }
        let who = match &others[..] {
            [one] => format!("{one} is"),
            [most @ .., last] => format!("{} and {last} are", most.join(", ")),
            [] => "No one is".into(),
        };
        let (name, most) = (&dungeon.name, copy.size);
        Some(format!(
            "{who} in your party's copy of {name}, which holds {most}. Leave the party to have a copy of your own."
        ))
    }

    /// Why a player can't go into a dungeon now, or None when it can.
    pub(super) fn kept_from(&self, id: i64, dungeon: &str) -> Option<String> {
        let level = self.player(id)?.level;
        self.kept_out(id, level, dungeon)
    }

    /// The same for a character at `level`, in the game or not.
    fn kept_out(&self, id: i64, level: i64, dungeon: &str) -> Option<String> {
        let read = self.world.dungeons.get(dungeon)?;
        let lowest = read.levels[0];
        // One without a class has no level yet, which counts as the first.
        if level.max(1) < lowest {
            return Some(format!("You need to be level {lowest} to enter {}.", read.name));
        }
        let key = self.copy_of(id, dungeon)?;
        let full = self.no_room(&key, id)?;
        match self.copies.list.get(&key)?.owner {
            Owner::Party(_) => Some(full),
            // With no party to leave, it'd have a copy of its own.
            Owner::People(_) => None,
        }
    }

    /// Brings a player into its copy of a dungeon by one of its portals, or says why it can't come in.
    pub(super) fn enter_dungeon(&mut self, id: i64, dungeon: &str, way: &str) -> Result<(), String> {
        let world = self.world.clone();
        let read = world.dungeons.get(dungeon).ok_or(NO_WAY)?;
        let Way::Portal { inside, .. } = read.ways.iter().find(|w| w.id() == way).ok_or(NO_WAY)?;
        let came_in = CameIn {
            dungeon: dungeon.into(),
            way: way.into(),
            stone: false,
        };
        self.come_into(id, came_in, |game, key| game.come_out(id, key, inside))
    }

    /// Brings a player into its copy of a dungeon the way `came_in` says, making the copy if there's none,
    /// with `arrive` putting it there by the copy's key; or says why it can't come in.
    pub(super) fn come_into(
        &mut self,
        id: i64,
        came_in: CameIn,
        arrive: impl FnOnce(&mut Game, &str),
    ) -> Result<(), String> {
        let dungeon = &came_in.dungeon.clone();
        if self.player(id).is_none() {
            return Ok(());
        }
        if let Some(why) = self.kept_from(id, dungeon) {
            return Err(why);
        }
        let key = self.copy_for(id, dungeon).ok_or(NO_WAY)?;
        self.combat.state.came_in.insert(id, came_in.clone());
        if let Some(saver) = self.saver() {
            saver.save_came_in(id, came_in);
        }
        arrive(self, &key);
        self.moved_on(id, &key, dungeon);
        self.tell_size(id, &key);
        Ok(())
    }

    /// Tells a player coming into copy `key` which size it is, where its dungeon comes in more
    /// than one.
    fn tell_size(&mut self, id: i64, key: &str) {
        let Some(copy) = self.copies.list.get(key) else {
            return;
        };
        let Some(dungeon) = self.world.dungeons.get(&copy.dungeon) else {
            return;
        };
        if dungeon.sizes.len() < 2 {
            return;
        }
        let text = match copy.size {
            1 => format!("{}, for one.", dungeon.name),
            n => format!("{}, for a party of {n}.", dungeon.name),
        };
        self.answer(id, "status", &text);
    }

    /// How many a character's party counts for a new copy: its members and hirelings, or 1 for
    /// one in no party.
    fn party_size(&self, id: i64) -> i64 {
        self.party(id)
            .map_or(1, |pt| (pt.members.len() + pt.hirelings.len()) as i64)
    }

    /// The key of the copy of a dungeon a character goes into, made if there's none.
    fn copy_for(&mut self, id: i64, dungeon: &str) -> Option<String> {
        let mut mine = self.copy_of(id, dungeon);
        // With no party to leave, one that can't fit in a copy shared since a party ended has its own.
        if let Some(key) = &mine
            && self.no_room(key, id).is_some()
            && let Some(copy) = self.copies.list.get_mut(key)
            && let Owner::People(people) = &mut copy.owner
        {
            people.remove(&id);
            mine = None;
        }
        Some(match mine {
            Some(key) => key,
            None => {
                let party = self.combat.state.parties.of.get(&id).copied();
                let owner = party.map_or_else(|| Owner::People([id].into()), Owner::Party);
                let size = self.world.dungeons.get(dungeon)?.size_for(self.party_size(id));
                self.make_copy_sized(dungeon, owner, size)?
            }
        })
    }

    /// Notes that a character's in copy `key` of a dungeon, and clears older ones that were only waiting
    /// for it.
    fn moved_on(&mut self, id: i64, key: &str, dungeon: &str) {
        // Older copies it's been in are done with once everyone who was in them has moved on.
        let mut done = Vec::new();
        for (other, copy) in &mut self.copies.list {
            if other == key {
                copy.been.insert(id);
                copy.empty_since = None;
            } else if copy.dungeon == dungeon && copy.been.remove(&id) && copy.been.is_empty() {
                done.push(other.clone());
            }
        }
        for old in done {
            if self.others_in(&old, id).is_empty() {
                self.clear_copy(&old);
            }
        }
    }

    /// Clears the copies that have been empty too long, and sends home those who've stayed too long
    /// in one that isn't theirs.
    pub(super) fn tend_copies(&mut self, now: f64) {
        if self.copies.list.is_empty() {
            return;
        }
        self.see_out(now);
        self.bring_out_bodies();
        let mut query = self.combat.state.ecs.query::<&super::Player>();
        let inside: BTreeSet<String> = query.iter().map(|p| p.continent.clone()).collect();
        drop(query);
        let mut over = Vec::new();
        for (key, copy) in &mut self.copies.list {
            if inside.contains(key) {
                copy.empty_since = None;
            } else if now - *copy.empty_since.get_or_insert(now) >= KEPT_EMPTY {
                over.push(key.clone());
            }
        }
        for key in over {
            self.clear_copy(&key);
        }
    }

    /// Gives those in a copy that isn't theirs, as when they've left its party, GET_OUT_WITHIN to
    /// get out, and then sends them home.
    fn see_out(&mut self, now: f64) {
        let mut query = self.combat.state.ecs.query::<&super::Player>();
        let inside: BTreeMap<i64, bool> = query
            .iter()
            .filter_map(|p| Some((p.id, self.has_copy(p.id, self.copies.list.get(&p.continent)?))))
            .collect();
        drop(query);
        let was = std::mem::take(&mut self.copies.leaving);
        for (id, theirs) in inside {
            match (theirs, was.get(&id)) {
                (true, None) => {}
                (true, Some(_)) => self.answer(id, "status", "You can stay in the dungeon after all."),
                (false, Some(at)) if now >= *at => self.send_home(id),
                (false, Some(at)) => {
                    self.copies.leaving.insert(id, *at);
                }
                (false, None) => {
                    self.copies.leaving.insert(id, now + GET_OUT_WITHIN);
                    let text = format!(
                        "This dungeon isn't yours any more. Get out within {GET_OUT_WITHIN} seconds, or Homeward will take you."
                    );
                    self.answer(id, "status", &text);
                }
            }
        }
    }

    /// Casts Homeward for a player, whatever it's doing and whether or not it's ready, and starts
    /// its cooldown over. One that's dead or a ghost stays so, and its body goes with it. With
    /// nowhere to call home, it's put outside.
    fn send_home(&mut self, id: i64) {
        self.combat.start_cooldown(id, HOMEWARD_ID);
        let Some(key) = self.player(id).map(|p| p.continent.clone()) else {
            return;
        };
        if self.home_or_spawn(id).is_some() {
            self.go_home(id);
        } else if let Some(door) = self.door_of(id) {
            self.put(id, &door.continent, door.at, door.yaw);
        }
        let body = self.player(id).and_then(|p| {
            let left = p.corpse.as_ref().is_some_and(|c| c.continent == key);
            (left && p.continent != key).then(|| Corpse {
                continent: p.continent.clone(),
                at: p.at,
            })
        });
        if let Some(to) = body {
            self.combat.move_corpse(id, to);
        }
    }

    /// Takes a copy with no one in it away, and all that's in it. Bodies left there go to the door
    /// their ghosts came in by.
    pub(super) fn clear_copy(&mut self, key: &str) {
        self.copies.list.remove(key);
        self.combat.remove_place(key);
        let mut query = self.combat.state.ecs.query::<&super::Player>();
        let left = |p: &&super::Player| p.corpse.as_ref().is_some_and(|c| c.continent == key);
        let bodies: Vec<i64> = query.iter().filter(left).map(|p| p.id).collect();
        drop(query);
        for id in bodies {
            self.bring_out_body(id);
        }
        let state = &mut self.combat.state;
        state.grounds.remove(key);
        state.looted_in_copies.remove(key);
        state.copy_sizes.remove(key);
        state.texts.readables.remove(key);
        state.texts.secrets.remove(key);
    }

    /// Brings out the bodies of ghosts outside a copy that isn't theirs any more, as when they've left
    /// its party: they can't go back in for them.
    fn bring_out_bodies(&mut self) {
        let mut query = self.combat.state.ecs.query::<&super::Player>();
        let cut_off = |p: &&super::Player| {
            p.corpse.as_ref().is_some_and(|c| {
                let copy = self.copies.list.get(&c.continent);
                c.continent != p.continent && copy.is_some_and(|copy| !self.has_copy(p.id, copy))
            })
        };
        let bodies: Vec<i64> = query.iter().filter(cut_off).map(|p| p.id).collect();
        drop(query);
        for id in bodies {
            self.bring_out_body(id);
            self.answer(
                id,
                "status",
                "Your body has been brought out of the dungeon, to its door.",
            );
        }
    }

    /// Puts a ghost's body at the door it came in by, or by the ghost when there's none.
    fn bring_out_body(&mut self, id: i64) {
        let Some(here) = self.player(id).map(|p| (p.continent.clone(), p.at)) else {
            return;
        };
        let (continent, at) = self.door_of(id).map_or(here, |door| (door.continent, door.at));
        self.combat.move_corpse(id, Corpse { continent, at });
    }

    /// Finds the body of a character entering as a ghost, when it was in a copy that's gone: it's at
    /// the door it came in by.
    pub(super) fn find_corpse(&self, c: &Character, kept: &mut Kept) {
        let corpse = kept.death.as_mut().and_then(|d| d.corpse.as_mut());
        if let Some(corpse) = corpse
            && place_of(&corpse.continent) != corpse.continent
            && !self.copies.list.contains_key(&corpse.continent)
            && let Some(door) = self.door_of(c.id)
        {
            (corpse.continent, corpse.at) = (door.continent, door.at);
        }
    }

    /// Outside the portal a character most recently came into a dungeon by.
    fn door_of(&self, id: i64) -> Option<Position> {
        self.combat.state.door_of(id)
    }

    /// Where a character entering the game was: where it left, or the beginning of a new copy when that
    /// was one that's gone or isn't its any more, or outside the way it came in by when it can't have
    /// one. None for a place the World no longer has.
    pub(super) fn left_at(&mut self, c: &Character) -> Option<Position> {
        let left = c.position.as_ref()?;
        if self.world.has_continent(&left.continent) {
            return Some(left.clone());
        }
        let copy = self.copies.list.get(&left.continent);
        if copy.is_some_and(|copy| self.has_copy(c.id, copy)) && self.no_room(&left.continent, c.id).is_none()
        {
            return Some(left.clone());
        }
        // Only a place in a dungeon has a door: a Land that's gone has an arrival.
        if place_of(&left.continent) == left.continent {
            return None;
        }
        self.begin_again(c).or_else(|| self.door_of(c.id))
    }

    /// The beginning of a copy for a character that left the game in one that's not there for it now,
    /// where it came in. None when it can't have one, or is still in the game.
    fn begin_again(&mut self, c: &Character) -> Option<Position> {
        let left = c.position.as_ref()?;
        let came_in = self.combat.state.came_in.get(&c.id)?.clone();
        let dungeon = &came_in.dungeon;
        if place_of(&left.continent) != dungeon
            || self.player(c.id).is_some()
            || self.combat.state.way_in(&came_in, dungeon).is_none()
            || self.kept_out(c.id, c.level, dungeon).is_some()
        {
            return None;
        }
        let key = self.copy_for(c.id, dungeon)?;
        self.moved_on(c.id, &key, dungeon);
        self.combat.state.way_in(&came_in, &key)
    }

    /// Puts a player in a place, facing `yaw`.
    pub(super) fn put(&mut self, id: i64, key: &str, at: [f64; 3], yaw: f64) {
        if let Some(u) = self.combat.get_mut(id) {
            u.body.yaw = yaw;
        }
        self.combat.teleport(id, key, at);
    }

    /// Tells a player its copies of dungeons, its own or its party's, each with how long till it
    /// expires and whether it can be reset, in the order of their dungeons' names.
    pub(super) fn send_copies(&mut self, id: i64) {
        let now = self.seconds();
        let mut copies: Vec<ShownCopy> = Vec::new();
        for (key, copy) in &self.copies.list {
            if !self.has_copy(id, copy) {
                continue;
            }
            let Some(dungeon) = self.world.dungeons.get(&copy.dungeon) else {
                continue;
            };
            let occupied = !self.others_in(key, 0).is_empty();
            let empty_for = copy.empty_since.map_or(0.0, |since| now - since);
            copies.push(ShownCopy {
                dungeon: copy.dungeon.clone(),
                name: dungeon.name.clone(),
                occupied,
                expires: if occupied {
                    0.0
                } else {
                    (KEPT_EMPTY - empty_for).max(0.0).round()
                },
                resettable: dungeon.resettable,
            });
        }
        copies.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.dungeon.cmp(&b.dungeon)));
        self.send(id, &ServerMessage::Copies(CopiesFromServer { copies }));
    }

    /// Resets a player's copy of a dungeon, so the next time it goes in it's a fresh one, and tells
    /// it its copies again. Refused while anyone's in it, or its body is, and for a dungeon whose
    /// copies can't be reset.
    pub(super) fn reset_copy(&mut self, id: i64, dungeon: &str) {
        let Some(read) = self.world.dungeons.get(dungeon) else {
            return self.answer(id, "error", "There's no such dungeon.");
        };
        let name = read.name.clone();
        if !read.resettable {
            return self.answer(id, "error", &format!("{name} can't be reset."));
        }
        let Some(key) = self.copy_of(id, dungeon) else {
            return self.answer(id, "error", &format!("You have no copy of {name} to reset."));
        };
        if !self.others_in(&key, 0).is_empty() {
            let text = format!("Someone's in your copy of {name}. It can be reset once everyone's out.");
            return self.answer(id, "error", &text);
        }
        self.clear_copy(&key);
        self.answer(id, "status", &format!("{name} has been reset."));
        self.send_copies(id);
    }

    /// Tells a player that's come to another continent or copy what's there: its graveyards,
    /// lootable and readable objects, gathering nodes and zone, and its flags with the place's
    /// switches and fights.
    pub(super) fn greet_place(&mut self, id: i64) {
        self.greet_graveyards(id);
        self.combat.send_flags(id);
        if let Some(m) = self.combat.lootables_for(id) {
            self.send(id, &m);
        }
        self.greet_texts(id);
        self.greet_ladders(id);
        self.combat.send_nodes(id);
        self.check_zone(id);
    }
}

/// Keeps the size of copy `key` where combat asks it, as whether a copy's for one.
fn state_sizes(state: &mut super::layer::Layer, key: &str, size: i64) {
    state.copy_sizes.insert(key.to_string(), size);
}
