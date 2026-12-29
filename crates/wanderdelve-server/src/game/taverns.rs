//! Taverns: the rosters of hirelings each offers (`wanderdelve_world::hirelings`), made the first
//! time a Tavern's asked who's for hire and kept with the Game, so the same Tavern always offers
//! the same hirelings.

use std::collections::BTreeMap;

use wanderdelve_protocol::messages::{ServerMessage, TavernFromServer, TavernHireling};
use wanderdelve_saves::{KeptHired, KeptHireling};
use wanderdelve_world::creatures::Placed;
use wanderdelve_world::hirelings::{self, Entry};

use super::Game;

/// The Game's seed and the rosters it keeps, and the players asking Taverns meanwhile.
#[derive(Default)]
pub(crate) struct Taverns {
    pub(crate) seed: u64,
    /// The hirelings the game made for each Tavern, by its key (`hirelings::tavern_key`).
    pub(crate) kept: BTreeMap<String, Vec<Entry>>,
    /// Who asked which NPC who's for hire, for the game to see to.
    pub(crate) asking: Vec<(i64, i64)>,
    /// The hirelings each character manages, as the save file keeps them, by character: each by
    /// the Tavern it came from and who it is.
    pub(crate) hired: BTreeMap<i64, Vec<(String, Entry)>>,
}

impl Game {
    /// Takes in the Game's seed and the rosters the save file keeps.
    pub fn with_taverns(mut self, seed: u64, kept: BTreeMap<String, Vec<KeptHireling>>) -> Game {
        let t = &mut self.combat.state.taverns;
        t.seed = seed;
        t.kept = kept
            .into_iter()
            .map(|(key, list)| (key, list.into_iter().map(entry_of).collect()))
            .collect();
        self
    }

    /// Takes in the hirelings each character manages, as the save file keeps them.
    pub fn with_hired(mut self, hired: BTreeMap<i64, Vec<KeptHired>>) -> Game {
        self.combat.state.taverns.hired = hired
            .into_iter()
            .map(|(id, list)| {
                (
                    id,
                    list.into_iter()
                        .map(|h| (h.tavern, entry_of(h.hireling)))
                        .collect(),
                )
            })
            .collect();
        self
    }

    /// Shows the players who asked a Tavern who's for hire its roster.
    pub(super) fn open_asked_taverns(&mut self) {
        for (id, npc) in std::mem::take(&mut self.combat.state.taverns.asking) {
            let placed = self
                .combat
                .get(npc)
                .and_then(|u| u.mob.as_ref())
                .map(|d| d.placing.clone());
            let name = self
                .combat
                .get(npc)
                .map(|u| u.body.name.clone())
                .unwrap_or_default();
            match placed {
                Some(p) if p.hirelings.is_some() => self.show_tavern(id, npc, &name, &p),
                _ => self.answer(id, "error", "They have no one for hire."),
            }
        }
    }

    /// Shows player `id` the roster of Tavern `placed`, unit `npc` called `name`, making what it
    /// hasn't yet and keeping what it made.
    pub(super) fn show_tavern(&mut self, id: i64, npc: i64, name: &str, placed: &Placed) {
        let world = self.combat.state.world.clone();
        let roster = self.roster_of(placed);
        let shown = roster
            .iter()
            .map(|e| {
                let class = world.class(&e.class);
                let spec = class
                    .and_then(|c| c.specializations.iter().find(|s| s.id == e.specialization))
                    .map(|s| s.name.clone())
                    .unwrap_or_default();
                TavernHireling {
                    place: e.place as i64,
                    role: e.role().into(),
                    name: e.name.clone(),
                    origin: world
                        .all_origins
                        .get(&e.origin)
                        .map(|o| o.name.clone())
                        .unwrap_or_default(),
                    class: class.map(|c| c.name.clone()).unwrap_or_default(),
                    specialization: spec,
                }
            })
            .collect();
        let m = TavernFromServer {
            npc,
            name: name.into(),
            hirelings: shown,
        };
        self.send(id, &ServerMessage::Tavern(m));
    }
}

impl Game {
    /// Tavern `placed`'s roster, making what it hasn't yet and keeping what it made.
    pub(super) fn roster_of(&mut self, placed: &Placed) -> Vec<Entry> {
        let key = hirelings::tavern_key(placed);
        let world = self.combat.state.world.clone();
        let t = &self.combat.state.taverns;
        let had = t.kept.get(&key);
        let roster = hirelings::roster(&world, placed, had.map_or(&[][..], Vec::as_slice), t.seed);
        let made: Vec<Entry> = roster.iter().filter(|e| !e.by_hand).cloned().collect();
        if had != Some(&made) {
            if let Some(saver) = self.saver() {
                saver.save_roster(key.clone(), made.iter().map(kept_of).collect());
            }
            self.combat.state.taverns.kept.insert(key, made);
        }
        roster
    }
}

fn entry_of(k: KeptHireling) -> Entry {
    Entry {
        place: usize::try_from(k.place).unwrap_or(usize::MAX),
        name: k.name,
        origin: k.origin,
        class: k.class,
        specialization: k.specialization,
        look: k.look,
        by_hand: false,
    }
}

pub(super) fn kept_of(e: &Entry) -> KeptHireling {
    KeptHireling {
        place: e.place as i64,
        name: e.name.clone(),
        origin: e.origin.clone(),
        class: e.class.clone(),
        specialization: e.specialization.clone(),
        look: e.look.clone(),
    }
}
