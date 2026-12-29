use crate::World;
use crate::hirelings::{self, Entry, PLACES};
use crate::testworld::TestWorld;

const FOUR: &str =
    r#"["stock-gameplay:warrior", "stock-gameplay:paladin", "stock-gameplay:druid", "stock-gameplay:mage"]"#;

/// A World playing classes `classes`, a JSON list, offering origins `origins`, a JSON list of
/// offers, with a Tavern p1 whose `hirelings` is `hirelings`.
fn world(classes: &str, origins: &str, hirelings: &str) -> World {
    TestWorld::new(
        &format!(r#"{{"name": "T", "classes": {classes}, "origins": {origins}}}"#),
        &["main"],
    )
    .record("npcs", "inn00001", r#"{"id":"inn00001","name":"Innkeeper"}"#)
    .land(
        "main",
        "spawns",
        &format!(
            r#"[{{"id":"p1","npc":"inn00001","at":[0,0,0],"hirelings":{hirelings}}},
                {{"id":"p2","npc":"inn00001","at":[0,0,0]}}]"#
        ),
    )
    .open()
}

const HUMANS: &str = r#"[{"origin": "stock-gameplay:human", "arrivals": ["start"]}]"#;

fn roster(w: &World, kept: &[Entry], seed: u64) -> Vec<Entry> {
    let tavern = w.placed.iter().find(|p| p.id == "p1").unwrap();
    hirelings::roster(w, tavern, kept, seed)
}

fn specs(r: &[Entry]) -> Vec<(usize, &str)> {
    r.iter().map(|e| (e.place, e.specialization.as_str())).collect()
}

#[test]
fn a_roster_has_two_tanks_two_healers_and_four_damage_dealers_repeating_as_few_as_it_can() {
    let w = world(FOUR, HUMANS, "true");
    let r = roster(&w, &[], 7);
    assert_eq!(r.len(), 8);
    for e in &r {
        let class = w.class(&e.class).unwrap();
        let spec = class
            .specializations
            .iter()
            .find(|s| s.id == e.specialization)
            .unwrap();
        assert_eq!(spec.role, PLACES[e.place], "{e:?}");
        assert_eq!(e.origin, "stock-gameplay:human");
        assert!(
            e.look.contains_key("bodyType") && e.look.contains_key("colors"),
            "{e:?}"
        );
        assert!(!e.by_hand);
    }
    let mut each: Vec<(&str, &str)> = r
        .iter()
        .map(|e| (e.class.as_str(), e.specialization.as_str()))
        .collect();
    each.sort();
    each.dedup();
    assert_eq!(each.len(), 8, "every specialization once: {each:?}");
    let mut names: Vec<&str> = r.iter().map(|e| e.name.as_str()).collect();
    assert!(
        names.iter().all(|n| n.contains(' ')),
        "a given and a family name: {names:?}"
    );
    names.sort();
    names.dedup();
    assert_eq!(names.len(), 8, "no name twice");
}

#[test]
fn the_same_seed_makes_the_same_roster_and_another_another() {
    let w = world(FOUR, HUMANS, "true");
    assert_eq!(roster(&w, &[], 7), roster(&w, &[], 7));
    let names = |r: Vec<Entry>| r.into_iter().map(|e| e.name).collect::<Vec<_>>();
    assert_ne!(names(roster(&w, &[], 7)), names(roster(&w, &[], 8)));
}

#[test]
fn a_place_no_specialization_can_fill_is_left_out() {
    let w = world(r#"["stock-gameplay:warrior"]"#, HUMANS, "true");
    let r = roster(&w, &[], 7);
    assert_eq!(
        specs(&r),
        [
            (0, "protector"),
            (1, "protector"),
            (4, "destroyer"),
            (5, "destroyer"),
            (6, "destroyer"),
            (7, "destroyer")
        ]
    );
}

#[test]
fn hirelings_are_only_of_origins_that_can_be_their_class_spread_among_them() {
    let origins = r#"[{"origin": "stock-gameplay:human", "arrivals": ["start"], "classes": ["stock-gameplay:warrior"]},
        {"origin": "stock-gameplay:elf", "arrivals": ["start"]}]"#;
    let w = world(FOUR, origins, "true");
    let r = roster(&w, &[], 7);
    assert_eq!(r.len(), 8);
    for e in &r {
        assert!(w.allows(&e.origin, &e.class), "{e:?}");
    }
    let humans = r.iter().filter(|e| e.origin == "stock-gameplay:human").count();
    assert!((1..=2).contains(&humans), "humans are only warriors: {humans}");
}

#[test]
fn hirelings_written_by_hand_take_their_roles_first_places_and_the_rest_are_made() {
    let hand = r#"[
        {"class": "stock-gameplay:warrior", "specialization": "protector", "name": "Bram Hale", "look": {"hair": "bun"}},
        {"class": "stock-gameplay:warrior", "specialization": "protector"},
        {"class": "stock-gameplay:paladin", "specialization": "defender", "name": "Too Many"},
        {"class": "stock-gameplay:warrior", "specialization": "nothing", "name": "No Such"},
        {"class": "stock-gameplay:mage", "specialization": "blood", "origin": "stock-gameplay:human"}]"#;
    let w = world(FOUR, HUMANS, hand);
    let r = roster(&w, &[], 7);
    assert_eq!(r.len(), 8);
    let bram = &r[0];
    assert_eq!((bram.place, bram.name.as_str()), (0, "Bram Hale"));
    assert_eq!(bram.look["hair"], "bun");
    assert!(bram.by_hand);
    assert!(r[1].by_hand && !r[1].name.is_empty() && r[1].specialization == "protector");
    assert!(r.iter().all(|e| e.name != "Too Many" && e.name != "No Such"));
    assert_eq!((r[2].specialization.as_str(), r[2].by_hand), ("blood", true));
    assert_eq!((r[3].specialization.as_str(), r[3].by_hand), ("life", false));
}

#[test]
fn kept_hirelings_keep_their_places_unless_the_world_has_them_no_longer() {
    let w = world(FOUR, HUMANS, "true");
    let first = roster(&w, &[], 7);
    let mut kept = first.clone();
    kept[0].name = "Kept Tank".into();
    kept[1].class = "stock-gameplay:gone".into();
    kept[4].origin = "stock-gameplay:elf".into();
    let again = roster(&w, &kept, 99);
    assert_eq!(again[0].name, "Kept Tank");
    assert_eq!(again[2..4], first[2..4], "the rest kept");
    assert!(again[1].class != "stock-gameplay:gone" && again[1].role() == "tank");
    assert_eq!(
        again[4].origin, "stock-gameplay:human",
        "an origin not offered is made again"
    );
}

#[test]
fn only_npcs_with_hirelings_are_taverns() {
    let w = world(FOUR, HUMANS, "true");
    let taverns = hirelings::taverns(&w);
    assert_eq!(taverns.keys().collect::<Vec<_>>(), ["main/p1"]);
    let none = world(FOUR, HUMANS, "false");
    assert!(hirelings::taverns(&none).is_empty());
    assert!(roster(&none, &[], 7).iter().all(|e| !e.by_hand));
}
