//! The commands for everyone that work on characters (/inspect and /spar), and those only system
//! admins may use (game/commands.go, inspect.go, bags.go's /give and reputation.go's
//! /reputation): setting a level, holding weapons, teleporting, and giving items, copper,
//! standing and flags.

use wanderdelve_protocol::messages::{InspectedFromServer, ServerMessage};
use wanderdelve_rules::items::{EQUIPMENT_SLOTS, OFF_HANDS, ONE_HANDED, TWO_HANDED};
use wanderdelve_world::SPAWN_SPREAD_FT;

use super::Game;
use super::home::NO_SPAWN_TEXT;

/// How near someone has to be to inspect them, in feet.
pub const INSPECT_REACH_FT: f64 = 90.0;
/// The highest level /level takes.
pub const MAX_LEVEL: i64 = 100;

/// The commands only system admins may use, with how to use each.
pub const ADMIN_COMMANDS: &[(&str, &str)] = &[
    ("combatdebug", "/combatdebug [on or off]"),
    (
        "flag",
        "/flag [player] to list someone's flags, or /flag <flag id> <on or off> [player]",
    ),
    (
        "give",
        "/give <item id> [count], /give gold <copper>, /give rolled <level> [slot], or /give suit [level]",
    ),
    ("level", "/level <1 to 100>"),
    ("reputation", "/reputation <faction> <points, less for a loss>"),
    (
        "teleport",
        "/teleport <x> <z> [continent], /teleport spawn or /teleport home",
    ),
    ("weapon", "/weapon <main hand> [off hand]"),
];

fn usage(name: &str) -> String {
    let all = super::commands::COMMANDS.iter().chain(ADMIN_COMMANDS);
    let usage = all
        .filter(|(n, _)| *n == name)
        .map(|(_, u)| *u)
        .next()
        .unwrap_or("");
    format!("Use {usage}.")
}

/// On or off from a command's arguments: none flips `now`.
fn on_off(args: &[&str], now: bool) -> Option<bool> {
    match args {
        [] => Some(!now),
        [a] if a.eq_ignore_ascii_case("on") => Some(true),
        [a] if a.eq_ignore_ascii_case("off") => Some(false),
        _ => None,
    }
}

impl Game {
    /// Whether a player may use the admin commands.
    pub(super) fn is_admin(&self, id: i64) -> bool {
        self.player(id).is_some_and(|p| p.admin)
    }

    /// Shows a player what someone near it wears (/inspect).
    pub(super) fn inspect(&mut self, id: i64, args: &[&str]) -> Result<(), String> {
        let [name] = args else {
            return Err("Use /inspect and one name.".into());
        };
        let Some((me, continent, at)) = self
            .player(id)
            .map(|p| (p.name.clone(), p.continent.clone(), p.at))
        else {
            return Ok(());
        };
        if name.eq_ignore_ascii_case(&me) {
            return Err("That's you: your character window shows what you wear.".into());
        }
        let found = self
            .combat
            .state
            .by_id
            .keys()
            .copied()
            .find(|o| self.player(*o).is_some_and(|p| p.name.eq_ignore_ascii_case(name)));
        let Some(o) = found else {
            return Err(format!("No one called {name} is near you."));
        };
        let (o_name, o_continent, o_at, title) = {
            let p = self.player(o).expect("found playing");
            (p.name.clone(), p.continent.clone(), p.at, p.title.clone())
        };
        let far = (o_at[0] - at[0]).hypot(o_at[2] - at[2]).hypot(o_at[1] - at[1]);
        if o_continent != continent || far > INSPECT_REACH_FT {
            return Err(format!("{o_name} is too far away to inspect."));
        }
        let f = self.combat.get(o).and_then(|u| u.fighter.as_ref());
        let worn = self.combat.bags(o).worn;
        let mut m = InspectedFromServer {
            id: o,
            name: o_name,
            level: f.map_or(0, |f| f.level),
            class: f
                .and_then(|f| f.class.as_ref())
                .map(|c| c.name.clone())
                .unwrap_or_default(),
            title: self
                .world
                .achievements
                .get(&title)
                .map(|a| a.title.clone())
                .unwrap_or_default(),
            items: Vec::new(),
        };
        for slot in EQUIPMENT_SLOTS {
            if let Some(e) = worn.get(*slot) {
                let mut s = self.combat.shown_item(o, slot, e);
                (s.price, s.sell_price, s.durability, s.repair_cost) = (0, 0, [0, 0], 0);
                m.items.push(s);
            }
        }
        self.send(id, &ServerMessage::Inspected(m));
        Ok(())
    }

    /// Has training dummies in reach swing back at a player, or stop (/spar).
    pub(super) fn spar(&mut self, id: i64, args: &[&str]) -> Result<(), String> {
        let now = self
            .combat
            .get(id)
            .and_then(|u| u.fighter.as_ref())
            .is_some_and(|f| f.sparring);
        let on = on_off(args, now).ok_or_else(|| "usage: /spar [on or off]".to_string())?;
        self.combat.set_sparring(id, on);
        let text = if on {
            "Training dummies in reach now swing back at you, for 5% of your health. They won't kill you."
        } else {
            "Training dummies have stopped swinging at you."
        };
        self.answer(id, "reply", text);
        Ok(())
    }

    /// Runs an admin command, if `name` is one. None when it isn't.
    pub(super) fn admin_command(&mut self, id: i64, name: &str, args: &[&str]) -> Option<Result<(), String>> {
        if !ADMIN_COMMANDS.iter().any(|(n, _)| *n == name) {
            return None;
        }
        if !self.is_admin(id) {
            return Some(Err(format!("You can't use /{name}.")));
        }
        Some(match name {
            "combatdebug" => self.combat_debug_command(id, args),
            "flag" => self.flag_command(id, args),
            "give" => self.give_command(id, args),
            "level" => self.level_command(id, args),
            "reputation" => self.reputation_command(id, args),
            "teleport" => self.teleport_command(id, args),
            _ => self.weapon_command(id, args),
        })
    }

    fn combat_debug_command(&mut self, id: i64, args: &[&str]) -> Result<(), String> {
        let now = self.player(id).is_some_and(|p| p.combat_debug);
        let on = on_off(args, now).ok_or_else(|| usage("combatdebug"))?;
        if let Some(mut p) = self.player_mut(id) {
            p.combat_debug = on;
        }
        let text = if on {
            "Combat debug is on."
        } else {
            "Combat debug is off."
        };
        self.answer(id, "reply", text);
        Ok(())
    }

    /// Lists the flags the admin or someone playing has, or gives or takes one.
    fn flag_command(&mut self, id: i64, args: &[&str]) -> Result<(), String> {
        let (change, name) = match args {
            [] => (None, None),
            [name] => (None, Some(*name)),
            [flag, on] => (Some((*flag, *on)), None),
            [flag, on, name] => (Some((*flag, *on)), Some(*name)),
            _ => return Err(usage("flag")),
        };
        let who = match name {
            None => id,
            Some(name) => self
                .combat
                .state
                .by_id
                .keys()
                .copied()
                .find(|o| self.player(*o).is_some_and(|p| p.name.eq_ignore_ascii_case(name)))
                .ok_or_else(|| format!("No one called {name} is playing."))?,
        };
        let called = self.player(who).map(|p| p.name.clone()).unwrap_or_default();
        let Some((flag, on)) = change else {
            let flags = self.combat.flags(who);
            let text = if flags.is_empty() {
                format!("{called} has no flags.")
            } else {
                let flags: Vec<&str> = flags.iter().map(String::as_str).collect();
                format!("{called} has: {}.", flags.join(", "))
            };
            self.answer(id, "reply", &text);
            return Ok(());
        };
        let on = on_off(&[on], false).ok_or_else(|| usage("flag"))?;
        // One the world has lost can still be taken away.
        if on && !self.world.flags.contains_key(flag) {
            return Err(format!("This world has no flag {flag}."));
        }
        let text = match (self.combat.set_flag(who, flag, on), on) {
            (true, true) => format!("{called} has {flag} now."),
            (true, false) => format!("{called} no longer has {flag}."),
            (false, true) => format!("{called} has {flag} already."),
            (false, false) => format!("{called} doesn't have {flag}."),
        };
        self.combat.send_quest_objects(who); // which of them are there for it goes by its flags
        self.answer(id, "reply", &text);
        Ok(())
    }

    fn level_command(&mut self, id: i64, args: &[&str]) -> Result<(), String> {
        let level = match args {
            [n] => n.parse::<i64>().ok().filter(|l| (1..=MAX_LEVEL).contains(l)),
            _ => None,
        }
        .ok_or_else(|| usage("level"))?;
        if self
            .combat
            .get(id)
            .and_then(|u| u.fighter.as_ref())
            .is_none_or(|f| f.class.is_none())
        {
            return Err("Pick a class first.".into());
        }
        let level = level.min(self.world.level_cap);
        self.combat.reset_xp(id);
        self.combat.level_to(id, level);
        self.answer(id, "reply", &format!("You're level {level} now, in this world."));
        Ok(())
    }

    fn weapon_command(&mut self, id: i64, args: &[&str]) -> Result<(), String> {
        let (main, off) = match args {
            [m] => (m.to_lowercase(), "none".to_string()),
            [m, o] => (m.to_lowercase(), o.to_lowercase()),
            _ => return Err(usage("weapon")),
        };
        if !TWO_HANDED.contains(&main.as_str()) && main != "none" && !ONE_HANDED.contains(&main.as_str()) {
            let mains: Vec<&str> = ["none"]
                .iter()
                .chain(ONE_HANDED)
                .chain(TWO_HANDED)
                .copied()
                .collect();
            return Err(format!("There's no {main}. Main hands: {}.", mains.join(", ")));
        }
        if off != "none" && !OFF_HANDS.contains(&off.as_str()) {
            let offs: Vec<&str> = ["none"].iter().chain(OFF_HANDS).copied().collect();
            return Err(format!("There's no {off}. Off hands: {}.", offs.join(", ")));
        }
        if off != "none" && TWO_HANDED.contains(&main.as_str()) {
            return Err(format!("A {main} takes both hands."));
        }
        self.combat.hold_weapons(id, &main, &off);
        self.answer(
            id,
            "reply",
            &format!("You're holding {main} and {off} until you leave."),
        );
        Ok(())
    }

    fn teleport_command(&mut self, id: i64, args: &[&str]) -> Result<(), String> {
        let Some((spawn, here)) = self.player(id).map(|p| (p.spawn.clone(), p.continent.clone())) else {
            return Ok(());
        };
        // Places of the world spread those arriving round them; a place by its numbers is exact.
        let (continent, x, z, within) = match args {
            [w] if w.eq_ignore_ascii_case("spawn") => {
                let (c, at) = spawn.ok_or(NO_SPAWN_TEXT)?;
                (c, at[0], at[1], SPAWN_SPREAD_FT)
            }
            [w] if w.eq_ignore_ascii_case("home") => {
                let (c, x, z, within, _) = self.home_or_spawn(id).ok_or(NO_SPAWN_TEXT)?;
                (c, x, z, within)
            }
            [x, z] | [x, z, _] => {
                let (Ok(x), Ok(z)) = (x.parse::<f64>(), z.parse::<f64>()) else {
                    return Err(usage("teleport"));
                };
                if !x.is_finite() || !z.is_finite() {
                    return Err(usage("teleport"));
                }
                let c = args.get(2).map_or(here, |c| c.to_string());
                (c, x, z, 0.0)
            }
            _ => return Err(usage("teleport")),
        };
        if !self.world.continents.iter().any(|c| c.key == continent) {
            return Err(format!("This world has no continent \"{continent}\"."));
        }
        let at = self.arriving(&continent, x, z, within);
        self.combat.teleport(id, &continent, at);
        let text = format!("Teleported to {:.0}, {:.0} on {continent}.", at[0], at[2]);
        self.answer(id, "reply", &text);
        Ok(())
    }

    fn give_command(&mut self, id: i64, args: &[&str]) -> Result<(), String> {
        if args.first() == Some(&"rolled") {
            return self.give_rolled(id, &args[1..]);
        }
        if args.first() == Some(&"suit") {
            return self.give_suit(id, &args[1..]);
        }
        let count = match args {
            [_] => 1,
            [_, n] => n
                .parse::<i64>()
                .ok()
                .filter(|n| *n >= 1)
                .ok_or_else(|| usage("give"))?,
            _ => return Err(usage("give")),
        };
        if args[0] == "gold" {
            if args.len() != 2 {
                return Err(usage("give"));
            }
            self.combat.add_gold(id, count);
            self.answer(id, "reply", &format!("You have {count} copper more."));
            return Ok(());
        }
        let Some(it) = self.world.items.items.get(args[0]).cloned() else {
            return Err(format!("The world has no item {}.", args[0]));
        };
        let e = wanderdelve_rules::items::Entry {
            item: it.id.clone(),
            ..Default::default()
        };
        self.combat.give(id, &e, count)?;
        self.answer(id, "reply", &format!("You have {count} {} more.", it.name));
        Ok(())
    }

    /// Gives gear rolled for a level and, if it says, a slot.
    fn give_rolled(&mut self, id: i64, args: &[&str]) -> Result<(), String> {
        let level = args
            .first()
            .and_then(|l| l.parse::<i64>().ok())
            .filter(|l| *l >= 1);
        let (Some(level), true) = (level, args.len() <= 2) else {
            return Err(usage("give"));
        };
        let wanted = wanderdelve_rules::items::Wanted {
            level,
            slot: args.get(1).map(|s| s.to_string()).unwrap_or_default(),
            primary: self.combat.first_primary(id),
            ..Default::default()
        };
        let world = self.world.clone();
        let combat = &mut self.combat;
        let Some(e) = world.items.roll(&wanted, &mut || combat.dice()) else {
            return Err(format!("The world has no gear for level {level} there."));
        };
        self.combat.give(id, &e, 1)?;
        let (it, _) = self.world.items.resolve(&e);
        let text = format!(
            "You have {}, {}, item level {}.",
            it.name, it.quality, it.item_level
        );
        self.answer(id, "reply", &text);
        Ok(())
    }

    /// Dresses a player in a rolled piece for each slot, at its level or the one given, and says
    /// what it wears after.
    fn give_suit(&mut self, id: i64, args: &[&str]) -> Result<(), String> {
        let level = match args {
            [] => self
                .combat
                .get(id)
                .and_then(|u| u.fighter.as_ref())
                .map_or(1, |f| f.level),
            [l] => l
                .parse::<i64>()
                .ok()
                .filter(|l| *l >= 1)
                .ok_or_else(|| usage("give"))?,
            _ => return Err(usage("give")),
        };
        let suit = self.combat.give_suit(id, level)?;
        if suit.worn.is_empty() {
            return Err(format!("The world has no gear for level {level}."));
        }
        let worn: Vec<String> = suit
            .worn
            .iter()
            .map(|(place, name, item_level)| format!("{}: {name} ({item_level})", slot_name(place)))
            .collect();
        let mut text = format!("You wear, by item level, for level {level}: {}.", worn.join(", "));
        if !suit.unfit.is_empty() {
            let unfit = suit.unfit.join(", ");
            text.push_str(&format!(" No room in your bags, so still worn: {unfit}."));
        }
        self.answer(id, "reply", &text);
        Ok(())
    }

    fn reputation_command(&mut self, id: i64, args: &[&str]) -> Result<(), String> {
        let [name @ .., amount] = args else {
            return Err(usage("reputation"));
        };
        let amount = amount
            .parse::<i64>()
            .ok()
            .filter(|_| !name.is_empty())
            .ok_or_else(|| usage("reputation"))?;
        let name = name.join(" ");
        let Some(f) = self.combat.faction_named(&name) else {
            return Err(format!("This world has no faction called {name}."));
        };
        if self.combat.change_standing(id, &f.id, amount, "") == 0 {
            return Err(format!(
                "Your standing with {} can't go any further that way.",
                f.name
            ));
        }
        Ok(())
    }
}

/// A worn place as a player reads it.
fn slot_name(place: &str) -> &str {
    match place {
        "head" => "Head",
        "neck" => "Neck",
        "shoulders" => "Shoulders",
        "back" => "Back",
        "chest" => "Chest",
        "wrists" => "Wrists",
        "hands" => "Hands",
        "waist" => "Waist",
        "legs" => "Legs",
        "feet" => "Feet",
        "finger1" | "finger2" => "Finger",
        "trinket1" | "trinket2" => "Trinket",
        "mainHand" => "Main Hand",
        "offHand" => "Off Hand",
        other => other,
    }
}
