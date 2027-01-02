//! creatures_test.go's and kits_test.go's tests of reading a world's creatures, NPCs, kits and
//! placed mobs.

use std::sync::Arc;

use serde_json::json;

use crate::Levels;
use crate::testworld::TestWorld;

/// How many creatures the stock creatures package has.
fn stock_creature_count() -> usize {
    std::fs::read_dir(wanderdelve_source::testing::stock_folder().join("stock-gameplay/records/creatures"))
        .unwrap()
        .count()
}

/// A World with two Lands, main and isle, and one origin.
fn two_lands() -> TestWorld {
    TestWorld::new(
        r#"{"origins":[{"origin":"stock-gameplay:human","arrivals":["start"]}]}"#,
        &["main", "isle"],
    )
}

#[test]
fn reading_creatures_skips_ones_it_cant_read() {
    let w = two_lands()
        .records(
            "creatures",
            r#"[{"id":"gobl0001","name":"Goblin","look":{"body":"goblin"},"reaction":"hostile",
            "classification":"normal","health":0.8,"aggroRadius":40,"attack":{"speed":1.8,"range":"melee"},"speed":1.1},
            {"id":"wolf0001","name":"Wolf","look":{"body":"wolf"},"attack":{"range":12}},
            {"id":"bad00001","attack":{"speed":"fast"}}]"#,
        )
        .record("creatures", "none", r#"{"name":"No id"}"#)
        .open();
    assert_eq!(w.creatures.len(), 2 + stock_creature_count());
    assert_eq!(w.creatures[0].id, "gobl0001");
    assert_eq!(w.creatures.last().unwrap().id, "wolf0001");
    let g = w.creature("gobl0001").unwrap();
    assert!(
        g.name == "Goblin"
            && g.reaction == "hostile"
            && g.health == 0.8
            && g.aggro_radius == 40.0
            && g.attack.speed == 1.8
            && g.attack.range.melee
            && g.speed == 1.1
            && g.look == json!({"body": "goblin"}),
        "goblin = {g:?}"
    );
    let r = w.creature("wolf0001").unwrap().attack.range;
    assert!(!r.melee && r.feet == 12.0, "wolf's range = {r:?}");
    assert!(w.creature("bad00001").is_none() && w.creature("nope").is_none());
}

#[test]
fn reads_placed_mobs() {
    let w = two_lands()
        .record(
            "creatures",
            "gobl0001",
            r#"{"id":"gobl0001","name":"Goblin","look":{"body":"goblin"}}"#,
        )
        .land(
            "main",
            "spawns",
            r#"[
            {"id":"p1","creature":"gobl0001","at":[10,2,20],"yaw":90,"levels":3,"respawn":300},
            {"id":"p2","creature":"gobl0001","at":[30,0,40],"levels":[5,2],"wander":0},
            {"id":"p3","npc":"vend0001","at":[0,0,0]},
            {"id":"p4","creature":"gone0001","at":[0,0,0],"levels":1},
            {"id":"p6","creature":"gobl0001","at":[0,0,0],"levels":"lots"}
        ]"#,
        )
        .land(
            "isle",
            "spawns",
            r#"[{"id":"p5","creature":"gobl0001","at":[1,0,1]}]"#,
        )
        .open();
    assert_eq!(w.placed.len(), 3, "placed = {:?}", w.placed);
    let placed = |id: &str| w.placed.iter().find(|p| p.id == id).unwrap();
    let (one, two, isle) = (placed("p1"), placed("p2"), placed("p5"));
    assert!(
        one.id == "p1"
            && one.continent == "main"
            && one.at.0 == [10.0, 2.0, 20.0]
            && one.yaw == 90.0
            && one.levels == Some(Levels([3, 3]))
            && one.respawn == 300.0
            && one.wander.is_none(),
        "first = {one:?}"
    );
    assert!(
        two.levels == Some(Levels([2, 5])) && two.wander == Some(0.0),
        "second = {two:?}"
    );
    assert!(
        isle.continent == "isle" && isle.levels.is_none(),
        "on the isle, with no levels = {isle:?}"
    );
}

#[test]
fn reads_npcs_and_placed_ones() {
    let w = two_lands()
        .records(
            "npcs",
            r#"[{"id":"gard0001","name":"Human Guard","title":"Guard","look":{"body":"humanoid"},"aggressive":true,"says":["Move along."]},
            {"id":"inn00001","name":"Innkeeper","look":{"body":"humanoid"},"reaction":"neutral"},
            {"id":"bad00001","name":"Bad","look":{"body":"humanoid"},"reaction":"hostile","loot":{"junk":1}}]"#,
        )
        .land(
            "main",
            "spawns",
            r#"[
            {"id":"p1","npc":"gard0001","name":"Captain Hollis","title":"Captain","dialogue":"hols0001","at":[1,0,2],"levels":25},
            {"id":"p2","npc":"gard0001","at":[3,0,4],"levels":[5,10]},
            {"id":"p3","npc":"gone0001","at":[0,0,0]}
        ]"#,
        )
        .open();
    assert_eq!(w.npcs.len(), 3);
    let g = w.npc("gard0001").unwrap();
    assert!(
        g.npc && g.title == "Guard" && g.reaction == "friendly" && g.aggressive && g.says == ["Move along."],
        "guard = {g:?}"
    );
    assert_eq!(w.npc("inn00001").unwrap().reaction, "neutral");
    let bad = w.npc("bad00001").unwrap();
    assert!(
        bad.reaction == "friendly" && bad.loot.is_none(),
        "an NPC kept hostile or loot: {bad:?}"
    );
    assert!(w.creature("gard0001").is_none(), "an NPC is among the creatures");
    assert_eq!(w.placed.len(), 2);
    let (one, two) = (&w.placed[0], &w.placed[1]);
    assert!(
        one.npc == "gard0001"
            && one.creature.is_empty()
            && one.name == "Captain Hollis"
            && one.title == "Captain"
            && one.dialogue == "hols0001"
            && one.levels == Some(Levels([25, 25])),
        "Hollis = {one:?}"
    );
    assert!(
        two.name.is_empty() && two.levels == Some(Levels([5, 10])),
        "the other guard = {two:?}"
    );
}

#[test]
fn a_world_with_no_mobs_or_bad_spawns_still_loads() {
    let w = two_lands()
        .land(
            "main",
            "spawns",
            r#"[{"id":"p1","creature":"gobl0001","at":"lots"}]"#,
        )
        .open();
    assert_eq!(w.creatures.len(), stock_creature_count());
    assert!(w.placed.is_empty());
}

#[test]
fn every_world_has_the_other_packages_creatures() {
    let world = || {
        two_lands()
            .record(
                "creatures",
                "sneak001",
                r#"{"id":"stock-gameplay:wolf","name":"Not the wolf","look":{"body":"wolf"}}"#,
            )
            .land(
                "main",
                "spawns",
                r#"[
            {"id":"p1","creature":"stock-gameplay:wolf","at":[10,0,20],"levels":3},
            {"id":"p2","creature":"stock-gameplay:nobody","at":[0,0,0],"levels":1},
            {"id":"p3","creature":"wolf","at":[0,0,0],"levels":1}
        ]"#,
            )
            .open()
    };
    let (a, b) = (world(), world());
    let wolf = a.creature("stock-gameplay:wolf").unwrap();
    assert_eq!(
        wolf.name, "Wolf",
        "a world's own creature can't take another package's id"
    );
    assert!(
        wolf.kit
            .as_ref()
            .unwrap()
            .ability("stock-gameplay:beast/bite")
            .is_some()
    );
    assert!(
        !Arc::ptr_eq(wolf, b.creature("stock-gameplay:wolf").unwrap()),
        "two worlds share one stock wolf"
    );
    assert!(
        a.placed.len() == 1 && a.placed[0].creature == "stock-gameplay:wolf",
        "a bare id is the world's own, and it has no wolf"
    );
    let mage = a.creature("stock-gameplay:skeleton-mage").unwrap();
    let kit = mage.kit.as_ref().unwrap();
    assert!(
        kit.ability("stock-gameplay:ranged/frostBolt").is_some()
            && kit.ability("stock-gameplay:undead/bolt").is_some()
    );
}

#[test]
fn a_world_overrides_another_packages_creature() {
    let w = two_lands()
        .record(
            "creatures",
            "grey-wolf",
            r#"{"$overrides":"stock-gameplay:wolf","name":"Grey Wolf","health":2,"tags":null}"#,
        )
        .record(
            "creatures",
            "bare",
            r#"{"$overrides":"kobold-skulker","name":"Wrong"}"#,
        )
        .record(
            "creatures",
            "nobody",
            r#"{"$overrides":"stock-gameplay:nobody","name":"Nobody"}"#,
        )
        .open();
    let wolf = w.creature("stock-gameplay:wolf").unwrap();
    assert!(
        wolf.name == "Grey Wolf"
            && wolf.health == 2.0
            && wolf.creature_type == "beast"
            && wolf.tags.is_empty()
            && wolf
                .kit
                .as_ref()
                .unwrap()
                .ability("stock-gameplay:beast/bite")
                .is_some(),
        "the changed wolf: {wolf:?}"
    );
    assert!(
        w.creature("grey-wolf").is_none(),
        "an override isn't a creature of its own"
    );
    assert_eq!(
        w.creature("stock-gameplay:kobold-skulker").unwrap().name,
        "Kobold Skulker"
    );
    assert!(w.creature("stock-gameplay:nobody").is_none() && w.creature("bare").is_none());
    let other = two_lands().open();
    let wolf = other.creature("stock-gameplay:wolf").unwrap();
    assert!(
        wolf.name == "Wolf" && !wolf.tags.is_empty(),
        "one world's change reached another"
    );
}

#[test]
fn a_creature_names_the_boss_track_its_fight_plays() {
    let w = two_lands()
        .record(
            "creatures",
            "grey-wolf",
            r#"{"$overrides":"stock-gameplay:wolf","bossTrack":"stock-audio:black-knight"}"#,
        )
        .record(
            "creatures",
            "barrow-lord",
            r#"{"id":"barrow-lord","name":"Barrow Lord","bossTrack":"dirge"}"#,
        )
        .open();
    let wolf = w.creature("stock-gameplay:wolf").unwrap();
    assert_eq!(wolf.track(), Some("stock-audio:black-knight"));
    assert_eq!(
        w.creature("barrow-lord").unwrap().track(),
        Some("dirge"),
        "the World's own"
    );
    assert_eq!(w.creature("stock-gameplay:kobold-skulker").unwrap().track(), None);
}

#[test]
fn a_world_makes_kits_of_its_own() {
    let w = two_lands()
        .record(
            "kits",
            "frogfolk",
            r#"{"id":"frogfolk","abilities":[{"id":"spit","params":{"damage":{"default":5,"min":1,"max":50,"at":["effects.0.amount"]}},"ability":{"name":"Spit","target":"enemy","range":"melee","effects":[{"type":"damage","affects":"target","amount":5,"status":"frogfolk/slimed"}]}}],"statuses":[{"id":"frogfolk/slimed","name":"Slimed","duration":4}]}"#,
        )
        .record(
            "kits",
            "beast",
            r#"{"id":"beast","abilities":[{"id":"bite","ability":{"name":"Mine","target":"enemy","range":"melee","effects":[]}}]}"#,
        )
        .record("kits", "toads", r#"{"id":"frogs","abilities":[]}"#)
        .record(
            "creatures",
            "frog0001",
            r#"{"id":"frog0001","name":"Frogman","creatureType":"humanoid","abilities":[{"id":"frogfolk/spit","params":{"damage":9}},"beast/bite","stock-gameplay:beast/bite","frogs/anything"]}"#,
        )
        .open();
    let kit = w.creature("frog0001").unwrap().kit.clone().unwrap();
    assert_eq!(kit.abilities.len(), 3);
    let spit = kit.ability("frogfolk/spit").unwrap();
    assert_eq!(spit.effects[0].amount.min, 9.0);
    assert!(kit.status("frogfolk/slimed").is_some());
    assert_eq!(
        kit.ability("beast/bite").unwrap().name,
        "Mine",
        "a bare kit is the world's own"
    );
    assert_eq!(kit.ability("stock-gameplay:beast/bite").unwrap().name, "Bite");
}

#[test]
fn a_creature_on_a_worlds_own_body_reaches_as_far_as_it() {
    let w = two_lands()
        .record("bodies", "blob", r#"{"reach": 6}"#)
        .record(
            "creatures",
            "blob0001",
            r#"{"id":"blob0001","name":"Blob","look":{"body":"blob","scale":2}}"#,
        )
        .open();
    assert_eq!(
        crate::body_reach(w.creature("blob0001").map(|c| c.as_ref())),
        12.0
    );
}

#[test]
fn an_innkeepers_own_rest_area_comes_before_a_regions_area() {
    let w = two_lands()
        .record("npcs", "inn00001", r#"{"id":"inn00001","name":"Innkeeper"}"#)
        .land(
            "main",
            "spawns",
            r#"[{"id":"p1","npc":"inn00001","at":[100,0,100],"innkeeper":true,"restArea":"nowhere",
                 "rest":[[0,0],[300,0],[300,300],[0,300]]}]"#,
        )
        .open();
    assert_eq!(w.placed[0].rest.len(), 4);
    assert!(
        w.resting("main", 250.0, 250.0),
        "inside its own outline, far from it"
    );
    assert!(!w.resting("main", 350.0, 100.0));
}

#[test]
fn a_tavern_has_hirelings_made_for_it_or_written_by_hand() {
    let w = two_lands()
        .record("npcs", "inn00001", r#"{"id":"inn00001","name":"Innkeeper"}"#)
        .land(
            "main",
            "spawns",
            r#"[{"id":"p1","npc":"inn00001","at":[0,0,0],"hirelings":true},
                {"id":"p2","npc":"inn00001","at":[0,0,0],"hirelings":false},
                {"id":"p3","npc":"inn00001","at":[0,0,0]},
                {"id":"p4","npc":"inn00001","at":[0,0,0],"hirelings":[
                    {"class":"stock-gameplay:warrior","specialization":"protection","name":"Bram Hale",
                     "look":{"hair":"short"}}]}]"#,
        )
        .open();
    let by = |id: &str| w.placed.iter().find(|p| p.id == id).unwrap().hirelings.clone();
    assert_eq!(by("p1"), Some(vec![]));
    assert_eq!(by("p2"), None);
    assert_eq!(by("p3"), None);
    let roster = by("p4").unwrap();
    assert_eq!(roster[0].class, "stock-gameplay:warrior");
    assert_eq!(roster[0].specialization, "protection");
    assert_eq!(roster[0].name, "Bram Hale");
    assert_eq!(roster[0].origin, "");
    assert_eq!(roster[0].look["hair"], "short");
}

#[test]
fn a_placed_mob_refills_when_its_spawn_area_does() {
    let w = two_lands()
        .record("creatures", "gobl0001", r#"{"id":"gobl0001","name":"Goblin"}"#)
        .land(
            "main",
            "spawn-areas",
            r#"[{"id":"den","spawns":[],"refill":true},{"id":"camp","spawns":[]}]"#,
        )
        .land(
            "main",
            "spawns",
            r#"[{"id":"p1","creature":"gobl0001","at":[0,0,0],"spawnArea":"den"},
                {"id":"p2","creature":"gobl0001","at":[0,0,0],"spawnArea":"camp"},
                {"id":"p3","creature":"gobl0001","at":[0,0,0]}]"#,
        )
        .open();
    let refills: Vec<(&str, bool)> = w.placed.iter().map(|p| (p.id.as_str(), p.refill)).collect();
    assert_eq!(refills, [("p1", true), ("p2", false), ("p3", false)]);
    assert_eq!(w.placed[0].spawn_area, "den");
}

#[test]
fn another_packages_boss_names_its_own_kit_in_its_phases_as_the_world_sees_it() {
    let mut fields = json!({
        "abilities": ["fen/acidSpray", "stock-gameplay:beast/bite"],
        "phases": [{"starts": {"healthBelow": 50}, "enter": "fen/growHead",
                    "tactics": {"type": "priority", "abilities": ["fen/acidSpray", "stock-gameplay:beast/bite"]}}],
        "intermissions": [{"starts": {"healthBelow": 60}, "ends": {"phaseSeconds": 20}, "enter": "fen/raiseDrowned"}]
    });
    let seen = |s: &str| wanderdelve_source::names::qualify("hydra-fen", s);
    crate::creatures::name_as_seen(fields.as_object_mut().unwrap(), &|s| {
        if s.contains(':') { s.to_string() } else { seen(s) }
    });
    assert_eq!(fields["phases"][0]["enter"], "hydra-fen:fen/growHead");
    assert_eq!(
        fields["phases"][0]["tactics"]["abilities"],
        json!(["hydra-fen:fen/acidSpray", "stock-gameplay:beast/bite"])
    );
    assert_eq!(fields["intermissions"][0]["enter"], "hydra-fen:fen/raiseDrowned");
}

#[test]
fn a_placed_npc_of_another_packages_kind_is_found_among_the_worlds_own() {
    let dir = tempfile::tempdir().unwrap();
    let mut mine = wanderdelve_source::Package::new(wanderdelve_source::Manifest::new("mine", "Mine"));
    let kind = json!({"id": "captive", "name": "Captive"});
    let kind = kind.as_object().unwrap().clone();
    mine.records.insert("npcs", "captive", kind).unwrap();
    mine.write(&dir.path().join("mine")).unwrap();
    let mut manifest = wanderdelve_source::Manifest::new("town", "Town");
    manifest.dependencies.push(wanderdelve_source::Dependency {
        slug: "mine".into(),
        version: Some("0.1".parse().unwrap()),
        hash: None,
    });
    let mut town = wanderdelve_source::Package::new(manifest);
    let settings = json!({"name": "Town"});
    town.records
        .insert("world", "settings", settings.as_object().unwrap().clone())
        .unwrap();
    let mayor = json!({"id": "townhall", "name": "Mayor"});
    town.records
        .insert("npcs", "townhall", mayor.as_object().unwrap().clone())
        .unwrap();
    let mut main = wanderdelve_source::Land::new("main").unwrap();
    let spawns = [("p1", "townhall"), ("p2", "mine:captive")];
    for (id, npc) in spawns {
        let p = json!({"id": id, "npc": npc, "at": [0, 0, 0]});
        main.records
            .insert("spawns", id, p.as_object().unwrap().clone())
            .unwrap();
    }
    town.lands.insert("main".into(), main);
    town.write(&dir.path().join("town")).unwrap();
    let set = Arc::new(wanderdelve_source::PackageSet::in_folder(dir.path()).unwrap());
    let w = crate::World::read_package(set, "town").unwrap();
    let placed: Vec<&str> = w.placed.iter().map(|p| p.npc.as_str()).collect();
    assert_eq!(placed, ["townhall", "mine:captive"], "a placed NPC went missing");
}

#[test]
fn a_creature_sets_the_params_of_another_packages_kit_ability() {
    let w = two_lands()
        .record(
            "creatures",
            "wolf0001",
            r#"{"id":"wolf0001","name":"Big Wolf","creatureType":"beast","abilities":[{"id":"stock-gameplay:beast/bite","params":{"damage":33,"cooldown":21}}],
               "phases":[{"name":"Mad","starts":{"healthBelow":50},"enter":"stock-gameplay:beast/bite"}]}"#,
        )
        .open();
    let kit = w.creature("wolf0001").unwrap().kit.clone().unwrap();
    let bite = kit.ability("stock-gameplay:beast/bite").unwrap();
    assert_eq!(bite.effects[0].amount.min, 33.0);
    assert_eq!(bite.cooldown, 21.0);
}

#[test]
fn a_layers_params_hold_though_a_phase_names_the_ability_too() {
    let w = two_lands()
        .record(
            "creatures",
            "wolf0002",
            r#"{"id":"wolf0002","name":"Big Wolf","creatureType":"beast","abilities":[],
               "phases":[{"name":"Mad","starts":{"healthBelow":50},"enter":"stock-gameplay:beast/bite"}],
               "layers":[{"name":"teeth","minLevel":20,"abilities":[{"id":"stock-gameplay:beast/bite","params":{"damage":33}}]}]}"#,
        )
        .open();
    let kit = w.creature("wolf0002").unwrap().kit.clone().unwrap();
    assert_eq!(
        kit.ability("stock-gameplay:beast/bite").unwrap().effects[0]
            .amount
            .min,
        33.0
    );
}
