use serde_json::json;
use wanderdelve_protocol::rails::Character;
use wanderdelve_saves::Saves;

use crate::matching::{Defined, match_character, match_save};

/// A character with one of each kind matching looks at.
fn ada() -> Character {
    serde_json::from_value(json!({
        "id": 7, "personaId": 3, "name": "Ada", "look": {}, "class": "knight", "level": 4,
        "quests": [{"quest": "wolves", "objectives": {"kill:wolf": 3}}, {"quest": "letters", "completed": true}],
        "flags": ["met-the-hermit", "rang-the-bell"],
        "professions": [{"id": "smithing", "skill": 40, "rank": "journeyman", "recipes": ["nails", "old-blade"]}],
        "standings": [{"faction": "vale", "points": 300}],
        "found": [{"secret": "object:north:cache", "zone": "vale"}],
        "achievements": [{"id": "first-steps", "count": 1, "earnedAt": "2026-01-01"}],
        "title": "first-steps"
    }))
    .unwrap()
}

/// Everything ada has.
fn all() -> Defined {
    let set = |l: &[&str]| l.iter().map(|s| s.to_string()).collect();
    Defined {
        quests: set(&["wolves", "letters"]),
        flags: set(&["met-the-hermit", "rang-the-bell"]),
        professions: [("smithing".to_string(), set(&["nails", "old-blade"]))].into(),
        factions: set(&["vale"]),
        secrets: Some(set(&["object:north:cache"])),
        achievements: set(&["first-steps"]),
    }
}

/// Everything ada has but one of each kind.
fn less() -> Defined {
    let mut d = all();
    d.quests.remove("wolves");
    d.flags.remove("rang-the-bell");
    d.professions.get_mut("smithing").unwrap().remove("old-blade");
    d.factions.clear();
    d.secrets = Some(Default::default());
    d.achievements.clear();
    d
}

fn things(list: &[(String, String)]) -> Vec<String> {
    list.iter()
        .map(|(kind, thing)| format!("{kind} {thing}"))
        .collect()
}

#[test]
fn a_world_that_defines_everything_changes_nothing() {
    let mut c = ada();
    let (hide, unhide, matched) = match_character(&mut c, &[], &all());
    assert!(hide.is_empty() && unhide.is_empty() && matched.is_empty());
    assert_eq!(c, ada());
}

#[test]
fn what_the_world_lacks_is_taken_out_and_hidden() {
    let mut c = ada();
    let (hide, _, matched) = match_character(&mut c, &[], &less());
    assert_eq!(
        things(&matched.hidden),
        [
            "quest wolves",
            "flag rang-the-bell",
            "recipe old-blade",
            "standing vale",
            "secret object:north:cache",
            "achievement first-steps",
            "title first-steps"
        ]
    );
    assert_eq!(hide.len(), matched.hidden.len());
    assert_eq!(
        hide[0].2["objectives"]["kill:wolf"], 3,
        "a quest is kept with its progress"
    );
    assert_eq!(hide[2].2["profession"], "smithing");
    assert_eq!(c.quests.len(), 1);
    assert_eq!(c.flags, ["met-the-hermit"]);
    assert_eq!(c.professions[0].recipes, ["nails"]);
    assert!(c.standings.is_empty() && c.found.is_empty() && c.achievements.is_empty());
    assert_eq!(c.title, "");
}

#[test]
fn a_gone_profession_is_hidden_whole_with_its_recipes() {
    let mut c = ada();
    let mut d = all();
    d.professions.clear();
    let (hide, _, matched) = match_character(&mut c, &[], &d);
    assert_eq!(things(&matched.hidden), ["profession smithing"]);
    assert_eq!(hide[0].2["recipes"], json!(["nails", "old-blade"]));
    assert!(c.professions.is_empty());
}

#[test]
fn a_save_matched_against_a_world_that_lacks_things_gets_them_back_from_one_that_has_them() {
    let mut saves = Saves::in_memory().unwrap();
    saves.import_character(&ada()).unwrap();
    let as_it_was = saves.character(7).unwrap().unwrap();
    let matched = match_save(&mut saves, &less()).unwrap();
    assert_eq!(matched.len(), 1);
    assert_eq!((matched[0].character, matched[0].hidden.len()), (7, 7));
    assert_eq!(saves.hidden().unwrap().len(), 7);
    let c = saves.character(7).unwrap().unwrap();
    assert_eq!(
        (c.quests.len(), c.flags.len(), c.found.len(), c.achievements.len()),
        (1, 1, 0, 0)
    );
    assert_eq!(
        match_save(&mut saves, &less()).unwrap(),
        [],
        "matching again changes nothing"
    );

    let back = match_save(&mut saves, &all()).unwrap();
    assert_eq!(back[0].restored.len(), 7);
    assert!(back[0].hidden.is_empty());
    assert_eq!(saves.hidden().unwrap(), []);
    let mut c = saves.character(7).unwrap().unwrap();
    c.quests.sort_by(|a, b| a.quest.cmp(&b.quest));
    let mut was = as_it_was;
    was.quests.sort_by(|a, b| a.quest.cmp(&b.quest));
    c.flags.sort();
    was.flags.sort();
    assert_eq!(c, was);
}

#[test]
fn a_hidden_recipe_comes_back_only_to_its_profession() {
    let mut saves = Saves::in_memory().unwrap();
    saves.import_character(&ada()).unwrap();
    let mut d = all();
    d.professions.get_mut("smithing").unwrap().remove("old-blade");
    match_save(&mut saves, &d).unwrap();
    let mut c = saves.character(7).unwrap().unwrap();
    c.professions.clear();
    saves.import_character(&c).unwrap();
    assert_eq!(
        match_save(&mut saves, &all()).unwrap(),
        [],
        "with no smithing, it stays hidden"
    );
    assert_eq!(saves.hidden().unwrap().len(), 1);
}

#[test]
fn found_secrets_are_left_as_they_are_when_the_world_s_are_unknown() {
    let mut c = ada();
    let mut d = less();
    d.secrets = None;
    let (_, _, matched) = match_character(&mut c, &[], &d);
    assert!(!things(&matched.hidden).contains(&"secret object:north:cache".to_string()));
    assert_eq!(c.found.len(), 1);
}

#[test]
fn a_world_defines_its_own_and_its_packages_things() {
    let mut world = wanderdelve_source::testing::fixture();
    let flag = serde_json::json!({"id": "cellar", "name": "The cellar"});
    world
        .records
        .insert("flags", "cellar", flag.as_object().unwrap().clone())
        .unwrap();
    let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut world);
    let world = wanderdelve_world::World::read_package(set, &world.manifest.slug).unwrap();
    let d = Defined::of(&world);
    assert!(d.flags.contains("cellar"));
    assert!(
        d.achievements.contains("stock/coin/10000"),
        "the stock package's own"
    );
    assert_eq!(d.secrets, None);
}
