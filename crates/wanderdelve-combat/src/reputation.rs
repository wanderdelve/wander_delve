//! Reputation (game/reputation.go): a player's standing with each of the world's factions it has
//! met, as points, 0 at the bottom of Neutral. Every source of standing goes through
//! change_standing. Placed mobs and NPCs of a faction treat each player by its standing with it:
//! Hostile or worse, they attack on sight; otherwise an NPC can be fought only by those at war
//! with its faction, and a creature by those under Friendly or at war. Under Neutral, an NPC
//! won't talk, trade, train or give quests.

use wanderdelve_protocol::messages::{
    NeedStanding, ReactionFromServer, ServerMessage, ShownStanding, ShownStandingReward, StandingFromServer,
    StandingsFromServer,
};
use wanderdelve_rules::items::StandingNeed as ItemStandingNeed;
use wanderdelve_world::StandingChange;
use wanderdelve_world::factions::{Faction, STANDINGS, clamp_points, standing_at, standing_index};
use wanderdelve_world::quests::Quest;

use crate::Time;
use crate::combat::{Combat, distance};
use crate::lore::Met;
use crate::state::CombatState;

/// The highest standing a character is at war with a faction at, set or not: Hostile.
const FORCED_AT_WAR: usize = 1;
const NEUTRAL: usize = 3;
const FRIENDLY: usize = 4;

/// How far off a faction's mobs are told again how they react, as a standing changes.
const REACT_FT: f64 = 600.0;

/// How often a player kept out of an area is told why, in seconds.
const KEPT_OUT_EVERY: f64 = 5.0;

/// How much less a faction's vendor charges, by standing, as a share of the price.
fn discount(standing: &str) -> f64 {
    match standing {
        "friendly" => 0.05,
        "honored" => 0.10,
        "revered" => 0.15,
        "exalted" => 0.20,
        _ => 0.0,
    }
}

fn shown(f: &Faction, st: &Met) -> ShownStanding {
    let at = standing_at(st.points);
    ShownStanding {
        id: f.id.clone(),
        name: f.name.clone(),
        text: f.text.clone(),
        group: f.group.clone(),
        points: st.points,
        standing: STANDINGS[at].id.into(),
        at_war: st.at_war || at <= FORCED_AT_WAR,
        inactive: st.inactive,
        watched: st.watched,
        peaceful: f.peaceful,
    }
}

impl<S: CombatState> Combat<S> {
    /// A player's points with a faction, its start for one it hasn't met.
    pub fn points_with(&self, id: i64, faction: &str) -> i64 {
        if let Some(st) = self.lore.players.get(&id).and_then(|l| l.standings.get(faction)) {
            return st.points;
        }
        self.lore.world.faction(faction).map_or(0, |f| f.start)
    }

    /// The index in STANDINGS of a player's standing with a faction.
    pub fn standing_with(&self, id: i64, faction: &str) -> usize {
        standing_at(self.points_with(id, faction))
    }

    /// Whether a player is at war with a faction: it set it so, or it's Hostile or worse.
    pub fn at_war(&self, id: i64, faction: &str) -> bool {
        self.standing_with(id, faction) <= FORCED_AT_WAR
            || self
                .lore
                .players
                .get(&id)
                .and_then(|l| l.standings.get(faction))
                .is_some_and(|s| s.at_war)
    }

    /// Keeps a faction a player has met differently in its reputation panel (keepStanding): at
    /// war, inactive, or watched in place of experience, only one at a time.
    pub fn keep_standing(&mut self, id: i64, faction: &str, flag: &str, on: bool) {
        let w = self.lore.world.clone();
        let Some(f) = w.faction(faction) else { return };
        let Some(points) = self.lore_mut(id).standings.get(faction).map(|s| s.points) else {
            return;
        };
        match flag {
            "atWar" => {
                if on && f.peaceful {
                    self.answer(id, "error", &format!("You can't go to war with {}.", f.name));
                } else {
                    if !on && standing_at(points) <= FORCED_AT_WAR {
                        let why = format!("You're at war with {} while they're hostile to you.", f.name);
                        self.answer(id, "error", &why);
                    }
                    self.lore_mut(id).standings.get_mut(faction).unwrap().at_war = on;
                }
            }
            "inactive" => self.lore_mut(id).standings.get_mut(faction).unwrap().inactive = on,
            "watched" => {
                let others: Vec<String> = self
                    .lore_mut(id)
                    .standings
                    .iter_mut()
                    .filter(|(k, s)| s.watched && *k != faction)
                    .map(|(k, s)| {
                        s.watched = false;
                        k.clone()
                    })
                    .collect();
                for k in others {
                    self.save_standing(id, &k);
                }
                self.lore_mut(id).standings.get_mut(faction).unwrap().watched = on;
            }
            _ => return,
        }
        self.save_standing(id, faction);
        self.send_standings(id);
        if flag == "atWar" {
            self.react_again(id, faction);
        }
    }

    /// Sends a player its standing with each faction it has met, in the world's order.
    pub fn send_standings(&mut self, id: i64) {
        let w = self.lore.world.clone();
        let lore = self.lore.players.get(&id);
        let standings = w
            .factions
            .iter()
            .filter_map(|f| lore?.standings.get(&f.id).map(|st| shown(f, st)))
            .collect();
        self.send(id, &ServerMessage::Standings(StandingsFromServer { standings }));
    }

    /// Shows a player entering the factions it has met; the page starts with none.
    pub fn greet_standings(&mut self, id: i64) {
        if self
            .lore
            .players
            .get(&id)
            .is_some_and(|l| !l.standings.is_empty())
        {
            self.send_standings(id);
        }
    }

    /// Has a player meet a faction, if it hasn't, at the faction's start, and says whether it was
    /// new.
    pub(crate) fn meet(&mut self, id: i64, faction: &str) -> bool {
        let Some(start) = self.lore.world.faction(faction).map(|f| f.start) else {
            return false;
        };
        let lore = self.lore_mut(id);
        if lore.standings.contains_key(faction) {
            return false;
        }
        lore.standings.insert(
            faction.to_string(),
            Met {
                points: start,
                ..Met::default()
            },
        );
        self.save_standing(id, faction);
        true
    }

    /// Changes a player's standing with a faction by `amount`, meeting it first if it hasn't. A
    /// gain with `up_to`, a standing's id, stops at the bottom of that standing. The faction's
    /// links each get their share of what it gained, and none of a loss. It tells the player,
    /// and gives what it changed by.
    pub fn change_standing(&mut self, id: i64, faction: &str, mut amount: i64, up_to: &str) -> i64 {
        // A gain is a share more by what the player's statuses give, as an origin's do.
        if amount > 0 {
            amount = (amount as f64 * (1.0 + self.share_of(id, "reputationGain"))).round() as i64;
        }
        let changed = self.change_one(id, faction, amount, up_to);
        let w = self.lore.world.clone();
        if let Some(f) = w.faction(faction)
            && changed > 0
        {
            for link in f.links.iter().filter(|l| l.faction != faction) {
                self.change_one(
                    id,
                    &link.faction,
                    (changed as f64 * link.share).round() as i64,
                    "",
                );
            }
        }
        changed
    }

    /// Makes each of `changes` to a player's standing.
    pub fn change_standings(&mut self, id: i64, changes: &[StandingChange]) {
        for c in changes {
            self.change_standing(id, &c.faction, c.amount, &c.up_to);
        }
    }

    /// change_standing for one faction, not its links.
    fn change_one(&mut self, id: i64, faction: &str, amount: i64, up_to: &str) -> i64 {
        let w = self.lore.world.clone();
        let Some(f) = w.faction(faction) else { return 0 };
        if amount == 0 {
            return 0;
        }
        let met = self.meet(id, faction);
        let points = self.lore_mut(id).standings[faction].points;
        let mut target = clamp_points(points + amount);
        if let Some(cap) = standing_index(up_to)
            && amount > 0
        {
            target = target.min(points.max(STANDINGS[cap].from));
        }
        let changed = target - points;
        if changed == 0 {
            if met {
                self.send_standings(id);
            }
            return 0;
        }
        let before = standing_at(points);
        self.lore_mut(id).standings.get_mut(faction).unwrap().points = target;
        self.save_standing(id, faction);
        let after = standing_at(target);
        let reached = if after != before { STANDINGS[after].id } else { "" };
        if met {
            self.send_standings(id);
        }
        let st = self.lore_mut(id).standings[faction];
        self.send(
            id,
            &ServerMessage::Standing(StandingFromServer {
                standing: shown(f, &st),
                gained: changed,
                reached: reached.into(),
            }),
        );
        if after != before {
            if w.quests.standing_quests {
                self.quests_changed(id);
            }
            self.react_again(id, faction);
        }
        let way = if changed < 0 { "decreased" } else { "increased" };
        let said = format!("Reputation with {} {way} by {}.", f.name, changed.abs());
        self.answer(id, "status", &said);
        if !reached.is_empty() {
            let said = format!("You are now {} with {}.", STANDINGS[after].name, f.name);
            self.answer(id, "status", &said);
        }
        changed
    }

    /// The world's faction with that id, or name in any case.
    pub fn faction_named(&self, name: &str) -> Option<Faction> {
        let w = &self.lore.world;
        w.faction(name)
            .or_else(|| w.factions.iter().find(|f| f.name.eq_ignore_ascii_case(name)))
            .cloned()
    }

    /// What handing a quest in does to standing, as the quest window shows it, leaving out
    /// factions the world hasn't got.
    pub(crate) fn standing_rewards(&self, q: &Quest) -> Vec<ShownStandingReward> {
        q.rewards
            .reputation
            .iter()
            .filter(|c| c.amount != 0)
            .filter_map(|c| {
                let f = self.lore.world.faction(&c.faction)?;
                Some(ShownStandingReward {
                    faction: f.id.clone(),
                    name: f.name.clone(),
                    amount: c.amount,
                })
            })
            .collect()
    }

    /// How a mob of a faction stands to a player: the reaction it shows them, whether they're
    /// enemies, and whether it attacks them on sight; None for a mob of no faction.
    pub fn stance_for(&self, m: i64, player: i64) -> Option<(String, bool, bool)> {
        let d = self.units.get(&m)?.mob.as_ref()?;
        if d.faction.is_empty() || self.lore.world.faction(&d.faction).is_none() || !self.present(player) {
            return None;
        }
        let at = self.standing_with(player, &d.faction);
        let reaction = |r: &str| r.to_string();
        Some(if at <= FORCED_AT_WAR {
            (reaction("hostile"), true, true)
        } else if self.at_war(player, &d.faction) {
            (reaction("hostile"), true, false)
        } else if d.npc() && at < NEUTRAL {
            (reaction("neutral"), false, false)
        } else if d.npc() {
            (d.reaction.clone(), false, false)
        } else if at < FRIENDLY {
            (reaction("neutral"), true, false)
        } else {
            (reaction("friendly"), false, false)
        })
    }

    /// stance_for in combat, for a unit on the players' side, a player or its summon: whether
    /// they're enemies and whether the mob attacks on sight.
    pub(crate) fn faction_stance(&self, m: i64, u: i64) -> Option<(bool, bool)> {
        let unit = self.units.get(&u)?;
        let player = if unit.player {
            u
        } else {
            crate::summons::summon_of(unit)?.owner
        };
        self.stance_for(m, player).map(|(_, enemy, aggro)| (enemy, aggro))
    }

    /// Whether an NPC won't deal with a player, being of a faction it's under Neutral with or at
    /// war with, telling the player so.
    pub(crate) fn shuns(&mut self, id: i64, m: i64) -> bool {
        let Some(u) = self.units.get(&m) else { return false };
        let Some(d) = u.mob.as_ref() else { return false };
        if !d.npc() || d.faction.is_empty() || self.lore.world.faction(&d.faction).is_none() {
            return false;
        }
        let faction = d.faction.clone();
        if self.standing_with(id, &faction) >= NEUTRAL && !self.at_war(id, &faction) {
            return false;
        }
        let why = format!("{} won't deal with you.", u.body.name);
        self.answer(id, "error", &why);
        true
    }

    /// Tells a player how the mobs of a faction near it react to it now.
    pub(crate) fn react_again(&mut self, id: i64, faction: &str) {
        let Some(p) = self.units.get(&id) else { return };
        let (continent, at) = (p.body.continent.clone(), p.body.at);
        let near: Vec<i64> = self
            .mob_order
            .iter()
            .copied()
            .filter(|m| {
                self.units.get(m).is_some_and(|u| {
                    u.body.continent == continent
                        && distance(u.body.at, at) <= REACT_FT
                        && u.mob.as_ref().is_some_and(|d| d.faction == faction)
                })
            })
            .collect();
        for m in near {
            if let Some((reaction, ..)) = self.stance_for(m, id) {
                self.send(
                    id,
                    &ServerMessage::Reaction(ReactionFromServer { id: m, reaction }),
                );
            }
        }
    }

    /// Whether a faction keeps a player from moving to `to`: into an area it closes to those
    /// under a standing with it, from outside it. One already inside can walk on, and out. It
    /// tells the player why, at most every few seconds.
    pub fn kept_out(&mut self, id: i64, to: [f64; 3], now: Time) -> bool {
        let Some(p) = self.units.get(&id) else {
            return false;
        };
        let (continent, at) = (p.body.continent.clone(), p.body.at);
        let w = self.lore.world.clone();
        for f in &w.factions {
            for c in &f.closes {
                let below = standing_index(&c.below);
                if c.continent != continent || below.is_none_or(|b| self.standing_with(id, &f.id) >= b) {
                    continue;
                }
                let Some(a) = w.area(&c.continent, &c.area) else {
                    continue;
                };
                if !a.holds(to[0], to[2]) || a.holds(at[0], at[2]) {
                    continue;
                }
                let lore = self.lore_mut(id);
                if lore.kept_out_at == Time::ZERO
                    || crate::time::secs(now.sub(lore.kept_out_at)) >= KEPT_OUT_EVERY
                {
                    lore.kept_out_at = now;
                    let why = format!(
                        "{} won't let you in. You need to be {} with them.",
                        f.name,
                        STANDINGS[below.unwrap()].name
                    );
                    self.answer(id, "error", &why);
                }
                return true;
            }
        }
        false
    }

    /// How much less a vendor charges a player, by its standing with the vendor's faction.
    pub(crate) fn discount_of(&self, id: i64, m: i64) -> f64 {
        let faction = self.mob_of(m).map(|d| d.faction.clone()).unwrap_or_default();
        if faction.is_empty() || self.lore.world.faction(&faction).is_none() {
            return 0.0;
        }
        discount(STANDINGS[self.standing_with(id, &faction)].id)
    }

    /// A price with a vendor's discount for a player taken off, at least 1 copper for any.
    pub(crate) fn price_at(&self, id: i64, m: i64, price: i64) -> i64 {
        if price <= 0 {
            return price;
        }
        ((price as f64 * (1.0 - self.discount_of(id, m))).round() as i64).max(1)
    }

    /// Whether a player has at least a standing with a faction; a need of a faction or standing
    /// the world hasn't got is never met.
    pub fn has_standing(&self, id: i64, faction: &str, standing: &str) -> bool {
        self.lore.world.faction(faction).is_some()
            && standing_index(standing).is_some_and(|at| self.standing_with(id, faction) >= at)
    }

    /// A need of a standing as a player reads it, "Honored with Timberfolk".
    pub fn standing_words(&self, faction: &str, standing: &str) -> String {
        let name = self
            .lore
            .world
            .faction(faction)
            .map_or(faction, |f| f.name.as_str());
        match standing_index(standing) {
            Some(at) => format!("{} with {name}", STANDINGS[at].name),
            None => format!("{standing} with {name}"),
        }
    }

    /// The standing a player has with a faction before meeting it, or "" for one the world
    /// hasn't got.
    pub(crate) fn start_standing(&self, faction: &str) -> String {
        match self.lore.world.faction(faction) {
            Some(f) if !faction.is_empty() => STANDINGS[standing_at(f.start)].id.into(),
            _ => String::new(),
        }
    }

    /// A standing need as play checks it.
    pub(crate) fn need_of(&self, n: Option<&ItemStandingNeed>) -> Option<NeedStanding> {
        let n = n?;
        Some(NeedStanding {
            text: self.standing_words(&n.faction, &n.standing),
            faction: n.faction.clone(),
            standing: n.standing.clone(),
            start: self.start_standing(&n.faction),
        })
    }
}
