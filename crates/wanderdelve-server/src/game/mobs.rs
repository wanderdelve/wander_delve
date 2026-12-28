//! The world's mobs in the game, as the Go server's dummies.go and mobs.go have them: training
//! dummies and the mobs placed by hand put up as the first player enters, shown to players with
//! what their creatures look like, and the paths round players searched ahead on a thread of
//! their own (pathahead.go), so a mob's search in the tick finds its chunks built.

use std::collections::BTreeMap;
use std::sync::Arc;
use wanderdelve_nav::{PATH_AHEAD_EVERY, PATH_AHEAD_FT, PathAhead, PathAround};
use wanderdelve_protocol::messages::Character as Shown;

use super::{Game, nearby};

impl Game {
    /// Puts up the world's training dummies, standing on the ground, then the mobs placed by
    /// hand, as the first player enters. Mobs' ids are negative, as characters' are positive,
    /// and a summon's is below them all (Layer.placeMobs).
    pub(super) fn place_mobs(&mut self) {
        if self.placed {
            return;
        }
        self.placed = true;
        let world = self.world.clone();
        let mut n = 0i64;
        for d in &world.dummies {
            n += 1;
            let at = self.on_ground(&d.continent, d.at[0], d.at[1]);
            self.combat.add_dummy(-n, &d.continent, at);
        }
        for p in &world.placed {
            let Some(c) = world.creature_of(p) else {
                continue;
            };
            n += 1;
            // Zones aren't read yet, so a mob is built for its own group.
            self.combat.add_placed(-n, p, c.clone(), None);
        }
        self.combat.state.last_mob_id = -n;
    }

    /// The place at (x, z) on a continent, on the ground there if the game knows it.
    pub(super) fn on_ground(&self, continent: &str, x: f64, z: f64) -> [f64; 3] {
        let mut at = [x, 0.0, z];
        if let Some(g) = self.grounds().get(continent)
            && let Ok(s) = g.at(x, z)
        {
            at[1] = s.ground;
        }
        at
    }

    /// The mobs near a place on a continent, in the order they came.
    pub(super) fn mobs_near(&self, continent: &str, at: [f64; 3]) -> Vec<i64> {
        self.combat
            .mob_ids()
            .into_iter()
            .filter(|&m| {
                self.combat
                    .get(m)
                    .is_some_and(|u| u.body.continent == continent && nearby(u.body.at, at))
            })
            .collect()
    }

    /// A mob as those near see it, before what it holds: a dummy as a goblin, anything else with
    /// its creature's or its own name, title and look (Layer.placed's state).
    pub(super) fn mob_shown(&self, id: i64) -> Option<Shown> {
        let u = self.combat.get(id)?;
        let m = u.mob.as_ref()?;
        let mut c = Shown {
            id,
            name: u.body.name.clone(),
            continent: u.body.continent.clone(),
            at: u.body.at,
            yaw: u.body.yaw,
            r#move: u.body.mv.clone(),
            level: u.body.level,
            dead: u.body.dead,
            creature_type: u.body.creature_type.clone(),
            yielded: m.yielded,
            ..Shown::default()
        };
        if m.training {
            c.name = "Training Dummy".into();
            c.look = serde_json::json!({"body": "goblin"});
            c.dummy = true;
            c.reaction = "hostile".into();
            c.level = 0;
            return Some(c);
        }
        c.title = m.title.clone();
        c.look = m.look.clone();
        c.reaction = m.reaction.clone();
        c.rare = m.rare;
        c.variants = m.variants;
        c.vendor = m.vendor;
        if let Some(s) = &m.summon {
            c.owner = s.owner;
        }
        if let Some(k) = &m.creature {
            c.npc = k.npc;
            c.classification = k.classification.clone();
            c.sees_stealth = k.sees_stealth;
        }
        c.talk = self.combat.talk_of(id);
        c.skinnable = c.dead && self.combat.can_be_skinned(id);
        Some(c)
    }

    /// The lootable objects on each continent, for combat to open.
    pub(super) fn read_lootables(&mut self) {
        let mut all = BTreeMap::new();
        for (key, g) in self.grounds().iter() {
            let list: Vec<_> = wanderdelve_ground::lootables::read_lootables(&self.world, g)
                .into_iter()
                .map(Arc::new)
                .collect();
            if !list.is_empty() {
                all.insert(key.clone(), list);
            }
        }
        self.combat.set_lootables(all);
        self.read_texts();
        self.read_ladders();
        self.read_quest_objects();
        self.read_professions();
    }

    /// The world's professions for combat, with each continent's zones, gathering points, and
    /// the stations and fishing pools on its ground.
    fn read_professions(&mut self) {
        let grounds = self.grounds().clone();
        let w = &self.world;
        let mut stations = BTreeMap::new();
        let mut pools = BTreeMap::new();
        for (key, g) in grounds.iter() {
            stations.insert(key.clone(), wanderdelve_ground::stations::read_stations(w, g));
            pools.insert(key.clone(), wanderdelve_ground::stations::read_pools(w, g));
        }
        self.combat
            .set_profession_world(Arc::new(wanderdelve_combat::professions::ProfessionWorld {
                professions: w.professions.clone(),
                zones: w.zones.clone(),
                gathering: w.gathering.clone(),
                stations,
                pools,
            }));
    }

    /// The world's quests, dialogues, factions and areas for combat, with the objects quests use
    /// on each continent's ground.
    fn read_quest_objects(&mut self) {
        let grounds = self.grounds().clone();
        let refs = grounds.iter().map(|(k, g)| (k.clone(), g.as_ref())).collect();
        let w = &self.world;
        self.combat
            .set_quest_world(Arc::new(wanderdelve_combat::lore::QuestWorld {
                quests: w.quests.clone(),
                dialogues: w.dialogues.clone(),
                factions: w.factions.clone(),
                areas: w.areas.clone(),
                objects: wanderdelve_ground::questobjects::read_quest_objects(w, &refs),
                daily_reset: w.daily_reset,
            }));
    }

    /// Tells the builder where the players are, every PATH_AHEAD_EVERY, starting it as the first
    /// player's in, so mobs' searches near them find their chunks built.
    pub(super) fn look_ahead(&mut self, now: f64) {
        if now - self.ahead_at < PATH_AHEAD_EVERY.as_secs_f64() || self.playing() == 0 {
            return;
        }
        self.ahead_at = now;
        let ahead = self.ahead.get_or_insert_with(|| {
            let ahead = Arc::new(PathAhead::new(PATH_AHEAD_FT));
            let run = ahead.clone();
            std::thread::Builder::new()
                .name("path-ahead".into())
                .spawn(move || run.run())
                .expect("starting the path-ahead thread");
            ahead
        });
        let mut around = Vec::new();
        for p in self.combat.state.ecs.query::<&super::Player>().iter() {
            if let Some(g) = self.combat.state.grounds.get(&p.continent) {
                around.push(PathAround {
                    g: g.clone(),
                    at: p.at,
                });
            }
        }
        ahead.want(around);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Conn, FROST, character, client, enter, package_world};
    use super::super::*;
    use crate::saver::Saver;
    use serde_json::Value;
    use wanderdelve_protocol::rails::Character;

    /// A world with a goblin of `goblin`'s numbers placed 20 ft north of the spawn at (100, 200),
    /// a graveyard 100 ft east of it, and the Frost class.
    fn goblin_world(goblin: &str) -> Arc<World> {
        let goblin = match goblin {
            "" => r#"{"id": "gobl0001", "name": "Goblin", "look": {"body": "goblin"}}"#.to_string(),
            numbers => {
                format!(r#"{{"id": "gobl0001", "name": "Goblin", "look": {{"body": "goblin"}}, {numbers}}}"#)
            }
        };
        package_world(
            r#"{"levelCap": 20,
            "origins": [{"origin": "stock-gameplay:human", "arrivals": ["start"]}]}"#,
            &["main"],
            &[
                ("classes", "frst0001", FROST),
                ("main/arrivals", "start", r#"{"id": "start", "at": [100, 200]}"#),
                ("creatures", "gobl0001", &goblin),
                (
                    "main/graveyards",
                    "g1",
                    r#"{"id": "g1", "name": "Glen", "at": [200, 200]}"#,
                ),
                (
                    "main/spawns",
                    "p1",
                    r#"{"id": "p1", "creature": "gobl0001", "at": [100, 0, 220], "levels": 3}"#,
                ),
            ],
        )
    }

    /// A game of that world on a clock the test moves on, saving to a file of its own, with Ada,
    /// a level 3 Frost, at the spawn facing the goblin, a tick gone by.
    struct Fight {
        game: Game,
        clock: Arc<std::sync::Mutex<f64>>,
        session: u64,
        ada: Conn,
        saver: Saver,
        dir: tempfile::TempDir,
    }

    fn fight(goblin: &str) -> Fight {
        let dir = tempfile::tempdir().unwrap();
        let saves = wanderdelve_saves::Saves::open(dir.path().join("saves.sqlite")).unwrap();
        let ada = Character {
            class: Some("frst0001".into()),
            ..character(1, "Ada")
        };
        saves.import_character(&ada).unwrap();
        let saver = Saver::start(saves);
        let secs = Arc::new(std::sync::Mutex::new(1_800_000_000.0));
        let c = secs.clone();
        let clock: Clock = Arc::new(move || UNIX_EPOCH + Duration::from_secs_f64(*c.lock().unwrap()));
        let mut game = Game::new(goblin_world(goblin), Some(saver.clone()))
            .without_ground()
            .with_clock(clock);
        // Every roll comes out in the middle, so each attack lands, neither missed nor avoided,
        // and none crits.
        game.combat.set_roll(Box::new(|| 0.5));
        let (session, ada) = enter(&mut game, ada);
        game.tick();
        Fight {
            game,
            clock: secs,
            session: session.unwrap(),
            ada,
            saver,
            dir,
        }
    }

    impl Fight {
        /// Moves the clock on and the game with it, a tick at a time.
        fn pass(&mut self, mut s: f64) {
            while s > 0.0 {
                *self.clock.lock().unwrap() += TICK.as_secs_f64();
                self.game.tick();
                s -= TICK.as_secs_f64();
            }
        }

        fn say(&mut self, json: &str) {
            self.game.handle(Event::Message {
                id: 1,
                session: self.session,
                message: client(json),
            });
        }

        /// Ada as she's saved.
        fn saved(&self) -> Character {
            self.saver.flush_blocking();
            let saves = wanderdelve_saves::Saves::open(self.dir.path().join("saves.sqlite")).unwrap();
            saves.character(1).unwrap().unwrap()
        }
    }

    fn of_type<'a>(heard: &'a [Value], t: &str) -> Vec<&'a Value> {
        heard.iter().filter(|m| m["type"] == t).collect()
    }

    #[test]
    fn a_player_sees_the_placed_goblin_which_notices_and_fights_her() {
        let mut f = fight(r#""aggressive": true"#);
        let heard = f.ada.heard();
        let goblin = &heard[1]["characters"][0];
        assert_eq!(goblin["id"], -1);
        assert_eq!(
            (goblin["name"].as_str(), goblin["level"].as_i64()),
            (Some("Goblin"), Some(3))
        );
        assert_eq!(goblin["look"]["body"], "goblin");
        assert_eq!(goblin["reaction"], "hostile");
        assert_eq!(of_type(&heard, "inventory")[0]["gold"], 0);
        f.pass(5.0);
        let heard = f.ada.heard();
        assert_eq!(of_type(&heard, "aggro")[0]["target"], 1, "it notices her");
        assert!(
            of_type(&heard, "moved").iter().any(|m| m["id"] == -1),
            "it runs at her"
        );
        let u = f.game.combat.get(1).unwrap();
        assert!(u.health < u.max_health, "it hits her");
    }

    /// The item an inventory shows at a place.
    fn placed<'a>(inventory: &'a Value, at: &str) -> &'a Value {
        inventory["items"]
            .as_array()
            .and_then(|items| items.iter().find(|it| it["at"] == at))
            .unwrap_or(&Value::Null)
    }

    #[test]
    fn a_player_who_kills_a_goblin_gets_experience_and_loot_and_keeps_them() {
        let mut f =
            fight(r#""health": 0.01, "loot": {"items": [{"item": "stock-gameplay:oat-cake", "chance": 1}]}"#);
        f.ada.heard();
        f.say(r#"{"type":"use","ability":"zap","target":-1}"#);
        f.pass(1.0);
        let heard = f.ada.heard();
        assert!(!of_type(&heard, "died").is_empty(), "heard {heard:?}");
        let xp = of_type(&heard, "xp");
        assert!(xp[0]["gained"].as_i64().unwrap() > 0, "{xp:?}");
        let lootable = of_type(&heard, "lootable");
        assert_eq!(
            (&lootable[0]["id"], &lootable[0]["has"]),
            (&Value::from(-1), &Value::from(true))
        );
        f.say(r#"{"type":"openLoot","id":-1}"#);
        f.say(r#"{"type":"takeLoot","id":-1,"slot":"all"}"#);
        let heard = f.ada.heard();
        let inventory = of_type(&heard, "inventory");
        let last = inventory.last().unwrap();
        assert_eq!(placed(last, "bag:0")["name"], "Oat Cake", "heard {heard:?}");
        assert!(last["gold"].as_i64().unwrap() > 0);
        let saved = f.saved();
        assert!(saved.xp > 0);
        assert_eq!(
            saved.backpack[0].as_ref().unwrap().item,
            "stock-gameplay:oat-cake"
        );
        assert_eq!(saved.gold, f.game.combat.bags(1).gold);
    }

    #[test]
    fn a_character_comes_back_with_what_it_kept() {
        let mut game = Game::new(goblin_world(""), None).without_ground();
        let kept = wanderdelve_protocol::rails::Kept {
            death: Some(wanderdelve_protocol::rails::Death {
                state: "ghost".into(),
                died_at: "2027-01-01T00:00:00Z".into(),
                corpse: Some(wanderdelve_protocol::rails::Corpse {
                    continent: "main".into(),
                    at: [100.0, 0.0, 210.0],
                }),
            }),
            ..Default::default()
        };
        let cake = wanderdelve_protocol::rails::Entry {
            item: "stock-gameplay:oat-cake".into(),
            count: 2,
            ..Default::default()
        };
        let (_, mut ada) = enter(
            &mut game,
            Character {
                class: Some("frst0001".into()),
                xp: 40,
                gold: 50,
                backpack: vec![None, Some(cake)],
                kept: Some(kept),
                ..character(1, "Ada")
            },
        );
        let heard = ada.heard();
        assert_eq!(heard[0]["you"]["ghost"], true, "{heard:?}");
        assert_eq!(of_type(&heard, "death")[0]["state"], "ghost");
        let body = of_type(&heard, "appear");
        assert_eq!(
            body[0]["character"]["name"], "Corpse of Ada",
            "her body lies near"
        );
        assert_eq!(of_type(&heard, "graveyards")[0]["graveyards"][0]["id"], "g1");
        assert_eq!(of_type(&heard, "xp")[0]["xp"], 40);
        let inventory = of_type(&heard, "inventory")[0];
        assert_eq!(
            placed(inventory, "bag:1")["name"],
            "Oat Cake",
            "a written item, not rolled"
        );
        assert_eq!(
            (&inventory["gold"], &placed(inventory, "chest")["name"]),
            (&Value::from(50), &Value::from("Trainee's Cloth Robe"))
        );
    }

    #[test]
    fn a_player_who_dies_lies_dead_releases_and_comes_back_at_a_graveyard() {
        let mut f = fight(r#""aggressive": true, "damage": 100"#);
        f.pass(30.0);
        let heard = f.ada.heard();
        let deaths = of_type(&heard, "death");
        assert_eq!(deaths.last().unwrap()["state"], "dead", "heard {heard:?}");
        assert!(f.game.player(1).unwrap().dead);
        assert_eq!(f.saved().kept.unwrap().death.unwrap().state, "dead");

        // Lying dead, she can't move or fight.
        let at = f.game.player(1).unwrap().at;
        let t = *f.clock.lock().unwrap() * 1000.0;
        f.say(&format!(
            r#"{{"type":"move","t":{t},"at":[{},{},{}],"yaw":0,"move":{{"forward":1}}}}"#,
            at[0] + 5.0,
            at[1],
            at[2]
        ));
        f.say(r#"{"type":"use","ability":"zap","target":-1}"#);
        let heard = f.ada.heard();
        assert_eq!(of_type(&heard, "correct").len(), 1);
        assert_eq!(
            of_type(&heard, "log")[0]["text"],
            "You can't do that while you're dead."
        );

        f.say(r#"{"type":"release"}"#);
        let heard = f.ada.heard();
        assert_eq!(of_type(&heard, "death").last().unwrap()["state"], "ghost");
        let p = f.game.player(1).unwrap();
        assert!(
            p.ghost && (p.at[0] - 200.0).abs() < 1.0,
            "at the graveyard: {:?}",
            p.at
        );
        drop(p);
        let saved = f.saved().kept.unwrap().death.unwrap();
        assert_eq!(saved.state, "ghost");
        assert!(saved.corpse.is_some());

        f.say(r#"{"type":"resurrect","healer":true}"#);
        let heard = f.ada.heard();
        assert_eq!(of_type(&heard, "death").last().unwrap()["state"], "alive");
        assert!(f.game.combat.get(1).unwrap().health > 0.0);
        assert!(!f.game.player(1).unwrap().ghost);
        assert!(f.saved().kept.is_none());
    }
}
