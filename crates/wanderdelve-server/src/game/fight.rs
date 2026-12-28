//! The game's side of combat, as the Go server's layer has it: units shown with what they hold (combat.go's seen), what a player entering hears
//! of its fight (greetFight), the combat messages a client sends (units.go, fighter.go, game.go),
//! sitting (recovering.go) and how each player is shown the stealthed near it (stealth.go).

use std::collections::BTreeSet;
use std::sync::Arc;
use wanderdelve_combat::{Held, SHADE_HIDDEN, SHADE_SEEN, StatusKey, Use, time::secs};
use wanderdelve_protocol::messages::{
    AppearFromServer, BarsFromServer, BuildFromServer, Character as Shown, CooldownFromServer, GridSpot,
    GridSpotsFromServer, LogFromServer, RefusedFromServer, ServerMessage, ShownStatus, StealthFromServer,
    TargetedFromServer, UsingFromServer, VanishFromServer,
};
use wanderdelve_rules::combat::{Build, PLAYER_REACH, SITTING_ID, from_item, remakes};

use super::{Game, shown};

/// Why a build change that remakes a choice was refused.
pub const REST_TO_CHANGE: &str = "you can change a choice you've made only in a rest area";

impl Game {
    /// A character as someone coming across it should see it: its health and what it holds, how
    /// it's moving and how big it is, as combat has it.
    pub(super) fn seen(&self, mut c: Shown) -> Shown {
        let Some(v) = self.combat.get(c.id) else {
            return c;
        };
        let now = self.time();
        c.health = v.health;
        c.max_health = v.max_health;
        c.r#move = v.body.mv.clone();
        c.untargetable = v.untargetable;
        c.absorb = v.absorb_shown;
        c.target = v.targeted;
        if v.size_shown != 0.0 && v.size_shown != 1.0 {
            c.size = v.size_shown;
        }
        if v.reach > 0.0 && v.reach != PLAYER_REACH {
            c.reach = (v.reach * 100.0).round() / 100.0;
        }
        if let Some(look) = &v.look_shown {
            c.look = look.clone();
        }
        c.statuses = v.statuses.iter().map(|(k, h)| shown_status(k, h, now)).collect();
        c.using = self.combat.is_using(c.id);
        c
    }

    /// A character as a player sees it as it comes into view, or None if it can't see it.
    pub(super) fn shown_to(&mut self, o: i64, c: Shown) -> Option<Shown> {
        let mut c = self.seen(c);
        if self.combat.get(c.id).is_none() {
            return Some(c);
        }
        match self.shade_for(o, c.id) {
            SHADE_HIDDEN => None,
            shade => {
                c.stealth = shade.to_string();
                Some(c)
            }
        }
    }

    /// Sends a player a character coming into view, if it can see it.
    pub(super) fn show_to(&mut self, o: i64, c: Shown) {
        if let Some(seen) = self.shown_to(o, c) {
            self.send(o, &ServerMessage::Appear(AppearFromServer { character: seen }));
        }
    }

    /// How a player sees a unit now, which it remembers for next time.
    fn shade_for(&mut self, o: i64, id: i64) -> &'static str {
        let seeing = self
            .player(o)
            .is_some_and(|p| p.shades.get(&id).copied() == Some(SHADE_SEEN));
        let shade = self.combat.shade(o, id, seeing, self.time());
        if let Some(mut p) = self.player_mut(o) {
            if shade.is_empty() {
                p.shades.remove(&id);
            } else {
                p.shades.insert(id, shade);
            }
        }
        shade
    }

    /// Tells a player about the mobs and ghosts' bodies it has come near and left, from where it
    /// was.
    pub(super) fn show_mobs(&mut self, id: i64, continent: &str, at: [f64; 3]) {
        let Some((now_on, now_at)) = self.player(id).map(|p| (p.continent.clone(), p.at)) else {
            return;
        };
        let mut before: BTreeSet<i64> = self.mobs_near(continent, at).into_iter().collect();
        for m in self.mobs_near(&now_on, now_at) {
            if !before.remove(&m)
                && let Some(c) = self.mob_shown(m)
            {
                self.show_to(id, c);
            }
        }
        for m in before {
            self.send(id, &ServerMessage::Vanish(VanishFromServer { id: m }));
        }
        let mut before: BTreeSet<i64> = self
            .combat
            .state
            .bodies_near(continent, at)
            .iter()
            .map(|c| c.id)
            .collect();
        for c in self.combat.state.bodies_near(&now_on, now_at) {
            if !before.remove(&c.id) {
                self.send(id, &ServerMessage::Appear(AppearFromServer { character: c }));
            }
        }
        for b in before {
            self.send(id, &ServerMessage::Vanish(VanishFromServer { id: b }));
        }
    }

    /// Tells each player how the stealthed near it show now: those it's stopped seeing vanish,
    /// those it's come to see appear, and the rest change how they show.
    pub(super) fn reshade(&mut self) {
        let mut players: Vec<i64> = self.combat.state.by_id.keys().copied().collect();
        players.sort_unstable();
        for o in players {
            let Some((continent, at)) = self.player(o).map(|p| (p.continent.clone(), p.at)) else {
                continue;
            };
            let mut near: BTreeSet<i64> = self.mobs_near(&continent, at).into_iter().collect();
            near.insert(o);
            near.extend(self.near(o));
            if let Some(mut p) = self.player_mut(o) {
                p.shades.retain(|id, _| near.contains(id));
            }
            for id in near {
                let was = self
                    .player(o)
                    .and_then(|p| p.shades.get(&id).copied())
                    .unwrap_or("");
                let stealthed = self.combat.get(id).is_some_and(|u| {
                    u.statuses
                        .values()
                        .any(|h| wanderdelve_combat::effect_of(&h.def, "stealth").is_some())
                });
                if !stealthed && was.is_empty() {
                    continue;
                }
                let now = self.shade_for(o, id);
                if now == was {
                    continue;
                }
                if now == SHADE_HIDDEN {
                    self.send(o, &ServerMessage::Vanish(VanishFromServer { id }));
                } else if was == SHADE_HIDDEN {
                    let c = self.mob_shown(id).or_else(|| self.player(id).map(|p| shown(&p)));
                    if let Some(c) = c {
                        let mut c = self.seen(c);
                        c.stealth = now.to_string();
                        self.send(o, &ServerMessage::Appear(AppearFromServer { character: c }));
                    }
                } else {
                    let stealth = if now.is_empty() { "none" } else { now };
                    self.send(
                        o,
                        &ServerMessage::Stealth(StealthFromServer {
                            id,
                            shown: stealth.to_string(),
                        }),
                    );
                }
            }
        }
    }

    /// Tells each player who's started or stopped using something, and those near who see them,
    /// so they're shown at it for as long as it lasts.
    pub(super) fn show_using(&mut self) {
        let mut players: Vec<i64> = self.combat.state.by_id.keys().copied().collect();
        players.sort_unstable();
        for id in players {
            let now = self.combat.is_using(id);
            let Some(mut p) = self.player_mut(id) else {
                continue;
            };
            if p.using == now {
                continue;
            }
            p.using = now;
            drop(p);
            let m = ServerMessage::Using(UsingFromServer { id, using: now });
            self.send(id, &m);
            for o in self.near(id) {
                let hidden = self
                    .player(o)
                    .is_some_and(|p| p.shades.get(&id).copied() == Some(SHADE_HIDDEN));
                if !hidden {
                    self.send(o, &m);
                }
            }
        }
    }

    /// Shows the effect areas on a player's continent as it comes onto it.
    pub(super) fn greet_effect_areas(&mut self, id: i64) {
        let Some(continent) = self.player(id).map(|p| p.continent.clone()) else {
            return;
        };
        for m in self.combat.effect_areas_on(&continent, self.time()) {
            self.send(id, &ServerMessage::EffectArea(m));
        }
    }

    /// Tells a player its grid spots, if it's picked any, and, with a class, what it's kept: its cooldowns, its build,
    /// its experience and its bars.
    pub(super) fn greet_fight(&mut self, id: i64) {
        let now = self.time();
        if let Some(m) = self
            .player(id)
            .filter(|p| !p.grid_spots.is_empty())
            .map(|p| grid_spots_message(&p.grid_spots))
        {
            self.send(id, &m);
        }
        let Some(f) = self.combat.get(id).and_then(|u| u.fighter.as_ref()) else {
            return;
        };
        let Some(class) = f.class.clone() else {
            return;
        };
        let mut said = Vec::new();
        for a in &class.abilities {
            let key = if a.cooldown_group.is_empty() {
                a.id.clone()
            } else {
                format!("group:{}", a.cooldown_group)
            };
            let Some(spent) = f.cooldowns.get(&key) else {
                continue;
            };
            let live: Vec<_> = spent.iter().filter(|t| t.after(now)).collect();
            let charges = a.charges.max(1) as usize;
            if live.len() >= charges {
                let left = secs(live[live.len() - charges].sub(now));
                if left > 0.0 {
                    said.push(ServerMessage::Cooldown(CooldownFromServer {
                        ability: a.id.clone(),
                        seconds: left,
                    }));
                }
            }
        }
        said.push(ServerMessage::Build(BuildFromServer {
            specialization: f.build.specialization.clone(),
            talents: f.build.talents.clone(),
        }));
        if let Some(p) = self.player(id) {
            if let Some(bars) = &p.bars {
                said.push(ServerMessage::Bars(BarsFromServer {
                    bars: bars.clone(),
                    phone: false,
                }));
            }
            if let Some(bars) = &p.phone_bars {
                said.push(ServerMessage::Bars(BarsFromServer {
                    bars: bars.clone(),
                    phone: true,
                }));
            }
        }
        let bars = said.split_off(
            said.len().min(
                1 + said
                    .iter()
                    .position(|m| matches!(m, ServerMessage::Build(_)))
                    .unwrap_or(0),
            ),
        );
        for m in said {
            self.send(id, &m);
        }
        self.combat.send_xp(id, 0, 0);
        for m in bars {
            self.send(id, &m);
        }
    }

    /// Asks combat to use the ability a player asks for. An item's ability, from an action bar,
    /// uses one of that item from the bags, which the native server hasn't got yet.
    pub(super) fn use_for(&mut self, id: i64, ability: &str, target: i64, spot: Option<[f64; 3]>) {
        if self.combat.fallen(id) {
            let why = self.combat.dead_message(id);
            self.answer(id, "error", why);
            return;
        }
        if from_item(ability) {
            self.combat.use_carried(id, ability, target);
            return;
        }
        let aimed = self
            .combat
            .get(id)
            .and_then(|u| u.class())
            .and_then(|c| c.ability(ability))
            .is_some_and(|a| a.target != "self" && a.target != "none");
        if aimed && self.combat.state.hides_from(id, target) {
            self.send(
                id,
                &ServerMessage::Refused(RefusedFromServer {
                    ability: ability.to_string(),
                    why: wanderdelve_combat::CANT_SEE.into(),
                }),
            );
            return;
        }
        self.combat.use_ability(
            id,
            &Use {
                ability: ability.to_string(),
                target,
                spot,
            },
        );
    }

    /// Asks combat to start or stop a player's auto-attack.
    pub(super) fn attack_for(&mut self, id: i64, target: i64) {
        if self.combat.fallen(id) {
            if target != 0 {
                let why = self.combat.dead_message(id);
                self.answer(id, "error", why);
            }
            return;
        }
        if target != 0 && self.combat.state.hides_from(id, target) {
            self.send(
                id,
                &ServerMessage::Log(LogFromServer {
                    kind: "error".into(),
                    text: "You can't see that.".into(),
                }),
            );
            return;
        }
        self.combat.attack(id, target);
    }

    /// Keeps who a player has targeted and tells those near who can see it, for their
    /// target-of-target frames. It's only shown, so it isn't checked.
    pub(super) fn target_for(&mut self, id: i64, target: i64) {
        let Some(u) = self.combat.get_mut(id) else {
            return;
        };
        if u.targeted == target {
            return;
        }
        u.targeted = target;
        let m = ServerMessage::Targeted(TargetedFromServer { id, target });
        for o in self.near(id) {
            if !self.combat.state.hides_from(o, id) {
                self.send(o, &m);
            }
        }
    }

    /// Changes a character's specialization and talents, out of combat, and keeps them. Changing
    /// a choice already made needs a rest area, which the native server hasn't got yet; making a
    /// new one doesn't.
    pub(super) fn choose_build(&mut self, id: i64, b: Build) {
        let now = self.time();
        let Some(f) = self.combat.get(id).and_then(|u| u.fighter.as_ref()) else {
            return;
        };
        let Some(class) = f.class.clone() else {
            return;
        };
        let refuse = |why: &str| {
            ServerMessage::Refused(RefusedFromServer {
                ability: String::new(),
                why: why.into(),
            })
        };
        if self.combat.in_combat(id, now) {
            self.send(id, &refuse("you can't change that in combat"));
            return;
        }
        let resting = wanderdelve_combat::CombatState::resting(&self.combat.state, id);
        if remakes(&f.build, &class.allowed(&b, f.level)) && !resting {
            self.send(id, &refuse(REST_TO_CHANGE));
            return;
        }
        self.combat.apply_build(id, &b, now);
        let Some(f) = self.combat.get(id).and_then(|u| u.fighter.as_ref()) else {
            return;
        };
        if let Some(saver) = self.saver() {
            saver.save_build(id, f.build.specialization.clone(), f.build.talents.clone());
        }
    }

    /// Sits a player down or stands it up as it says, and as what it holds poses it: sitting puts
    /// on Sitting, out of combat, and standing takes off what sitting gave it that moving ends.
    pub(super) fn sit(&mut self, id: i64) {
        let now = self.time();
        let Some(wants) = self.player(id).map(|p| p.mv.sit) else {
            return;
        };
        let in_combat = self.combat.in_combat(id, now);
        let Some(u) = self.combat.get_mut(id) else {
            return;
        };
        let was = u.sat;
        u.sat = wants;
        let key = StatusKey::new(SITTING_ID, id);
        if u.sat && !u.statuses.contains_key(&key) && !in_combat {
            let class = u.class().cloned();
            if let Some(class) = class
                && let Some(s) = class.status(SITTING_ID)
            {
                let held = Held::new(Arc::new(s.clone()), &class.id, Some(class.clone()), now);
                self.combat.add_status(id, key, held, now);
            }
        } else if !u.sat && was {
            let standing: Vec<StatusKey> = u
                .statuses
                .iter()
                .filter(|(_, h)| h.def.pose == "sit" && h.def.breaks_on.iter().any(|b| b == "move"))
                .map(|(k, _)| k.clone())
                .collect();
            for k in standing {
                self.combat.take_off(id, &k);
            }
        }
        let Some(u) = self.combat.get_mut(id) else {
            return;
        };
        u.posed = u.statuses.values().any(|h| h.def.pose == "sit");
        let sit = u.sat || u.posed;
        u.body.mv.sit = sit;
        if let Some(mut p) = self.player_mut(id) {
            p.mv.sit = sit;
        }
    }
}

/// A status as a unit's frame shows it.
fn shown_status(key: &StatusKey, held: &Held, now: wanderdelve_combat::Time) -> ShownStatus {
    ShownStatus {
        status: key.id.clone(),
        from: key.from,
        class: held.class.clone(),
        stacks: held.stacks,
        lasts: if held.until.is_zero() {
            0.0
        } else {
            secs(held.until.sub(now))
        },
    }
}

/// How many action bars a character keeps, four along the bottom and two down the right, and a
/// phone's; how many buttons a bar holds, and how long a button's id can be.
pub const MAX_BARS: usize = 6;
pub const MAX_PHONE_BARS: usize = 10;
pub const MAX_BAR_SLOTS: usize = 12;
pub const MAX_SLOT_LEN: usize = 64;

impl Game {
    /// Keeps a character's action bars (bars), if they're the right size. They only say where its
    /// buttons go, so they don't need to be abilities it knows. A phone keeps its own.
    pub(super) fn set_bars(&mut self, id: i64, bars: Vec<Vec<String>>, phone: bool) {
        let most = if phone { MAX_PHONE_BARS } else { MAX_BARS };
        if bars.len() > most
            || bars
                .iter()
                .any(|b| b.len() > MAX_BAR_SLOTS || b.iter().any(|s| s.len() > MAX_SLOT_LEN))
        {
            return;
        }
        let Some(mut p) = self.player_mut(id) else { return };
        if phone {
            p.phone_bars = Some(bars);
        } else {
            p.bars = Some(bars);
        }
        let (b, ph) = (p.bars.clone(), p.phone_bars.clone());
        drop(p);
        if let Some(saver) = self.saver() {
            saver.save_bars(id, b, ph);
        }
    }

    /// Keeps the statuses a player picked for its grid spots, a spot named twice taking the
    /// last, and tells it what it kept. Spots it doesn't know, and statuses or colours that
    /// can't be, are left out.
    pub(super) fn set_grid_spots(&mut self, id: i64, spots: Vec<GridSpot>) {
        let mut kept: Vec<wanderdelve_protocol::rails::GridSpot> = Vec::new();
        for s in spots.into_iter().take(GRID_SPOTS.len()) {
            let color_ok = s.color.is_empty()
                || (s.color.len() == 7
                    && s.color.starts_with('#')
                    && s.color[1..].chars().all(|c| c.is_ascii_hexdigit()));
            if !GRID_SPOTS.contains(&s.spot.as_str())
                || s.status.is_empty()
                || s.status.len() > MAX_SLOT_LEN
                || !color_ok
            {
                continue;
            }
            kept.retain(|k| k.spot != s.spot);
            kept.push(wanderdelve_protocol::rails::GridSpot {
                spot: s.spot,
                status: s.status,
                color: s.color,
                show: if s.show == "number" { "number" } else { "dot" }.into(),
            });
        }
        kept.sort_by(|a, b| a.spot.cmp(&b.spot));
        let Some(mut p) = self.player_mut(id) else { return };
        p.grid_spots = kept.clone();
        drop(p);
        self.send(id, &grid_spots_message(&kept));
        if let Some(saver) = self.saver() {
            saver.save_grid_spots(id, kept);
        }
    }
}

/// The spots round a party grid cell. The top left shows what you can cure, so it isn't one.
const GRID_SPOTS: [&str; 7] = [
    "top",
    "topRight",
    "right",
    "bottomRight",
    "bottom",
    "bottomLeft",
    "left",
];

/// The gridSpots message telling a player its spots.
fn grid_spots_message(spots: &[wanderdelve_protocol::rails::GridSpot]) -> ServerMessage {
    ServerMessage::GridSpots(GridSpotsFromServer {
        spots: spots
            .iter()
            .map(|s| GridSpot {
                spot: s.spot.clone(),
                status: s.status.clone(),
                color: s.color.clone(),
                show: s.show.clone(),
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Conn, at, character, client, clocked_on, enter, world_with};
    use super::super::*;
    use super::*;
    use serde_json::Value;
    use wanderdelve_protocol::rails::Character;

    /// A game with a training dummy 20 ft north of the spawn, on a clock the test moves on, and
    /// Ada, a level 3 Frost, at the spawn facing it, a tick gone by.
    fn fighting() -> (Game, Arc<std::sync::Mutex<f64>>, u64, Conn) {
        let (mut game, clock) = clocked_on(world_with(r#"[{"continent": "main", "at": [100, 220]}]"#));
        // Every roll comes out in the middle, so each attack lands, neither missed nor avoided,
        // and none crits.
        game.combat.set_roll(Box::new(|| 0.5));
        let (session, conn) = enter(&mut game, frost(1, "Ada"));
        game.tick();
        (game, clock, session.unwrap(), conn)
    }

    fn frost(id: i64, name: &str) -> Character {
        Character {
            class: Some("frst0001".into()),
            ..character(id, name)
        }
    }

    /// Moves the clock on and the game with it, a tick at a time.
    fn pass(game: &mut Game, clock: &std::sync::Mutex<f64>, mut s: f64) {
        while s > 0.0 {
            *clock.lock().unwrap() += TICK.as_secs_f64();
            game.tick();
            s -= TICK.as_secs_f64();
        }
    }

    fn say(game: &mut Game, id: i64, session: u64, json: &str) {
        game.handle(Event::Message {
            id,
            session,
            message: client(json),
        });
    }

    fn of_type<'a>(heard: &'a [Value], t: &str) -> Vec<&'a Value> {
        heard.iter().filter(|m| m["type"] == t).collect()
    }

    /// A move report at the clock's time.
    fn report(clock: &std::sync::Mutex<f64>, at: [f64; 3], mv: &str) -> String {
        let t = *clock.lock().unwrap() * 1000.0;
        let [x, y, z] = at;
        if mv.is_empty() {
            return format!(r#"{{"type":"heartbeat","t":{t},"at":[{x},{y},{z}],"yaw":0}}"#);
        }
        format!(r#"{{"type":"move","t":{t},"at":[{x},{y},{z}],"yaw":0,"move":{mv}}}"#)
    }

    #[test]
    fn a_character_enters_with_its_class_and_sees_the_dummy() {
        let (game, _, _, mut ada) = fighting();
        let heard = ada.heard();
        let you = &heard[0]["you"];
        assert_eq!(heard[0]["type"], "welcome");
        assert_eq!(
            (you["class"].as_str(), you["level"].as_i64()),
            (Some("frst0001"), Some(3))
        );
        assert_eq!(
            you["origin"], "stock-gameplay:human",
            "so it knows which origin's abilities it has"
        );
        assert!(you["health"].as_f64().unwrap() > 0.0);
        assert_eq!(you["health"], you["maxHealth"]);
        let dummy = &heard[1]["characters"][0];
        assert_eq!(dummy["id"], -1);
        assert_eq!(dummy["name"], "Training Dummy");
        assert_eq!(dummy["dummy"], true);
        assert_eq!(dummy["health"], wanderdelve_combat::DUMMY_HEALTH);
        assert_eq!(of_type(&heard, "build").len(), 1);
        assert_eq!(
            of_type(&heard, "xp")[0]["next"],
            wanderdelve_rules::combat::to_next_level(3)
        );
        assert_eq!(
            of_type(&heard, "resources").len(),
            1,
            "the first tick says where it stands"
        );
        let u = game.combat.get(1).unwrap();
        assert_eq!(u.fighter.as_ref().unwrap().level, 3);
        assert!(
            u.class().unwrap().ability("ohsprint").is_some(),
            "its origin's abilities come with its class's"
        );
    }

    #[test]
    fn numbered_item_moves_are_answered_and_refusals_said() {
        let (mut game, _, session, mut ada) = fighting();
        let heard = ada.heard();
        let worn = of_type(&heard, "inventory")[0]["items"].clone();
        assert!(
            worn.as_array().unwrap().iter().any(|it| it["at"] == "chest"),
            "starting gear: {worn}"
        );
        say(
            &mut game,
            1,
            session,
            r#"{"type": "moveItem", "ask": 3, "from": "chest", "to": "bag:0"}"#,
        );
        let types: Vec<Value> = ada.heard().iter().map(|m| m["type"].clone()).collect();
        assert_eq!(types.first(), Some(&Value::from("asking")));
        assert!(types.contains(&Value::from("inventory")), "{types:?}");
        let heard = ada.heard();
        assert!(heard.is_empty(), "{heard:?}");
        say(
            &mut game,
            1,
            session,
            r#"{"type": "moveItem", "ask": 4, "from": "bag:9", "to": "head"}"#,
        );
        let heard = ada.heard();
        let answered = of_type(&heard, "answered");
        assert_eq!(
            (&answered[0]["ask"], &answered[0]["refused"]),
            (&Value::from(4), &Value::from(true))
        );
        say(&mut game, 1, session, r#"{"type": "sortBags"}"#);
        say(
            &mut game,
            1,
            session,
            r#"{"type": "destroyItem", "slot": "bag:0"}"#,
        );
        let heard = ada.heard();
        let last = of_type(&heard, "inventory").last().unwrap()["items"].clone();
        assert!(
            !last
                .as_array()
                .unwrap()
                .iter()
                .any(|it| it["at"] == "chest" || it["at"] == "bag:0")
        );
    }

    #[test]
    fn an_ability_used_on_the_dummy_hits_it() {
        let (mut game, clock, session, mut ada) = fighting();
        ada.heard();
        say(
            &mut game,
            1,
            session,
            r#"{"type": "use", "ability": "zap", "target": -1}"#,
        );
        pass(&mut game, &clock, 0.6);
        let heard = ada.heard();
        let used = of_type(&heard, "used");
        assert!(used.len() == 1 && used[0]["ability"] == "zap", "{heard:?}");
        let hits = of_type(&heard, "hit");
        assert!(hits.len() == 1, "{heard:?}");
        assert_eq!(
            (hits[0]["from"].as_i64(), hits[0]["on"].as_i64()),
            (Some(1), Some(-1))
        );
        assert!(hits[0]["amount"].as_f64().unwrap() > 0.0);
        assert_eq!(
            hits[0]["health"],
            wanderdelve_combat::DUMMY_HEALTH,
            "a dummy's always at full"
        );
        assert!(game.combat.get(-1).unwrap().mob.as_ref().unwrap().damage > 0.0);
        assert!(!of_type(&heard, "resources").is_empty(), "the mana it spent");
    }

    #[test]
    fn an_ability_out_of_reach_is_refused() {
        let (mut game, _, session, mut ada) = fighting();
        ada.heard();
        say(
            &mut game,
            1,
            session,
            r#"{"type": "use", "ability": "jab", "target": -1}"#,
        );
        let heard = ada.heard();
        assert_eq!(heard.len(), 1, "{heard:?}");
        assert_eq!(heard[0]["type"], "refused");
        assert_eq!(heard[0]["ability"], "jab");
        assert_eq!(heard[0]["why"], "out of range");
        say(
            &mut game,
            1,
            session,
            r#"{"type": "use", "ability": "item:stock-gameplay:oat-cake"}"#,
        );
        assert_eq!(ada.heard()[0]["why"], "you have none");
    }

    #[test]
    fn a_cast_lands_its_status_which_those_near_see() {
        let (mut game, clock, session, mut ada) = fighting();
        let (_, mut bob) = enter(&mut game, frost(2, "Bob"));
        ada.heard();
        bob.heard();
        say(
            &mut game,
            1,
            session,
            r#"{"type": "use", "ability": "bolt", "target": -1}"#,
        );
        pass(&mut game, &clock, 3.2);
        let heard = ada.heard();
        let cooldown = of_type(&heard, "cooldown");
        assert!(
            cooldown
                .iter()
                .any(|m| m["ability"] == "bolt" && m["seconds"] == 8.0),
            "{heard:?}"
        );
        let on: Vec<_> = of_type(&heard, "statusOn")
            .into_iter()
            .filter(|m| m["id"] == -1)
            .collect();
        assert!(
            on.len() == 1 && on[0]["status"] == "chill001" && on[0]["from"] == 1,
            "{heard:?}"
        );
        assert!(
            of_type(&bob.heard(), "statusOn")
                .iter()
                .any(|m| m["status"] == "chill001"),
            "those near see it"
        );
        // One coming near sees what the dummy holds.
        let (_, mut cy) = enter(&mut game, frost(3, "Cy"));
        let heard = cy.heard();
        let dummy = &heard[1]["characters"][0];
        assert_eq!(dummy["statuses"][0]["status"], "chill001", "{heard:?}");
        // And it wears off.
        pass(&mut game, &clock, 3.0);
        let heard = ada.heard();
        assert_eq!(of_type(&heard, "statusGone").len(), 1, "{heard:?}");
    }

    #[test]
    fn auto_attacks_targets_and_stops() {
        let (mut game, clock, session, mut ada) = fighting();
        let (_, mut bob) = enter(&mut game, frost(2, "Bob"));
        ada.heard();
        bob.heard();
        say(&mut game, 1, session, r#"{"type": "attack", "target": -1}"#);
        assert_eq!(
            ada.heard()[0],
            serde_json::json!({"type": "attacking", "target": -1})
        );
        say(&mut game, 1, session, r#"{"type": "attack", "target": 0}"#);
        assert_eq!(ada.heard()[0]["type"], "attacking");
        say(&mut game, 1, session, r#"{"type": "target", "target": -1}"#);
        assert_eq!(
            bob.heard(),
            vec![serde_json::json!({"type": "targeted", "id": 1, "target": -1})]
        );
        say(
            &mut game,
            1,
            session,
            r#"{"type": "use", "ability": "bolt", "target": -1}"#,
        );
        pass(&mut game, &clock, 0.5);
        say(&mut game, 1, session, r#"{"type": "stop"}"#);
        let heard = ada.heard();
        assert!(!of_type(&heard, "stopped").is_empty(), "{heard:?}");
        assert!(
            game.combat
                .get(1)
                .unwrap()
                .fighter
                .as_ref()
                .unwrap()
                .cast
                .is_none()
        );
    }

    #[test]
    fn sitting_puts_on_sitting_which_moving_takes_off() {
        let (mut game, clock, session, mut ada) = fighting();
        let (_, mut bob) = enter(&mut game, frost(2, "Bob"));
        ada.heard();
        bob.heard();
        *clock.lock().unwrap() += 0.1;
        let sit = report(&clock, [100.0, 0.0, 200.0], r#"{"gait":"run","sit":true}"#);
        say(&mut game, 1, session, &sit);
        let heard = bob.heard();
        assert!(
            of_type(&heard, "statusOn")
                .iter()
                .any(|m| m["status"] == SITTING_ID),
            "{heard:?}"
        );
        assert_eq!(of_type(&heard, "moved")[0]["move"]["sit"], true);
        *clock.lock().unwrap() += 0.1;
        let go = report(&clock, [100.0, 0.0, 200.0], r#"{"forward":1,"gait":"run"}"#);
        say(&mut game, 1, session, &go);
        let heard = bob.heard();
        assert!(
            of_type(&heard, "statusGone")
                .iter()
                .any(|m| m["status"] == SITTING_ID),
            "{heard:?}"
        );
    }

    #[test]
    fn a_build_out_of_combat_is_kept_and_remaking_a_choice_needs_a_rest_area() {
        let (mut game, _, session, mut ada) = fighting();
        ada.heard();
        say(&mut game, 1, session, r#"{"type": "build", "talents": {}}"#);
        assert_eq!(of_type(&ada.heard(), "build").len(), 1);
        let f = game.combat.get_mut(1).unwrap().fighter.as_mut().unwrap();
        f.build.specialization = "frost".into();
        say(
            &mut game,
            1,
            session,
            r#"{"type": "build", "specialization": "fire"}"#,
        );
        assert_eq!(ada.heard()[0]["why"], REST_TO_CHANGE);
    }

    #[test]
    fn beside_an_innkeeper_a_character_rests_and_can_remake_a_choice() {
        let mut world = world_with("[]");
        Arc::get_mut(&mut world)
            .unwrap()
            .placed
            .push(wanderdelve_world::creatures::Placed {
                id: "inn".into(),
                innkeeper: true,
                continent: "main".into(),
                at: wanderdelve_world::creatures::Spot([100.0, 0.0, 205.0]),
                ..Default::default()
            });
        let (mut game, _) = clocked_on(world);
        let (session, mut ada) = enter(&mut game, frost(1, "Ada"));
        let session = session.unwrap();
        game.tick();
        let key = wanderdelve_combat::StatusKey::new(wanderdelve_rules::combat::RESTING_ID, 1);
        assert!(game.combat.get(1).unwrap().statuses.contains_key(&key));
        let f = game.combat.get_mut(1).unwrap().fighter.as_mut().unwrap();
        f.build.specialization = "frost".into();
        ada.heard();
        say(
            &mut game,
            1,
            session,
            r#"{"type": "build", "specialization": "fire"}"#,
        );
        assert!(
            of_type(&ada.heard(), "refused").is_empty(),
            "a rest area lets it change"
        );
    }

    #[test]
    fn a_dash_carries_the_character_and_its_reports_carry_on_from_there() {
        let (mut game, clock, session, mut ada) = fighting();
        let (_, mut bob) = enter(&mut game, frost(2, "Bob"));
        let from = game.player(1).unwrap().at;
        ada.heard();
        bob.heard();
        say(&mut game, 1, session, r#"{"type": "use", "ability": "dash"}"#);
        let heard = ada.heard();
        if of_type(&heard, "forced").is_empty() {
            pass(&mut game, &clock, 0.05);
        }
        let end = game.player(1).unwrap().at;
        let moved = ((end[0] - from[0]).powi(2) + (end[2] - from[2]).powi(2)).sqrt();
        assert!((moved - 10.0).abs() < 0.01, "moved {moved} ft");
        assert_eq!(game.combat.get(1).unwrap().body.at, end);
        let forced = of_type(&bob.heard(), "forced").len();
        assert_eq!(forced, 1, "those near see it go");
        let heard = [heard, ada.heard()].concat();
        assert_eq!(of_type(&heard, "forced").len(), 1, "{heard:?}");
        // A report sent before it heard is let go; then it carries on from where it landed.
        *clock.lock().unwrap() += 0.1;
        say(&mut game, 1, session, &report(&clock, from, r#"{"gait":"run"}"#));
        pass(&mut game, &clock, 0.6);
        say(&mut game, 1, session, &report(&clock, end, ""));
        *clock.lock().unwrap() += 0.5;
        let on = [end[0] + 3.0, end[1], end[2]];
        say(
            &mut game,
            1,
            session,
            &report(&clock, on, r#"{"forward":1,"gait":"run"}"#),
        );
        let heard = ada.heard();
        assert!(of_type(&heard, "correct").is_empty(), "{heard:?}");
        assert_eq!(game.player(1).unwrap().at, on);
    }

    #[test]
    fn a_slowed_players_moves_carry_its_pace_to_those_near() {
        let (mut game, clock, session, mut ada) = fighting();
        let (_, mut bob) = enter(&mut game, frost(2, "Bob"));
        ada.heard();
        bob.heard();
        let paces = |heard: &[Value]| -> Vec<Value> {
            of_type(heard, "moved")
                .iter()
                .filter(|m| m["id"] == 1)
                .map(|m| m["move"]["pace"].clone())
                .collect()
        };
        say(&mut game, 1, session, r#"{"type": "use", "ability": "heavy"}"#);
        pass(&mut game, &clock, 0.1);
        assert_eq!(
            paces(&bob.heard()),
            [serde_json::json!(0.5)],
            "told as it's slowed"
        );
        let at = game.player(1).unwrap().at;
        let run = report(&clock, at, r#"{"forward":1,"gait":"run"}"#);
        say(&mut game, 1, session, &run);
        assert_eq!(
            paces(&bob.heard()),
            [serde_json::json!(0.5)],
            "and as it moves, slowed"
        );
        pass(&mut game, &clock, 3.0);
        assert_eq!(paces(&bob.heard()), [Value::Null], "the usual pace is left out");
    }

    #[test]
    fn a_slow_reaches_the_client_and_the_movement_checks() {
        let (mut game, clock, session, mut ada) = fighting();
        ada.heard();
        say(&mut game, 1, session, r#"{"type": "use", "ability": "heavy"}"#);
        pass(&mut game, &clock, 0.1);
        let heard = ada.heard();
        let speed = of_type(&heard, "speed");
        assert!(speed.len() == 1 && speed[0]["movementSpeed"] == 50.0, "{heard:?}");
        assert!(game.player(1).unwrap().motion.slowed());
        pass(&mut game, &clock, 3.0);
        let heard = ada.heard();
        let speed = of_type(&heard, "speed");
        assert!(
            speed.len() == 1 && speed[0]["movementSpeed"] == 100.0,
            "{heard:?}"
        );
        assert!(game.player(1).unwrap().motion.settled());
    }

    #[test]
    fn the_dummy_comes_and_goes_as_a_character_does() {
        let (mut game, clock) = clocked_on(world_with(r#"[{"continent": "main", "at": [100, 220]}]"#));
        let c = Character {
            position: at("main", 1530.0, 220.0),
            ..frost(1, "Ada")
        };
        let (session, mut ada) = enter(&mut game, c);
        let session = session.unwrap();
        assert_eq!(ada.heard()[1]["characters"], serde_json::json!([]));
        *clock.lock().unwrap() += 0.1;
        let go = report(&clock, [1530.0, 10.0, 220.0], r#"{"forward":-1,"gait":"run"}"#);
        say(&mut game, 1, session, &go);
        let mut x = 1530.0;
        while x > 1000.0 {
            *clock.lock().unwrap() += 1.0;
            x -= 13.0;
            say(&mut game, 1, session, &report(&clock, [x, 10.0, 220.0], ""));
        }
        let heard = ada.heard();
        let appear = of_type(&heard, "appear");
        assert!(
            appear.len() == 1 && appear[0]["character"]["id"] == -1,
            "{heard:?}"
        );
    }
}
