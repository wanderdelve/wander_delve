//! A full suit of rolled gear for a level, for an admin testing a dungeon at its level (/give suit).

use wanderdelve_rules::items::{EQUIPMENT_SLOTS, Entry, ONE_HANDED, TWO_HANDED, Wanted};

use crate::combat::Combat;
use crate::gear::{armor_for, gear_for};
use crate::state::CombatState;

/// What a suit did: what's worn in each slot after it, with its item level, and what it took off
/// and couldn't fit in the bags, which stays worn.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Suit {
    pub worn: Vec<(String, String, i64)>,
    pub unfit: Vec<String>,
}

/// The template slot and the armor or weapon type to roll for a worn place, by the armor the
/// class wears and the weapons it holds. None for a place it holds nothing in.
fn wanted_for(place: &str, armor: &str, main: &str, off: &str) -> Option<(&'static str, String)> {
    let armored = [
        "head",
        "shoulders",
        "chest",
        "wrists",
        "hands",
        "waist",
        "legs",
        "feet",
    ];
    if let Some(slot) = armored.into_iter().find(|s| *s == place) {
        return Some((slot, armor.to_string()));
    }
    let (slot, kind) = match place {
        "neck" => ("neck", ""),
        "back" => ("back", ""),
        "finger1" | "finger2" => ("finger", ""),
        "trinket1" | "trinket2" => ("trinket", ""),
        "mainHand" if TWO_HANDED.contains(&main) => ("twoHand", main),
        "mainHand" if !main.is_empty() => ("oneHand", main),
        "offHand" if ONE_HANDED.contains(&off) => ("oneHand", off),
        "offHand" if !off.is_empty() && off != "none" => ("offHand", off),
        _ => return None,
    };
    Some((slot, kind.to_string()))
}

impl<S: CombatState> Combat<S> {
    /// Rolls a piece of gear at `level` for each slot a player's class wears something in, of
    /// its armor and weapons with its primary stat, and puts on each that beats what's there.
    /// What it takes off goes to the bags.
    pub fn give_suit(&mut self, id: i64, level: i64) -> Result<Suit, String> {
        let Some((class, build)) = self
            .units
            .get(&id)
            .and_then(|u| u.fighter.as_ref())
            .and_then(|f| Some((f.class.clone()?, f.build.clone())))
        else {
            return Err("You have no class to dress for.".into());
        };
        let armor = armor_for(&class, level);
        let (main, off) = gear_for(&class, &build, level);
        let primary = self.first_primary(id);
        let lib = self.loot.items.clone();
        let mut suit = Suit::default();
        let take_off = |b: &mut crate::bags::Bags, place: &str, suit: &mut Suit| -> bool {
            let Some(old) = b.worn.get(place).cloned() else {
                return true;
            };
            let (was, _) = lib.resolve(&old);
            if b.carry(&was, &old, 1) {
                b.worn.remove(place);
                return true;
            }
            suit.unfit.push(was.name.clone());
            false
        };
        for place in EQUIPMENT_SLOTS {
            let Some((slot, kind)) = wanted_for(place, &armor, &main, &off) else {
                continue;
            };
            let wanted = Wanted {
                level,
                slot: slot.into(),
                primary: primary.clone(),
                kind,
            };
            let Some(e) = lib.roll(&wanted, &mut || self.dice()) else {
                continue;
            };
            let (it, _) = lib.resolve(&e);
            let b = self.loot.bags.entry(id).or_default();
            let better = b
                .worn
                .get(*place)
                .is_none_or(|old| lib.resolve(old).0.item_level < it.item_level);
            if better && take_off(b, place, &mut suit) {
                b.worn.insert(place.to_string(), e);
            }
        }
        // A two-hander leaves nothing in the off hand.
        let b = self.loot.bags.entry(id).or_default();
        let two = |e: &Entry| lib.resolve(e).0.slot == "twoHand";
        if b.worn.get("mainHand").is_some_and(two) {
            take_off(b, "offHand", &mut suit);
        }
        for place in EQUIPMENT_SLOTS {
            if let Some(e) = b.worn.get(*place) {
                let (it, _) = lib.resolve(e);
                suit.worn
                    .push((place.to_string(), it.name.clone(), it.item_level));
            }
        }
        self.bags_changed(id);
        self.redress(id);
        Ok(suit)
    }
}
