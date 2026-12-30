//! Hiring: a party's leader hires hirelings from a Tavern's roster (`taverns`) and dismisses them.
//! A player in no party who hires starts one, led by them. Any number of parties can hire the
//! same hireling, each its own copy with an id of its own. A hireling takes its leader's level,
//! shows in the party's frames as a member, and has no body outside dungeons.
//!
//! The leader manages the hirelings, and the save file keeps them with it. A new leader takes
//! them over. When a party's players have all gone, its hirelings stay kept with the last
//! leader, and come back with them, in a party of their own.

use wanderdelve_bots::Order;
use wanderdelve_protocol::messages::{PartyStatusFromServer, ServerMessage};
use wanderdelve_saves::KeptHired;
use wanderdelve_world::creatures::Placed;
use wanderdelve_world::hirelings::{self, Entry};

use super::Game;
use super::marks::SYMBOLS;
use super::parties::{GROUP_LOOT, Party, START_THRESHOLD};
use wanderdelve_rules::combat::SPEC_LEVEL;

/// Where hirelings' ids start, clear of characters' and of mobs', which are below 0.
pub const HIRELING_IDS: i64 = 1 << 40;

/// Whether `id` is a hireling's.
pub fn is_hireling(id: i64) -> bool {
    id > HIRELING_IDS
}

/// A hireling in a party: its id there, the Tavern it came from by its key
/// (`hirelings::tavern_key`), and who it is, as that Tavern's roster had it.
#[derive(Debug, Clone, PartialEq)]
pub struct Hired {
    pub id: i64,
    pub tavern: String,
    pub entry: Entry,
    /// The symbol it keeps crowd-controlled, its own in its party.
    pub holds: String,
    /// What its leader has it do (hireling_orders.rs).
    pub order: Order,
    /// The mob its leader told it to attack, or 0 for the party's target.
    pub attack: i64,
    /// Its body lay dead when its party was last told.
    pub dead: bool,
}

impl Hired {
    /// It, new to its party, keeping symbol `holds`.
    fn new(id: i64, tavern: String, entry: Entry, holds: String) -> Hired {
        Hired {
            id,
            tavern,
            entry,
            holds,
            order: Order::Follow,
            attack: 0,
            dead: false,
        }
    }
}

impl Game {
    /// Hires, for player `id`, the hireling at place `place` of the roster of Tavern `npc`, which
    /// has to be near it (hire).
    pub(super) fn hire(&mut self, id: i64, npc: i64, place: i64) {
        let placed = self
            .combat
            .get(npc)
            .and_then(|u| u.mob.as_ref())
            .map(|d| d.placing.clone())
            .filter(|p| p.hirelings.is_some());
        let Some(placed) = placed else {
            return self.answer(id, "error", "They have no one for hire.");
        };
        if !self.combat.can_deal_with(id, npc) {
            return self.answer(id, "error", "You're too far away to hire from them.");
        }
        if let Err(why) = self.hire_from(id, &placed, place) {
            self.answer(id, "error", &why);
        }
    }

    /// Hires, for player `id`, the hireling at place `place` of Tavern `placed`'s roster, into
    /// the party it leads or a new one.
    /// None hire below SPEC_LEVEL, where hirelings have no specialization to play.
    pub(super) fn hire_from(&mut self, id: i64, placed: &Placed, place: i64) -> Result<(), String> {
        if self.party(id).is_some_and(|pt| pt.leader != id) {
            return Err("Only your party's leader can hire.".into());
        }
        let level = self.player(id).map_or(0, |p| p.level);
        if level < SPEC_LEVEL {
            return Err(too_low());
        }
        let tavern = hirelings::tavern_key(placed);
        let roster = self.roster_of(placed);
        let Some(entry) = roster.into_iter().find(|e| e.place as i64 == place) else {
            return Err("They have no one like that for hire.".into());
        };
        if let Some(pt) = self.party(id)
            && pt
                .hirelings
                .iter()
                .any(|h| h.tavern == tavern && h.entry.place == entry.place)
        {
            return Err(format!("{} is in your party already.", entry.name));
        }
        self.take_hireling(id, &tavern, entry).map(|_| ())
    }

    /// Takes hireling `entry`, from Tavern `tavern`, into the party player `id` leads, or a new
    /// one, and gives its id there.
    pub(super) fn take_hireling(&mut self, id: i64, tavern: &str, entry: Entry) -> Result<i64, String> {
        if self.party(id).is_some_and(|pt| pt.leader != id) {
            return Err("Only your party's leader can hire.".into());
        }
        let tavern = tavern.to_string();
        let n = match self.party_number(id) {
            Some(n) => n,
            None => self.start_party(id),
        };
        let hid = self.next_hireling_id();
        let name = entry.name.clone();
        self.combat.state.parties.of.insert(hid, n);
        let pt = self.combat.state.parties.list.get_mut(&n).expect("the party");
        let holds = free_symbol(pt);
        pt.hirelings.push(Hired::new(hid, tavern, entry, holds));
        let pt = pt.clone();
        for o in self.online(&pt) {
            self.answer(o, "status", &format!("{name} joins the party."));
        }
        self.keep_hired(n);
        self.parties_changed(n);
        self.tell_party(n);
        Ok(hid)
    }

    fn next_hireling_id(&mut self) -> i64 {
        let parties = &mut self.combat.state.parties;
        parties.last_hireling = parties.last_hireling.max(HIRELING_IDS) + 1;
        parties.last_hireling
    }

    /// Keeps party `n`'s hirelings with its leader, taking them from who had them before.
    pub(super) fn keep_hired(&mut self, n: i64) {
        let Some(pt) = self.combat.state.parties.list.get(&n).cloned() else {
            return;
        };
        if pt.manager != pt.leader {
            self.write_hired(pt.manager, Vec::new());
        }
        let list = pt
            .hirelings
            .iter()
            .map(|h| (h.tavern.clone(), h.entry.clone()))
            .collect();
        self.write_hired(pt.leader, list);
        if let Some(pt) = self.combat.state.parties.list.get_mut(&n) {
            pt.manager = pt.leader;
        }
    }

    /// Keeps `list` as the hirelings character `id` manages, where that's a change.
    pub(super) fn write_hired(&mut self, id: i64, list: Vec<(String, Entry)>) {
        let hired = &mut self.combat.state.taverns.hired;
        if id == 0 || hired.get(&id).map_or(list.is_empty(), |had| *had == list) {
            return;
        }
        if list.is_empty() {
            hired.remove(&id);
        } else {
            hired.insert(id, list.clone());
        }
        if let Some(saver) = self.saver() {
            let kept = list
                .iter()
                .map(|(tavern, e)| KeptHired {
                    tavern: tavern.clone(),
                    hireling: super::taverns::kept_of(e),
                })
                .collect();
            saver.save_hired(id, kept);
        }
    }

    /// Brings back the hirelings player `id`, just come in and in no party, manages, in a party
    /// it leads, leaving out any the World can no longer have.
    pub(super) fn bring_back_hired(&mut self, id: i64) {
        let Some(had) = self.combat.state.taverns.hired.get(&id).cloned() else {
            return;
        };
        let world = self.combat.state.world.clone();
        let back: Vec<(String, Entry)> = had
            .into_iter()
            .filter(|(_, e)| hirelings::fits(&world, e))
            .collect();
        if back.is_empty() {
            self.write_hired(id, Vec::new());
            return;
        }
        let n = self.start_party(id);
        for (tavern, entry) in back {
            let hid = self.next_hireling_id();
            self.combat.state.parties.of.insert(hid, n);
            let pt = self.combat.state.parties.list.get_mut(&n).expect("the party");
            let holds = free_symbol(pt);
            pt.hirelings.push(Hired::new(hid, tavern, entry, holds));
        }
        self.keep_hired(n);
        self.parties_changed(n);
        self.tell_party(n);
    }

    /// Starts a party led by player `id`, alone in it, and gives its number.
    fn start_party(&mut self, id: i64) -> i64 {
        let name = self
            .social
            .people
            .get(&id)
            .map(|p| p.name.clone())
            .unwrap_or_default();
        let parties = &mut self.combat.state.parties;
        parties.next += 1;
        let n = parties.next;
        parties.list.insert(
            n,
            Party {
                leader: id,
                members: vec![(id, name)],
                loot_rule: GROUP_LOOT.into(),
                threshold: START_THRESHOLD.into(),
                ..Party::default()
            },
        );
        parties.of.insert(id, n);
        self.copies.pass_to_party(id, n);
        n
    }

    /// Dismisses hireling `hireling` from the party player `id` leads (dismiss).
    pub(super) fn dismiss(&mut self, id: i64, hireling: i64) -> Result<(), String> {
        let Some(n) = self.party_number(id) else {
            return Err("You aren't in a party.".into());
        };
        let pt = self.combat.state.parties.list.get_mut(&n).expect("the party");
        if pt.leader != id {
            return Err("Only your party's leader can dismiss a hireling.".into());
        }
        let Some(i) = pt.hirelings.iter().position(|h| h.id == hireling) else {
            return Err("They aren't in your party.".into());
        };
        let gone = pt.hirelings.remove(i);
        let pt = pt.clone();
        for o in self.online(&pt) {
            self.answer(o, "status", &format!("{} is dismissed.", gone.entry.name));
        }
        self.combat.state.parties.looks.remove(&hireling);
        self.combat.state.parties.of.remove(&hireling);
        self.settle_party(n);
        Ok(())
    }

    /// Lets party `n`'s hirelings go when its leader is below SPEC_LEVEL, as one is when the lead
    /// passes to them, saying whether any went.
    pub(super) fn leave_young_leader(&mut self, n: i64) -> bool {
        let Some(pt) = self.combat.state.parties.list.get(&n).cloned() else {
            return false;
        };
        let level = self.player(pt.leader).map_or(0, |p| p.level);
        if pt.hirelings.is_empty() || level >= SPEC_LEVEL {
            return false;
        }
        for h in &pt.hirelings {
            for o in self.online(&pt) {
                self.answer(o, "status", &format!("{} leaves the party.", h.entry.name));
            }
            self.combat.state.parties.looks.remove(&h.id);
            self.combat.state.parties.of.remove(&h.id);
        }
        if let Some(pt) = self.combat.state.parties.list.get_mut(&n) {
            pt.hirelings.clear();
        }
        true
    }

    /// Sends each hireling's party frame to its party, when it's changed or the party has, as
    /// the game ticks.
    pub(super) fn tell_hirelings(&mut self) {
        let now = self.seconds();
        let parties: Vec<Party> = self
            .combat
            .state
            .parties
            .list
            .values()
            .filter(|pt| !pt.hirelings.is_empty())
            .cloned()
            .collect();
        for pt in parties {
            let online = self.online(&pt);
            for h in &pt.hirelings {
                let m = self.hireling_status(&pt, h);
                let line = serde_json::to_string(&m).unwrap_or_default();
                let looks = &mut self.combat.state.parties.looks;
                let (sent, at, was) = looks.get(&h.id).cloned().unwrap_or_default();
                let fresh = pt.version != was;
                if !fresh && (now - at < super::parties::PARTY_STATUS_EVERY || line == sent) {
                    continue;
                }
                looks.insert(h.id, (line, now, pt.version));
                for o in &online {
                    self.send(*o, &m);
                }
            }
        }
    }

    /// What a hireling's party frame shows of it: its class, and its leader's level.
    fn hireling_status(&self, pt: &Party, h: &Hired) -> ServerMessage {
        if let Some(m) = self.party_status_of(h.id) {
            return m;
        }
        let level = self
            .combat
            .get(pt.leader)
            .and_then(|u| u.fighter.as_ref())
            .map(|f| f.level)
            .or_else(|| self.player(pt.leader).map(|p| p.level))
            .unwrap_or(1);
        ServerMessage::PartyStatus(PartyStatusFromServer {
            id: h.id,
            level,
            class: h.entry.class.clone(),
            layer: 1,
            ..PartyStatusFromServer::default()
        })
    }
}

/// The first symbol none of party `pt`'s hirelings holds, or "" when they're all taken.
fn free_symbol(pt: &super::parties::Party) -> String {
    let taken = |m: &&str| pt.hirelings.iter().any(|h| h.holds == *m);
    SYMBOLS
        .iter()
        .find(|m| !taken(m))
        .map(|m| m.to_string())
        .unwrap_or_default()
}

/// Why someone below SPEC_LEVEL can't hire.
pub fn too_low() -> String {
    format!("You can hire from level {SPEC_LEVEL}.")
}
