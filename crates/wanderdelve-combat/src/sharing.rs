//! Sharing loot (game/sharing.go): a party's members who share a kill share one bag on the body.
//! Gold is split when someone takes it, and items go by the party's rule: free-for-all,
//! round-robin, or group loot, which is round-robin under its threshold and need-or-greed rolls at
//! and over it. Quest items stay each member's own. Each member keeps a copy of the bag, which
//! sync_shared keeps alike.

use std::collections::BTreeMap;

use wanderdelve_protocol::messages::{LootRollEndFromServer, LootRollFromServer, ServerMessage};
use wanderdelve_rules::items::Entry;

use crate::bags::{can_wear, fits};
use crate::combat::Combat;
use crate::loot::{Holder, LootBag, ROLLING, coin_words};
use crate::state::CombatState;
use crate::time::{Time, seconds};
use crate::xp::KillGroup;

/// How long a roll waits for answers, in seconds.
pub const ROLL_FOR: f64 = 60.0;
pub const FREE_LOOT: &str = "free";
pub const GROUP_LOOT: &str = "group";
/// The qualities, worst first.
pub const QUALITIES: [&str; 5] = ["poor", "common", "uncommon", "rare", "epic"];

/// Whether a quality is a threshold or better.
pub fn at_least(quality: &str, threshold: &str) -> bool {
    let at = |q: &str| QUALITIES.iter().position(|x| *x == q);
    at(quality) >= at(threshold)
}

/// A need-or-greed roll for an item in a party's bag: what holds it, those sharing it, the slot,
/// who rolls, what each wants, and when it ends.
#[derive(Debug, Clone)]
pub struct LootRoll {
    pub holder: Holder,
    pub group: Vec<i64>,
    pub slot: usize,
    pub players: Vec<i64>,
    pub wants: BTreeMap<i64, String>,
    pub ends: Time,
}

impl<S: CombatState> Combat<S> {
    /// A party's bag, rolled for whose turn it is under its rule, its items owned as the rule
    /// says: by no one under free-for-all, held back for rolls at and over the threshold under
    /// group loot, and otherwise by whose turn it is.
    pub(crate) fn share_bag(
        &mut self,
        g: &KillGroup,
        roll: impl FnOnce(&mut Self, i64) -> LootBag,
    ) -> LootBag {
        let ids = &g.players;
        let mut turn = ids[0];
        if g.rule != FREE_LOOT {
            turn = self.state.loot_turn(ids[0], ids);
        }
        let mut bag = roll(self, turn);
        bag.group = ids.clone();
        bag.owners = vec![0; bag.items.len()];
        for (i, e) in bag.items.iter().enumerate() {
            let quality = e
                .as_ref()
                .map(|e| self.loot.items.resolve(e).0.quality)
                .unwrap_or_default();
            if g.rule == FREE_LOOT {
                continue;
            }
            if g.rule == GROUP_LOOT && at_least(&quality, &g.threshold) {
                bag.owners[i] = ROLLING;
                bag.to_roll.push(i);
            } else {
                bag.owners[i] = turn;
            }
        }
        bag
    }

    /// Rolls a party's bag on a mob: what drops for the party, owned as its rule says, and each
    /// member's quest items, their own.
    pub(crate) fn share_loot(&mut self, m: i64, g: &KillGroup) {
        let mut bag = self.share_bag(g, |c, looter| c.roll_loot(m, looter, false));
        for p in &g.players {
            for e in self.quest_drops(m, *p) {
                bag.items.push(Some(e));
                bag.owners.push(*p);
            }
        }
        self.keep_shared(&Holder::Body(m), &bag, &g.players, 0);
    }

    /// Keeps a party's bag on a holder for each of those sharing it it holds something for, and
    /// tells them, but `opener`.
    pub(crate) fn keep_shared(&mut self, h: &Holder, bag: &LootBag, players: &[i64], opener: i64) {
        for p in players {
            if bag.empty_for(*p) && !bag.waiting() {
                continue;
            }
            self.keep_bag(h, *p, bag.clone());
            if *p != opener {
                self.tell_lootable(*p, h, true);
            }
        }
    }

    /// Copies a player's copy of a party's bag to the others sharing it who still hold one.
    pub(crate) fn sync_shared(&mut self, h: &Holder, id: i64) {
        let Some(bag) = self.bag_of(h, id).cloned() else {
            return;
        };
        for o in &bag.group {
            if *o != id
                && let Some(b) = self.bag_mut(h, *o)
            {
                *b = bag.clone();
            }
        }
    }

    /// Shows the others sharing a bag what's left in it for them, after someone took from it or a
    /// roll ended: it stops being lootable for those it holds nothing for, and windows open on it
    /// show what's left.
    pub(crate) fn shared_changed(&mut self, h: &Holder, id: i64, except: Option<i64>) {
        let group = self.bag_of(h, id).map(|b| b.group.clone()).unwrap_or_default();
        for q in group {
            if Some(q) == except || !self.present(q) {
                continue;
            }
            let Some(bag) = self.bag_of(h, q) else { continue };
            if bag.empty_for(q) {
                if !self.rolls_on(h, q) {
                    self.drop_bag(h, q);
                }
                self.tell_lootable(q, h, false);
                continue;
            }
            self.tell_lootable(q, h, true);
            if self.loot.looting.get(&q).is_some_and(|l| l.contains(h)) {
                self.send_loot(q);
            }
        }
    }

    /// Gives a shared bag's gold to those sharing it who are here, each an even share and the one
    /// taking it what's left over.
    pub(crate) fn split_gold(&mut self, h: &Holder, id: i64) {
        let Some(bag) = self.bag_of(h, id) else { return };
        let (gold, group) = (bag.gold, bag.group.clone());
        let mut here: Vec<i64> = group.into_iter().filter(|q| self.present(*q)).collect();
        if !here.contains(&id) {
            here.push(id);
        }
        let share = gold / here.len() as i64;
        for q in &here {
            let mut copper = share;
            if *q == id {
                copper += gold - share * here.len() as i64;
            }
            if copper > 0 {
                self.add_gold(*q, copper);
                self.answer(
                    *q,
                    "status",
                    &format!("Your share of the loot is {}.", coin_words(copper)),
                );
            }
        }
        if let Some(bag) = self.bag_mut(h, id) {
            bag.gold = 0;
        }
        self.sync_shared(h, id);
    }

    /// Starts the rolls a party's bag holds back, as someone sharing it opens what holds it:
    /// everyone sharing it who's here rolls.
    pub(crate) fn start_rolls(&mut self, h: &Holder, id: i64) {
        let Some(bag) = self.bag_of(h, id).filter(|b| b.waiting()).cloned() else {
            return;
        };
        let players: Vec<i64> = bag.group.iter().copied().filter(|q| self.present(*q)).collect();
        for slot in &bag.to_roll {
            self.start_roll(h, &bag, *slot, &players);
        }
        if let Some(b) = self.bag_mut(h, id) {
            b.to_roll.clear();
        }
        self.sync_shared(h, id);
    }

    /// Asks each player sharing a bag to roll for the item in a slot.
    fn start_roll(&mut self, h: &Holder, bag: &LootBag, slot: usize, players: &[i64]) {
        let Some(e) = bag.items.get(slot).cloned().flatten() else {
            return;
        };
        self.loot.next_roll += 1;
        let n = self.loot.next_roll;
        for p in players {
            let m = LootRollFromServer {
                roll: n,
                item: self.shown_item(*p, &format!("loot:{slot}"), &e),
                seconds: ROLL_FOR,
                need: self.can_need(*p, &e),
            };
            self.send(*p, &ServerMessage::LootRoll(m));
        }
        let r = LootRoll {
            holder: h.clone(),
            group: bag.group.clone(),
            slot,
            players: players.to_vec(),
            wants: BTreeMap::new(),
            ends: self.now().add(seconds(ROLL_FOR)),
        };
        self.loot.rolls.insert(n, r);
    }

    /// Whether any roll is still going on a holder's bag that a player shares.
    pub(crate) fn rolls_on(&self, h: &Holder, id: i64) -> bool {
        self.loot
            .rolls
            .values()
            .any(|r| &r.holder == h && r.group.contains(&id))
    }

    /// Whether a player can roll need on an item: anything but gear it can't wear, by its
    /// class's armor and weapons, whatever its level.
    pub(crate) fn can_need(&self, id: i64, e: &Entry) -> bool {
        let (it, known) = self.loot.items.resolve(e);
        if !known || it.slot.is_empty() {
            return true;
        }
        let f = self.units.get(&id).and_then(|u| u.fighter.as_ref());
        let (class, build, level) = match f {
            Some(f) => (f.class.as_deref(), f.build.clone(), f.level),
            None => (None, Default::default(), 0),
        };
        let also = self.gear_allowed(id);
        fits(&it.slot)
            .iter()
            .any(|slot| can_wear(class, &build, level.max(it.required()), &it, slot, &also).is_ok())
    }

    /// Takes a player's answer to a roll (lootRoll), and ends the roll once everyone's answered.
    pub fn answer_roll(&mut self, id: i64, roll: i64, want: &str) {
        if !self.present(id) {
            return;
        }
        let Some(r) = self
            .loot
            .rolls
            .get(&roll)
            .filter(|r| r.players.contains(&id))
            .cloned()
        else {
            return self.answer(id, "error", "That roll is over.");
        };
        if !["need", "greed", "pass"].contains(&want) {
            return self.answer(id, "error", "Roll need, greed or pass.");
        }
        if r.wants.contains_key(&id) {
            return self.answer(id, "error", "You've answered that roll already.");
        }
        let item = self.rolled_item(&r);
        if want == "need" && !item.is_some_and(|e| self.can_need(id, &e)) {
            return self.answer(id, "error", "You can't equip that, so you can't roll need on it.");
        }
        let r = self.loot.rolls.get_mut(&roll).expect("the roll");
        r.wants.insert(id, want.to_string());
        if r.wants.len() == r.players.len() {
            self.end_roll(roll);
        }
    }

    /// Someone sharing a roll's bag who still holds a copy.
    fn roll_keeper(&self, r: &LootRoll) -> Option<i64> {
        r.group
            .iter()
            .copied()
            .find(|q| self.bag_of(&r.holder, *q).is_some())
    }

    fn rolled_item(&self, r: &LootRoll) -> Option<Entry> {
        let q = self.roll_keeper(r)?;
        self.bag_of(&r.holder, q)?.items.get(r.slot).cloned().flatten()
    }

    /// Ends the rolls whose time is up, those who didn't answer passing, as combat ticks.
    pub(crate) fn end_rolls(&mut self, now: Time) {
        let due: Vec<i64> = self
            .loot
            .rolls
            .iter()
            .filter(|(_, r)| !now.before(r.ends))
            .map(|(n, _)| *n)
            .collect();
        for n in due {
            self.end_roll(n);
        }
    }

    fn roll_100(&mut self) -> i64 {
        1 + (((self.roll)() * 100.0) as i64).min(99)
    }

    /// Settles a roll: need beats greed, and the highest of 1 to 100 wins among those who chose
    /// the same, rolled again on a tie, up to ten times. The winner gets the item in their bags,
    /// or in the bag as theirs when they've no room. With everyone passing, it's anyone's.
    /// Everyone rolling hears how it went.
    fn end_roll(&mut self, n: i64) {
        let Some(r) = self.loot.rolls.remove(&n) else {
            return;
        };
        let Some(e) = self.rolled_item(&r) else { return };
        let name = self.loot.items.resolve(&e).0.name;
        let name_of = |c: &Self, id: i64| {
            c.units
                .get(&id)
                .map_or("Someone".to_string(), |u| u.body.name.clone())
        };
        let mut lines = Vec::new();
        let mut winner = 0;
        for want in ["need", "greed"] {
            let mut best: Vec<i64> = Vec::new();
            let mut top = 0;
            for id in r.players.clone() {
                if r.wants.get(&id).map(String::as_str) != Some(want) {
                    continue;
                }
                let n = self.roll_100();
                lines.push(format!("{} rolls {n} ({want}) for {name}.", name_of(self, id)));
                if n > top {
                    (top, best) = (n, vec![id]);
                } else if n == top {
                    best.push(id);
                }
            }
            let mut tries = 0;
            while best.len() > 1 && tries < 10 {
                let (mut again, mut top) = (Vec::new(), 0);
                for id in best {
                    let n = self.roll_100();
                    if n > top {
                        (top, again) = (n, vec![id]);
                    } else if n == top {
                        again.push(id);
                    }
                }
                best = again;
                tries += 1;
            }
            if let Some(w) = best.first() {
                winner = *w;
                break;
            }
        }
        let Some(keeper) = self.roll_keeper(&r) else {
            return;
        };
        let given = winner != 0 && self.present(winner) && self.give(winner, &e, e.count.max(1)).is_ok();
        if let Some(bag) = self.bag_mut(&r.holder, keeper) {
            if winner == 0 {
                bag.owners[r.slot] = 0;
            } else if given {
                bag.items[r.slot] = None;
            } else {
                bag.owners[r.slot] = winner;
            }
        }
        self.sync_shared(&r.holder, keeper);
        lines.push(match winner {
            0 => format!("Everyone passed on {name}: anyone can loot it."),
            w if given => format!("{} wins {name}.", name_of(self, w)),
            w => format!(
                "{} wins {name}, and it waits on the body for them.",
                name_of(self, w)
            ),
        });
        for id in &r.players {
            if self.present(*id) {
                self.send(
                    *id,
                    &ServerMessage::LootRollEnd(LootRollEndFromServer { roll: n }),
                );
                for line in &lines {
                    self.answer(*id, "status", line);
                }
            }
        }
        self.shared_changed(&r.holder, keeper, None);
    }
}
