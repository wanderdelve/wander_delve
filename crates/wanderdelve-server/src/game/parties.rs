//! Parties (game/party.go, partystatus.go): characters who play together, as many as join. One
//! leads: they invite, kick and pass the lead on, and hire and dismiss hirelings (`hiring`).
//! Someone not in a party who invites another starts one, led by them, when the other accepts.
//! An invite lasts INVITE_FOR seconds. Members stay in it while they're away, shown as offline,
//! and the lead passes to the next member online when the leader goes. A party with no one
//! online ends, and so does one down to one member with no hirelings, or to no members at all.
//! Parties last as long as the server runs.
//!
//! Each member's party frame (its health, main resource, level and whereabouts) goes to the rest
//! of its party as it comes online or joins, then at most every PARTY_STATUS_EVERY while it
//! changes.

use std::collections::BTreeMap;
use wanderdelve_bots::Order;

use wanderdelve_protocol::messages::{
    PartyFromServer, PartyInviteFromServer, PartyMember, PartyResource, PartyStatusFromServer, ServerMessage,
};

use super::Game;

/// How long an invite lasts, in seconds.
pub const INVITE_FOR: f64 = 60.0;
/// How often a member's party frame can go out while it changes, in seconds.
pub const PARTY_STATUS_EVERY: f64 = 0.5;
/// The loot rule a party starts with, and the quality it rolls at and over.
pub const GROUP_LOOT: &str = "group";
pub const FREE_LOOT: &str = "free";
pub const ROUND_ROBIN: &str = "round";
/// The qualities, worst first.
pub const QUALITIES: [&str; 5] = ["poor", "common", "uncommon", "rare", "epic"];

/// A party's loot rule as its members are told it.
pub fn loot_rule_words(rule: &str, threshold: &str) -> String {
    match rule {
        FREE_LOOT => "free-for-all".into(),
        ROUND_ROBIN => "round-robin".into(),
        _ => format!("group loot, rolling for {threshold} and better"),
    }
}
pub const START_THRESHOLD: &str = "uncommon";

/// One party: its members in the order they joined, by id with their names, its hirelings, and
/// its leader. Its version goes up with each change to who's in it, who's online or who leads. It shares loot by
/// its rule, rolling at and over its threshold under group loot, and under round-robin,
/// next_loot looted last.
#[derive(Debug, Clone, Default)]
pub struct Party {
    pub leader: i64,
    pub members: Vec<(i64, String)>,
    /// Its hirelings, in the order they were hired, which its leader manages.
    pub hirelings: Vec<super::hiring::Hired>,
    /// Who its hirelings were last kept with, by id, or 0 for no one.
    pub manager: i64,
    pub version: u64,
    pub loot_rule: String,
    pub threshold: String,
    /// Who looted last under round-robin, by id.
    pub next_loot: i64,
}

/// An invite waiting for an answer: whom it's from, and when.
#[derive(Debug, Clone)]
pub struct Invite {
    pub from: i64,
    pub from_name: String,
    pub at: f64,
}

/// The parties, by number, which party each character's in, and the invites waiting, by whom
/// they're for. What each player last sent of its party frame, and when, and for which version.
#[derive(Default)]
pub struct Parties {
    pub list: BTreeMap<i64, Party>,
    pub of: BTreeMap<i64, i64>,
    pub invites: BTreeMap<i64, Invite>,
    pub next: i64,
    /// The last hireling id given out, counting up from `hiring::HIRELING_IDS`.
    pub last_hireling: i64,
    pub looks: BTreeMap<i64, (String, f64, u64)>,
}

impl Game {
    pub(super) fn party_number(&self, id: i64) -> Option<i64> {
        self.combat.state.parties.of.get(&id).copied()
    }

    /// The party a character's in.
    pub(super) fn party(&self, id: i64) -> Option<&Party> {
        self.combat.state.parties.list.get(&self.party_number(id)?)
    }

    pub(super) fn in_party(&self, id: i64) -> bool {
        self.party(id).is_some()
    }

    pub(super) fn online(&self, pt: &Party) -> Vec<i64> {
        pt.members
            .iter()
            .map(|m| m.0)
            .filter(|id| self.social.players.contains_key(id))
            .collect()
    }

    /// The other members of a player's party playing now.
    pub(super) fn party_mates(&self, id: i64) -> Vec<i64> {
        let Some(pt) = self.party(id) else {
            return Vec::new();
        };
        self.online(pt).into_iter().filter(|o| *o != id).collect()
    }

    /// Tells each member online the party as it is now.
    pub(super) fn tell_party(&mut self, n: i64) {
        let Some(pt) = self.combat.state.parties.list.get(&n).cloned() else {
            return;
        };
        let m = ServerMessage::Party(PartyFromServer {
            leader: pt.leader,
            members: pt
                .members
                .iter()
                .map(|(id, name)| PartyMember {
                    id: *id,
                    name: name.clone(),
                    online: self.social.players.contains_key(id),
                    ..PartyMember::default()
                })
                .chain(pt.hirelings.iter().map(|h| {
                    PartyMember {
                        id: h.id,
                        name: h.entry.name.clone(),
                        online: true,
                        hireling: true,
                        holds: h.holds.clone(),
                        order: match &h.order {
                            Order::Follow => "",
                            Order::Stop => "stop",
                            Order::Spot(_) => "goThere",
                            Order::Use { .. } => "use",
                        }
                        .into(),
                        attacking: h.attack,
                        revive_cost: if h.dead {
                            self.hireling_revive_cost(h.id)
                        } else {
                            0
                        },
                    }
                }))
                .collect(),
            loot: pt.loot_rule.clone(),
            threshold: pt.threshold.clone(),
        });
        for o in self.online(&pt) {
            self.send(o, &m);
        }
    }

    pub(super) fn no_party(&mut self, id: i64) {
        self.send(id, &ServerMessage::Party(PartyFromServer::default()));
    }

    /// Notes that a party's members, who's online or its leader have changed.
    pub(super) fn parties_changed(&mut self, n: i64) {
        if let Some(pt) = self.combat.state.parties.list.get_mut(&n) {
            pt.version += 1;
        }
    }

    /// Asks the player called `name` to join a player's party, or to start one with it (/invite).
    pub(super) fn invite(&mut self, id: i64, args: &[&str]) -> Result<(), String> {
        let [name] = args else {
            return Err("Use /invite and one name.".into());
        };
        let me = self.social.people.get(&id).cloned().unwrap_or_default();
        if name.to_lowercase() == me.name.to_lowercase() {
            return Err("You can't invite yourself.".into());
        }
        let Some(o) = self.online_named(name) else {
            return Err(format!("No one called {name} is in this world."));
        };
        let oname = self
            .social
            .people
            .get(&o)
            .map(|p| p.name.clone())
            .unwrap_or_default();
        if self.ignores(o, me.persona) {
            return Err(format!("{oname} is ignoring you."));
        }
        let mine = self.party_number(id);
        let theirs = self.party_number(o);
        if let Some(pt) = self.party(id)
            && pt.leader != id
        {
            return Err("Only your party's leader can invite.".into());
        }
        if theirs.is_some() && theirs == mine {
            return Err(format!("{oname} is in your party already."));
        }
        if theirs.is_some() {
            return Err(format!("{oname} is in a party already."));
        }
        let now = self.seconds();
        if let Some(inv) = self.combat.state.parties.invites.get(&o)
            && now - inv.at < INVITE_FOR
        {
            return Err(if inv.from == id {
                format!("You've invited {oname} already.")
            } else {
                format!("{oname} has an invite to answer already.")
            });
        }
        self.combat.state.parties.invites.insert(
            o,
            Invite {
                from: id,
                from_name: me.name.clone(),
                at: now,
            },
        );
        let m = ServerMessage::PartyInvite(PartyInviteFromServer {
            from: id,
            name: me.name,
            seconds: INVITE_FOR,
        });
        self.send(o, &m);
        self.answer(id, "reply", &format!("You invited {oname} to your party."));
        Ok(())
    }

    /// Takes a player's answer to the invite it has (/accept, /decline).
    pub(super) fn answer_invite(&mut self, id: i64, accept: bool) -> Result<(), String> {
        let inv = self.combat.state.parties.invites.remove(&id);
        let Some(inv) = inv.filter(|i| self.seconds() - i.at < INVITE_FOR) else {
            return Err("Your invite has run out.".into());
        };
        let name = self
            .social
            .people
            .get(&id)
            .map(|p| p.name.clone())
            .unwrap_or_default();
        if !accept {
            self.answer(inv.from, "reply", &format!("{name} turned down your invite."));
            return Ok(());
        }
        if self.in_party(id) {
            return Err("You're in a party already.".into());
        }
        let n = match self.party_number(inv.from) {
            None if self.social.players.contains_key(&inv.from) => {
                self.combat.state.parties.next += 1;
                let n = self.combat.state.parties.next;
                self.combat.state.parties.list.insert(
                    n,
                    Party {
                        leader: inv.from,
                        members: vec![(inv.from, inv.from_name.clone())],
                        loot_rule: GROUP_LOOT.into(),
                        threshold: START_THRESHOLD.into(),
                        ..Party::default()
                    },
                );
                self.combat.state.parties.of.insert(inv.from, n);
                self.copies.pass_to_party(inv.from, n);
                n
            }
            None => return Err(format!("{} isn't here any more.", inv.from_name)),
            Some(n) => {
                let pt = &self.combat.state.parties.list[&n];
                if pt.leader != inv.from {
                    return Err(format!("{} doesn't lead their party any more.", inv.from_name));
                }
                n
            }
        };
        let pt = self.combat.state.parties.list.get_mut(&n).expect("the party");
        pt.members.push((id, name.clone()));
        let leader = pt
            .members
            .iter()
            .find(|m| m.0 == pt.leader)
            .map(|m| m.1.clone())
            .unwrap_or_default();
        self.combat.state.parties.of.insert(id, n);
        self.copies.give_up(id);
        for o in self.party_mates(id) {
            self.answer(o, "status", &format!("{name} joins the party."));
        }
        self.answer(id, "status", &format!("You join {leader}'s party."));
        self.parties_changed(n);
        self.tell_party(n);
        Ok(())
    }

    /// Takes a player out of its party, as its own choice (/leave).
    pub(super) fn leave_party(&mut self, id: i64, args: &[&str]) -> Result<(), String> {
        if !args.is_empty() {
            return Err("Use /leave on its own.".into());
        }
        let Some(n) = self.party_number(id) else {
            return Err("You aren't in a party.".into());
        };
        self.drop_member(n, id, "leaves the party.");
        self.answer(id, "status", "You leave the party.");
        self.no_party(id);
        Ok(())
    }

    /// Takes the member called `name` out of the party a player leads (/kick).
    pub(super) fn kick(&mut self, id: i64, args: &[&str]) -> Result<(), String> {
        let [name] = args else {
            return Err("Use /kick and one name.".into());
        };
        let Some(n) = self.party_number(id) else {
            return Err("You aren't in a party.".into());
        };
        let pt = &self.combat.state.parties.list[&n];
        if pt.leader != id {
            return Err("Only your party's leader can kick.".into());
        }
        let Some(m) = pt
            .members
            .iter()
            .find(|m| m.1.to_lowercase() == name.to_lowercase())
            .cloned()
        else {
            return Err(format!("No one called {name} is in your party."));
        };
        if m.0 == id {
            return Err("You can't kick yourself. Leave the party instead.".into());
        }
        if self.social.players.contains_key(&m.0) {
            self.answer(m.0, "status", "You've been kicked from the party.");
            self.no_party(m.0);
        }
        self.drop_member(n, m.0, "is kicked from the party.");
        Ok(())
    }

    /// Passes the lead of a player's party to the member called `name` (/promote).
    pub(super) fn promote(&mut self, id: i64, args: &[&str]) -> Result<(), String> {
        let [name] = args else {
            return Err("Use /promote and one name.".into());
        };
        let Some(n) = self.party_number(id) else {
            return Err("You aren't in a party.".into());
        };
        let pt = &self.combat.state.parties.list[&n];
        if pt.leader != id {
            return Err("Only your party's leader can pass on the lead.".into());
        }
        let Some(m) = pt
            .members
            .iter()
            .find(|m| m.1.to_lowercase() == name.to_lowercase())
            .cloned()
        else {
            return Err(format!("No one called {name} is in your party."));
        };
        if m.0 == id {
            return Err("You lead the party already.".into());
        }
        if !self.social.players.contains_key(&m.0) {
            return Err(format!("{} is away.", m.1));
        }
        if let Some(pt) = self.combat.state.parties.list.get_mut(&n) {
            pt.leader = m.0;
        }
        let pt = self.combat.state.parties.list[&n].clone();
        for o in self.online(&pt) {
            self.answer(o, "status", &format!("{} leads the party now.", m.1));
        }
        self.leave_young_leader(n);
        self.keep_hired(n);
        self.parties_changed(n);
        self.tell_party(n);
        Ok(())
    }

    /// Sets how the party a player leads shares loot (/loot).
    pub(super) fn set_loot(&mut self, id: i64, args: &[&str]) -> Result<(), String> {
        let usage = "Use /loot free, /loot round, or /loot group and the quality to roll for and over: \
            poor, common, uncommon, rare or epic.";
        if args.is_empty() || args.len() > 2 {
            return Err(usage.into());
        }
        let rule = match args[0].to_lowercase().as_str() {
            "free" | "ffa" | "free-for-all" => FREE_LOOT,
            "round" | "round-robin" | "rr" => ROUND_ROBIN,
            "group" => GROUP_LOOT,
            _ => return Err(usage.into()),
        };
        let threshold = args.get(1).map(|t| t.to_lowercase());
        if let Some(t) = &threshold
            && (rule != GROUP_LOOT || !QUALITIES.contains(&t.as_str()))
        {
            return Err(usage.into());
        }
        let Some(n) = self.party_number(id) else {
            return Err("You aren't in a party.".into());
        };
        let pt = self.combat.state.parties.list.get_mut(&n).expect("the party");
        if pt.leader != id {
            return Err("Only your party's leader can set how it loots.".into());
        }
        pt.loot_rule = rule.into();
        if let Some(t) = threshold {
            pt.threshold = t;
        }
        let words = loot_rule_words(&pt.loot_rule, &pt.threshold);
        let pt = pt.clone();
        for o in self.online(&pt) {
            self.answer(o, "status", &format!("Loot is {words} now."));
        }
        self.parties_changed(n);
        self.tell_party(n);
        Ok(())
    }

    /// Takes a member out of a party, telling the rest their name and `told`, and settles it.
    fn drop_member(&mut self, n: i64, id: i64, told: &str) {
        let Some(pt) = self.combat.state.parties.list.get_mut(&n) else {
            return;
        };
        let Some(i) = pt.members.iter().position(|m| m.0 == id) else {
            return;
        };
        let (_, name) = pt.members.remove(i);
        self.combat.state.parties.of.remove(&id);
        let pt = self.combat.state.parties.list[&n].clone();
        for o in self.online(&pt) {
            self.answer(o, "status", &format!("{name} {told}"));
        }
        self.settle_party(n);
    }

    /// Ends a party that has no one online, or is down to one member and no hirelings, and
    /// otherwise makes sure it's led by someone online, then tells its members.
    pub(super) fn settle_party(&mut self, n: i64) {
        let Some(pt) = self.combat.state.parties.list.get(&n).cloned() else {
            return;
        };
        let online = self.online(&pt);
        let alone = pt.members.len() == 1 && pt.hirelings.is_empty();
        if pt.members.is_empty() || alone || online.is_empty() {
            // Hirelings go with a party its players leave, but are kept with their manager
            // through one whose players have all gone, to come back with them.
            if pt.members.is_empty() || !online.is_empty() {
                self.write_hired(pt.manager, Vec::new());
            }
            for h in &pt.hirelings {
                self.combat.state.parties.of.remove(&h.id);
                self.combat.state.parties.looks.remove(&h.id);
            }
            for (id, _) in &pt.members {
                self.combat.state.parties.of.remove(id);
                if online.contains(id) {
                    if alone {
                        self.answer(*id, "status", "Your party has broken up.");
                    }
                    self.no_party(*id);
                }
            }
            self.combat.state.parties.list.remove(&n);
            self.copies
                .pass_to_people(n, pt.members.iter().map(|m| m.0).collect());
            self.parties_changed(n);
            return;
        }
        if !online.contains(&pt.leader) {
            let leader = online[0];
            let name = pt
                .members
                .iter()
                .find(|m| m.0 == leader)
                .map(|m| m.1.clone())
                .unwrap_or_default();
            if let Some(pt) = self.combat.state.parties.list.get_mut(&n) {
                pt.leader = leader;
            }
            for o in &online {
                self.answer(*o, "status", &format!("{name} leads the party now."));
            }
            if self.leave_young_leader(n) {
                // It may be a party of one player now.
                return self.settle_party(n);
            }
        }
        self.keep_hired(n);
        self.parties_changed(n);
        self.tell_party(n);
    }

    /// Tells a player who's just entered, and its party, who's in it now, bringing back the
    /// hirelings it manages in a party of its own where it's in none.
    pub(super) fn party_enter(&mut self, id: i64) {
        match self.party_number(id) {
            Some(n) => self.settle_party(n),
            None => self.bring_back_hired(id),
        }
    }

    /// Marks a player who's left away in its party.
    pub(super) fn party_leave(&mut self, id: i64) {
        self.combat.state.parties.invites.remove(&id);
        self.combat.state.parties.looks.remove(&id);
        if let Some(n) = self.party_number(id) {
            self.settle_party(n);
        }
    }

    /// Sends each player's party frame to the rest of its party, when it's changed or the party
    /// has, as the game ticks.
    pub(super) fn tell_parties(&mut self) {
        let now = self.seconds();
        let ids: Vec<i64> = self.social.players.keys().copied().collect();
        for id in ids {
            let mates = self.party_mates(id);
            let version = self.party(id).map_or(0, |pt| pt.version);
            if mates.is_empty() {
                self.combat.state.parties.looks.remove(&id);
                continue;
            }
            let (sent, at, was) = self
                .combat
                .state
                .parties
                .looks
                .get(&id)
                .cloned()
                .unwrap_or_default();
            let fresh = version != was;
            if !fresh && now - at < PARTY_STATUS_EVERY {
                continue;
            }
            let Some(m) = self.party_status_of(id) else {
                continue;
            };
            let line = serde_json::to_string(&m).unwrap_or_default();
            if !fresh && line == sent {
                continue;
            }
            self.combat.state.parties.looks.insert(id, (line, now, version));
            for o in mates {
                self.send(o, &m);
            }
        }
    }

    /// What a player's party frame shows of it.
    pub(super) fn party_status_of(&self, id: i64) -> Option<ServerMessage> {
        let p = self.player(id)?;
        let u = self.combat.get(id)?;
        let mut out = PartyStatusFromServer {
            id,
            level: u.fighter.as_ref().map_or(p.level, |f| f.level),
            class: p.class.clone(),
            health: u.health.round(),
            max_health: u.max_health.round(),
            death: if p.ghost {
                "ghost".into()
            } else if p.dead {
                "dead".into()
            } else {
                String::new()
            },
            continent: p.continent.clone(),
            at: p.at.map(f64::round),
            zone: self
                .social
                .players
                .get(&id)
                .map(|m| m.zone_name.clone())
                .unwrap_or_default(),
            layer: 1,
            ..PartyStatusFromServer::default()
        };
        out.resource = self
            .combat
            .main_resource(id)
            .map(|(key, kind, have, max)| PartyResource {
                key,
                kind,
                have: have.round(),
                max: max.round(),
            });
        Some(ServerMessage::PartyStatus(out))
    }
}
